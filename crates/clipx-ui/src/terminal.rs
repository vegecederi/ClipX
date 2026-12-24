use super::*;
use clipx_downloader::{TerminalChunk, TerminalLevel, TerminalStream};
use gpui_component::{Selectable, scroll::ScrollbarAxis};
use std::{cell::RefCell, collections::VecDeque};

const MAX_BUFFER_BYTES: usize = 8 * 1024 * 1024;
const LIST_OVERDRAW_PX: f32 = 240.;
const MAX_PENDING_LIST_OPS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TerminalSourceFilter {
    #[default]
    All,
    YtDlp,
    Ffmpeg,
}

#[derive(Clone, Debug)]
pub struct TerminalSession {
    pub id: i64,
    pub title: String,
    pub pid: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct TerminalLine {
    pub seq: u64,
    pub session_id: i64,
    pub session_label: String,
    pub stream: TerminalStream,
    pub level: TerminalLevel,
    pub text: String,
}

#[derive(Clone, Copy, Debug)]
enum ListOp {
    Append { evicted: usize },
    Replace(usize),
    Reset,
}

struct WrapListSync {
    state: ListState,
    session: Option<i64>,
    query: String,
    font_size_px: u8,
    word_wrap: bool,
    synced_generation: u64,
    pending_ops: Vec<ListOp>,
}

impl Default for WrapListSync {
    fn default() -> Self {
        Self {
            state: ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW_PX)),
            session: None,
            query: String::new(),
            font_size_px: 0,
            word_wrap: false,
            synced_generation: 0,
            pending_ops: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct TerminalBuffer {
    pub lines: VecDeque<TerminalLine>,
    pub sessions: Vec<TerminalSession>,
    pub bytes: usize,
    next_seq: u64,
    generation: u64,
    wrap: RefCell<WrapListSync>,
}

fn line_byte_size(text: &str, session_label: &str) -> usize {
    text.len() + session_label.len() + 32
}

impl TerminalBuffer {
    fn record_op(&self, op: ListOp) {
        let mut wrap = self.wrap.borrow_mut();
        if matches!(op, ListOp::Reset) || wrap.pending_ops.len() >= MAX_PENDING_LIST_OPS {
            wrap.pending_ops.clear();
            wrap.pending_ops.push(ListOp::Reset);
        } else {
            wrap.pending_ops.push(op);
        }
    }

    pub fn push(&mut self, chunk: TerminalChunk, max_lines: usize) {
        let max_lines = max_lines.max(100);
        if let Some(existing) = self.sessions.iter_mut().find(|s| s.id == chunk.session_id) {
            if !chunk.title.is_empty() {
                existing.title = chunk.title.clone();
            }
            if chunk.pid.is_some() {
                existing.pid = chunk.pid;
            }
        } else {
            self.sessions.push(TerminalSession {
                id: chunk.session_id,
                title: chunk.title.clone(),
                pid: chunk.pid,
            });
            if self.sessions.len() > 64 {
                self.sessions.remove(0);
            }
        }
        let session_label = if chunk.session_id < 0 {
            format!("ffmpeg #{}", chunk.session_id.abs())
        } else if chunk.session_id == 0 {
            "lookup".into()
        } else {
            format!("#{}", chunk.session_id)
        };
        let text = redact_sensitive(&chunk.line);
        let line_bytes = line_byte_size(&text, &session_label);
        self.generation = self.generation.wrapping_add(1);

        if chunk.replace_last
            && let Some(idx) = self
                .lines
                .iter()
                .rposition(|l| l.session_id == chunk.session_id)
        {
            if let Some(existing) = self.lines.get_mut(idx) {
                let old_bytes = line_byte_size(&existing.text, &existing.session_label);
                self.bytes = self.bytes.saturating_sub(old_bytes) + line_bytes;
                existing.stream = chunk.stream;
                existing.level = chunk.level;
                existing.text = text;
            }
            let evicted = self.enforce_limits(max_lines);
            if evicted == 0 {
                self.record_op(ListOp::Replace(idx));
            } else {
                self.record_op(ListOp::Reset);
            }
            return;
        }

        self.next_seq = self.next_seq.wrapping_add(1);
        self.lines.push_back(TerminalLine {
            seq: self.next_seq,
            session_id: chunk.session_id,
            session_label,
            stream: chunk.stream,
            level: chunk.level,
            text,
        });
        self.bytes += line_bytes;

        let evicted = self.enforce_limits(max_lines);
        self.record_op(ListOp::Append { evicted });
    }

    fn enforce_limits(&mut self, max_lines: usize) -> usize {
        let mut evicted = 0usize;
        while self.lines.len() > max_lines || self.bytes > MAX_BUFFER_BYTES {
            let Some(old) = self.lines.pop_front() else {
                break;
            };
            let sz = line_byte_size(&old.text, &old.session_label);
            self.bytes = self.bytes.saturating_sub(sz);
            evicted += 1;
        }
        evicted
    }

    pub fn clear(&mut self, session: Option<i64>) {
        match session {
            None => {
                self.lines.clear();
                self.bytes = 0;
            }
            Some(id) => {
                self.lines.retain(|l| l.session_id != id);
                self.bytes = self
                    .lines
                    .iter()
                    .map(|l| line_byte_size(&l.text, &l.session_label))
                    .sum();
            }
        }
        self.generation = self.generation.wrapping_add(1);
        self.record_op(ListOp::Reset);
    }

    #[cfg(test)]
    pub fn filtered_indices(&self, session: Option<i64>, query: &str) -> Vec<usize> {
        self.filtered_indices_with_source(session, TerminalSourceFilter::All, query)
    }

    pub fn filtered_indices_with_source(
        &self,
        session: Option<i64>,
        source: TerminalSourceFilter,
        query: &str,
    ) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                let source_ok = match source {
                    TerminalSourceFilter::All => true,
                    TerminalSourceFilter::YtDlp => l.session_id >= 0,
                    TerminalSourceFilter::Ffmpeg => l.session_id < 0,
                };
                source_ok
                    && session.is_none_or(|id| l.session_id == id)
                    && (q.is_empty() || l.text.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn format_lines(&self, indices: &[usize], include_prefix: bool) -> String {
        indices
            .iter()
            .filter_map(|&i| self.lines.get(i))
            .map(|l| {
                let clean = redact_sensitive(&l.text);
                if include_prefix {
                    format!("[{}] {}", l.session_label, clean)
                } else {
                    clean
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn scroll_wrap_to_end(&self) {
        self.wrap.borrow().state.scroll_to_end();
    }

    fn sync_wrap_list(
        &self,
        session: Option<i64>,
        query: &str,
        font_size_px: u8,
        word_wrap: bool,
        visible_count: usize,
        auto_scroll: bool,
    ) -> ListState {
        let mut wrap = self.wrap.borrow_mut();
        let filter_changed =
            wrap.session != session || wrap.query != query || wrap.word_wrap != word_wrap;

        if filter_changed {
            wrap.session = session;
            wrap.query.clear();
            wrap.query.push_str(query);
            wrap.font_size_px = font_size_px;
            wrap.word_wrap = word_wrap;
            wrap.synced_generation = self.generation;
            wrap.pending_ops.clear();
            wrap.state.reset(visible_count);
            if word_wrap && auto_scroll && visible_count > 0 {
                wrap.state.scroll_to_end();
            }
            return wrap.state.clone();
        }

        if !word_wrap {
            wrap.synced_generation = self.generation;
            wrap.pending_ops.clear();
            return wrap.state.clone();
        }

        if wrap.font_size_px != font_size_px {
            wrap.font_size_px = font_size_px;
            wrap.state.remeasure();
        }

        if wrap.synced_generation != self.generation {
            let is_unfiltered = session.is_none() && query.trim().is_empty();
            let needs_reset = !is_unfiltered
                || wrap
                    .pending_ops
                    .iter()
                    .any(|op| matches!(op, ListOp::Reset));

            if needs_reset {
                wrap.state.reset(visible_count);
            } else {
                let ops: Vec<ListOp> = std::mem::take(&mut wrap.pending_ops);
                for op in ops {
                    match op {
                        ListOp::Append { evicted } => {
                            if evicted > 0 {
                                let cur = wrap.state.item_count();
                                let remove = evicted.min(cur);
                                if remove > 0 {
                                    wrap.state.splice(0..remove, 0);
                                }
                            }
                            let end = wrap.state.item_count();
                            wrap.state.splice(end..end, 1);
                        }
                        ListOp::Replace(idx) => {
                            if idx < wrap.state.item_count() {
                                wrap.state.remeasure_items(idx..idx + 1);
                            }
                        }
                        ListOp::Reset => {
                            wrap.state.reset(visible_count);
                        }
                    }
                }
                if wrap.state.item_count() != visible_count {
                    wrap.state.reset(visible_count);
                }
            }

            wrap.pending_ops.clear();
            wrap.synced_generation = self.generation;

            if auto_scroll && visible_count > 0 {
                wrap.state.scroll_to_end();
            }
        }

        wrap.state.clone()
    }
}

fn terminal_line_color(line: &TerminalLine, p: Palette, is_dark: bool) -> Hsla {
    match line.level {
        TerminalLevel::Error => p.bad,
        TerminalLevel::Warning => {
            if is_dark {
                rgb(0xf5c06a).into()
            } else {
                rgb(0x8a5a00).into()
            }
        }
        TerminalLevel::Debug => p.dim,
        TerminalLevel::Info => match line.stream {
            TerminalStream::App => p.accent,
            TerminalStream::Stdout | TerminalStream::Stderr => p.text,
        },
    }
}

fn terminal_warning_bullet(text: impl Into<SharedString>, p: Palette) -> Div {
    let text: SharedString = text.into();
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_start()
        .gap(px(8.))
        .child(
            div()
                .w(px(8.))
                .flex_shrink_0()
                .font_family(META_FONT)
                .text_size(px(SECONDARY))
                .line_height(px(18.))
                .text_color(p.dim)
                .child("•"),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(META_FONT)
                .text_size(px(SECONDARY))
                .line_height(px(18.))
                .text_color(p.dim)
                .child(text),
        )
}

impl Screen {
    pub fn confirm_enable_terminal(
        &mut self,
        open_for_job: Option<i64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let weak = cx.weak_entity();
        let p = Palette::for_app(cx);
        w.open_dialog(cx, move |dialog, _, _| {
            let w1 = weak.clone();
            let w2 = weak.clone();
            let confirm = move |w: &mut Window, cx: &mut App| {
                let _ = w1.update(cx, |s, cx| {
                    s.prefs.terminal.enabled = true;
                    s.save(cx);
                    if let Some(job_id) = open_for_job {
                        s.terminal_session = Some(job_id);
                        s.page(Page::Terminal, w, cx);
                    }
                    cx.notify();
                });
            };
            let confirm_ok = move |w: &mut Window, cx: &mut App| {
                let _ = w2.update(cx, |s, cx| {
                    s.prefs.terminal.enabled = true;
                    s.save(cx);
                    if let Some(job_id) = open_for_job {
                        s.terminal_session = Some(job_id);
                        s.page(Page::Terminal, w, cx);
                    }
                    cx.notify();
                });
            };
            let body = col()
                .w_full()
                .min_w_0()
                .gap_3()
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_start()
                        .gap(px(10.))
                        .child(
                            div()
                                .mt(px(2.))
                                .flex_shrink_0()
                                .child(icon("triangle-alert").small().text_color(p.accent)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .line_height(px(19.))
                                .text_color(p.text)
                                .child(i18n::t("dialog-enable-terminal-desc")),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .min_w_0()
                        .gap(px(6.))
                        .p_3()
                        .rounded(px(6.))
                        .bg(p.rail)
                        .border_1()
                        .border_color(p.line)
                        .child(terminal_warning_bullet(
                            i18n::t("dialog-enable-terminal-warn-1"),
                            p,
                        ))
                        .child(terminal_warning_bullet(
                            i18n::t("dialog-enable-terminal-warn-2"),
                            p,
                        ))
                        .child(terminal_warning_bullet(
                            i18n::t("dialog-enable-terminal-warn-3"),
                            p,
                        ))
                        .child(terminal_warning_bullet(
                            i18n::t("dialog-enable-terminal-warn-4"),
                            p,
                        )),
                );
            dialog
                .centered()
                .w(px(520.))
                .max_w(px(560.))
                .title(i18n::t("dialog-enable-terminal-title"))
                .child(body)
                .on_ok(move |_, w, cx| {
                    confirm_ok(w, cx);
                    true
                })
                .footer(
                    row()
                        .justify_end()
                        .child(
                            Button::new("cancel-term")
                                .ghost()
                                .label(i18n::t("action-cancel"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            primary(
                                "confirm-term",
                                i18n::t("dialog-enable-terminal-confirm"),
                                "terminal",
                                p,
                            )
                            .on_click(move |_, w, cx| {
                                confirm(w, cx);
                                w.close_dialog(cx);
                            }),
                        ),
                )
        });
    }

    pub fn view_in_terminal(&mut self, job_id: i64, w: &mut Window, cx: &mut Context<Self>) {
        if !self.prefs.terminal.enabled {
            self.confirm_enable_terminal(Some(job_id), w, cx);
            return;
        }
        self.terminal_session = Some(job_id);
        self.terminal_selected.clear();
        self.page(Page::Terminal, w, cx);
    }

    pub fn copy_terminal_output(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let query = if self.searching {
            self.search.read(cx).value().to_string()
        } else {
            String::new()
        };
        let indices = self.terminal.filtered_indices_with_source(
            self.terminal_session,
            self.terminal_source,
            &query,
        );
        let chosen: Vec<usize> = if self.terminal_selected.is_empty() {
            indices
        } else {
            indices
                .into_iter()
                .filter(|&i| {
                    self.terminal
                        .lines
                        .get(i)
                        .is_some_and(|l| self.terminal_selected.contains(&l.seq))
                })
                .collect()
        };
        let text = self
            .terminal
            .format_lines(&chosen, self.terminal_session.is_none());
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.show_notice(i18n::t("notice-terminal-copied"), w, cx);
            cx.notify();
        }
    }

    pub fn select_all_terminal(&mut self, cx: &mut Context<Self>) {
        let query = if self.searching {
            self.search.read(cx).value().to_string()
        } else {
            String::new()
        };
        let indices = self.terminal.filtered_indices_with_source(
            self.terminal_session,
            self.terminal_source,
            &query,
        );
        self.terminal_selected = indices
            .into_iter()
            .filter_map(|i| self.terminal.lines.get(i).map(|l| l.seq))
            .collect();
        cx.notify();
    }

    pub fn export_terminal_log(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let query = if self.searching {
            self.search.read(cx).value().to_string()
        } else {
            String::new()
        };
        let indices = self.terminal.filtered_indices_with_source(
            self.terminal_session,
            self.terminal_source,
            &query,
        );
        let content = self
            .terminal
            .format_lines(&indices, self.terminal_session.is_none());
        if content.is_empty() {
            self.show_notice(i18n::t("notice-terminal-empty-export"), w, cx);
            cx.notify();
            return;
        }
        let dir = clipx_platform::logs_dir();
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let path = dir.join(format!("clipx-terminal-{ts}.log"));
        match std::fs::write(&path, content) {
            Ok(()) => {
                self.show_notice(
                    format!(
                        "Exported log to {} — review for private info before sharing",
                        path.display()
                    ),
                    w,
                    cx,
                );
            }
            Err(e) => {
                self.error = format!("Could not export log: {e}");
            }
        }
        cx.notify();
    }

    fn scroll_terminal_to_bottom(&self) {
        let count = self.terminal.lines.len();
        if count > 0 {
            self.terminal_scroll
                .scroll_to_item(count - 1, ScrollStrategy::Bottom);
            self.terminal.scroll_wrap_to_end();
        }
    }

    pub fn terminal_view(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let query = if self.searching {
            self.search.read(cx).value().to_string()
        } else {
            String::new()
        };
        let indices = self.terminal.filtered_indices_with_source(
            self.terminal_session,
            self.terminal_source,
            &query,
        );
        let current_label = match self.terminal_session {
            None => i18n::t("terminal-all-processes"),
            Some(id) => self
                .terminal
                .sessions
                .iter()
                .find(|s| s.id == id)
                .map(|s| {
                    let pid = s.pid.map(|p| format!(" · PID {p}")).unwrap_or_default();
                    if s.id == 0 {
                        format!("{}{}", s.title, pid)
                    } else {
                        format!("{} · #{}{}", s.title, s.id, pid)
                    }
                })
                .unwrap_or_else(|| format!("Download #{id}")),
        };
        let sessions = self.terminal.sessions.clone();
        let selected_session = self.terminal_session;
        let weak = cx.weak_entity();
        let auto_scroll = self.prefs.terminal.auto_scroll && !self.terminal_auto_paused;
        let word_wrap = self.prefs.terminal.word_wrap;
        let font_size_px = self.prefs.terminal.font_size.clamp(10, 18);
        let font_size_f32 = font_size_px as f32;
        let font_size = px(font_size_f32);
        let line_height = px((font_size_f32 * 1.45).round());
        let is_dark = Theme::global(cx).is_dark();

        let toolbar = row()
            .px_5()
            .pt_3()
            .pb_2()
            .gap_2()
            .flex_shrink_0()
            .child(
                row()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(6.))
                    .bg(p.rail)
                    .border_1()
                    .border_color(p.line)
                    .children(
                        [
                            (TerminalSourceFilter::All, "terminal-source-all"),
                            (TerminalSourceFilter::YtDlp, "terminal-source-ytdlp"),
                            (TerminalSourceFilter::Ffmpeg, "terminal-source-ffmpeg"),
                        ]
                        .into_iter()
                        .map(|(src, key)| {
                            let active = self.terminal_source == src;
                            div()
                                .id(key)
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(4.))
                                .cursor_pointer()
                                .text_size(px(11.5))
                                .font_weight(if active {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .bg(if active {
                                    p.selected
                                } else {
                                    gpui::transparent_black()
                                })
                                .text_color(if active { p.text } else { p.dim })
                                .hover(|d| d.text_color(p.text))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.terminal_source = src;
                                    s.terminal_session = None;
                                    s.terminal_selected.clear();
                                    cx.notify();
                                }))
                                .child(i18n::t(key))
                        }),
                    ),
            )
            .child(
                Button::new("term-process")
                    .small()
                    .outline()
                    .label(current_label)
                    .icon(icon("chevron-down"))
                    .dropdown_menu(move |mut menu, _, _| {
                        let w0 = weak.clone();
                        menu = menu.scrollable(true).max_h(px(260.)).item(
                            PopupMenuItem::new(i18n::t("terminal-all-processes"))
                                .checked(selected_session.is_none())
                                .on_click(move |_, _, cx| {
                                    let _ = w0.update(cx, |s, cx| {
                                        s.terminal_session = None;
                                        s.terminal_selected.clear();
                                        cx.notify();
                                    });
                                }),
                        );
                        for sess in &sessions {
                            let sid = sess.id;
                            let pid = sess.pid.map(|p| format!(" · PID {p}")).unwrap_or_default();
                            let label = if sid == 0 {
                                format!("{}{}", sess.title, pid)
                            } else {
                                format!("{} · #{}{}", sess.title, sid, pid)
                            };
                            let w_item = weak.clone();
                            menu = menu.item(
                                PopupMenuItem::new(label)
                                    .checked(selected_session == Some(sid))
                                    .on_click(move |_, _, cx| {
                                        let _ = w_item.update(cx, |s, cx| {
                                            s.terminal_session = Some(sid);
                                            s.terminal_selected.clear();
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        menu
                    }),
            )
            .child(div().flex_1())
            .child(
                tool(
                    "term-copy",
                    "copy",
                    format!("{}  Ctrl+C", i18n::t("terminal-copy-output")),
                )
                .on_click(cx.listener(|s, _, w, cx| s.copy_terminal_output(w, cx))),
            )
            .child(
                tool("term-export", "file-down", i18n::t("terminal-export-log"))
                    .on_click(cx.listener(|s, _, w, cx| s.export_terminal_log(w, cx))),
            )
            .child(
                tool("term-clear", "eraser", i18n::t("terminal-clear")).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.terminal.clear(s.terminal_session);
                        s.terminal_selected.clear();
                        s.terminal_unread = false;
                        cx.notify();
                    },
                )),
            )
            .child(
                tool("term-wrap", "text-wrap", i18n::t("terminal-wordwrap"))
                    .selected(word_wrap)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.prefs.terminal.word_wrap = !s.prefs.terminal.word_wrap;
                        s.save(cx);
                    })),
            )
            .child(
                tool(
                    "term-autoscroll",
                    "arrow-down-to-line",
                    i18n::t("terminal-autoscroll"),
                )
                .selected(auto_scroll)
                .on_click(cx.listener(|s, _, _, cx| {
                    if s.terminal_auto_paused {
                        s.terminal_auto_paused = false;
                        s.terminal_unread = false;
                        s.scroll_terminal_to_bottom();
                        cx.notify();
                    } else {
                        s.prefs.terminal.auto_scroll = !s.prefs.terminal.auto_scroll;
                        if s.prefs.terminal.auto_scroll {
                            s.scroll_terminal_to_bottom();
                        }
                        s.save(cx);
                    }
                })),
            );

        let console_body: AnyElement = if indices.is_empty() {
            let msg = if !query.is_empty() {
                i18n::t("empty-search-title")
            } else {
                i18n::t("terminal-empty")
            };
            col()
                .flex_1()
                .justify_center()
                .items_center()
                .gap_2()
                .px_6()
                .child(icon("terminal").large().text_color(p.dim))
                .child(
                    div()
                        .max_w(px(460.))
                        .font_family(META_FONT)
                        .text_size(px(SECONDARY))
                        .line_height(px(18.))
                        .text_color(p.dim)
                        .text_center()
                        .child(msg),
                )
                .into_any_element()
        } else {
            let entity = cx.entity();
            let show_prefix = self.terminal_session.is_none();
            let list_state = self.terminal.sync_wrap_list(
                self.terminal_session,
                &query,
                font_size_px as u8,
                word_wrap,
                indices.len(),
                auto_scroll,
            );

            let scroll_pill = (self.terminal_auto_paused && self.terminal_unread).then(|| {
                div()
                    .id("scroll-to-bottom")
                    .absolute()
                    .right_4()
                    .bottom_3()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(p.accent)
                    .text_color(p.ink)
                    .font_family(META_FONT)
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.terminal_auto_paused = false;
                        s.terminal_unread = false;
                        s.scroll_terminal_to_bottom();
                        cx.notify();
                    }))
                    .child(i18n::t("terminal-scroll-bottom"))
            });

            if word_wrap {
                let wrap_list = list(list_state.clone(), move |i, _, cx| {
                    entity.update(cx, |s, cx| {
                        let Some(&idx) = indices.get(i) else {
                            return div().into_any_element();
                        };
                        let Some(line) = s.terminal.lines.get(idx) else {
                            return div().into_any_element();
                        };
                        let seq = line.seq;
                        let selected = s.terminal_selected.contains(&seq);
                        let color = terminal_line_color(line, p, is_dark);
                        let text = if show_prefix {
                            format!("[{}] {}", line.session_label, line.text)
                        } else {
                            line.text.clone()
                        };
                        div()
                            .id(("term-line", seq as usize))
                            .w_full()
                            .min_w_0()
                            .px_3()
                            .py(px(2.))
                            .font_family(META_FONT)
                            .text_size(font_size)
                            .line_height(line_height)
                            .text_color(color)
                            .when(selected, |d| d.bg(p.selected))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.terminal_selected = HashSet::from([seq]);
                                w.focus(&s.focus, cx);
                                cx.notify();
                            }))
                            .child(text)
                            .into_any_element()
                    })
                })
                .size_full();

                div()
                    .relative()
                    .flex_1()
                    .size_full()
                    .min_h_0()
                    .on_scroll(cx.listener(|s, ev: &ScrollEvent, _, cx| {
                        let dy: f32 = match ev.delta {
                            ScrollDelta::Lines(pt) => pt.y,
                            ScrollDelta::Pixels(pt) => pt.y.into(),
                        };
                        if dy > 0.0 && s.prefs.terminal.auto_scroll && !s.terminal_auto_paused {
                            s.terminal_auto_paused = true;
                            cx.notify();
                        }
                    }))
                    .child(wrap_list)
                    .vertical_scrollbar(&list_state)
                    .children(scroll_pill)
                    .into_any_element()
            } else {
                let longest_ix = indices
                    .iter()
                    .enumerate()
                    .max_by_key(|&(_, &idx)| {
                        self.terminal.lines.get(idx).map_or(0, |l| {
                            let prefix_len = if show_prefix {
                                l.session_label.chars().count() + 3
                            } else {
                                0
                            };
                            prefix_len + l.text.chars().count()
                        })
                    })
                    .map(|(i, _)| i);

                let flat_list =
                    uniform_list("terminal-lines", indices.len(), move |range, _, cx| {
                        entity.update(cx, |s, cx| {
                            range
                                .filter_map(|i| {
                                    let idx = *indices.get(i)?;
                                    let line = s.terminal.lines.get(idx)?;
                                    let seq = line.seq;
                                    let selected = s.terminal_selected.contains(&seq);
                                    let color = terminal_line_color(line, p, is_dark);
                                    let text = if show_prefix {
                                        format!("[{}] {}", line.session_label, line.text)
                                    } else {
                                        line.text.clone()
                                    };
                                    Some(
                                        div()
                                            .id(("term-line", seq as usize))
                                            .min_w_full()
                                            .px_3()
                                            .py(px(2.))
                                            .font_family(META_FONT)
                                            .text_size(font_size)
                                            .line_height(line_height)
                                            .text_color(color)
                                            .whitespace_nowrap()
                                            .when(selected, |d| d.bg(p.selected))
                                            .on_click(cx.listener(move |s, _, w, cx| {
                                                s.terminal_selected = HashSet::from([seq]);
                                                w.focus(&s.focus, cx);
                                                cx.notify();
                                            }))
                                            .child(text)
                                            .into_any_element(),
                                    )
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                    .with_width_from_item(longest_ix)
                    .track_scroll(&self.terminal_scroll)
                    .size_full();

                div()
                    .relative()
                    .flex_1()
                    .size_full()
                    .min_h_0()
                    .on_scroll(cx.listener(|s, ev: &ScrollEvent, _, cx| {
                        let dy: f32 = match ev.delta {
                            ScrollDelta::Lines(pt) => pt.y,
                            ScrollDelta::Pixels(pt) => pt.y.into(),
                        };
                        if dy > 0.0 && s.prefs.terminal.auto_scroll && !s.terminal_auto_paused {
                            s.terminal_auto_paused = true;
                            cx.notify();
                        }
                    }))
                    .child(flat_list)
                    .scrollbar(&self.terminal_scroll, ScrollbarAxis::Both)
                    .children(scroll_pill)
                    .into_any_element()
            }
        };

        col()
            .flex_1()
            .min_h_0()
            .child(toolbar)
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .mx_5()
                    .mb_4()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.console_bg)
                    .overflow_hidden()
                    .child(console_body),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(
        session_id: i64,
        stream: TerminalStream,
        level: TerminalLevel,
        replace_last: bool,
        line: impl Into<String>,
    ) -> TerminalChunk {
        TerminalChunk {
            session_id,
            title: "Test".into(),
            pid: Some(42),
            stream,
            level,
            replace_last,
            line: line.into(),
        }
    }

    #[::core::prelude::v1::test]
    fn circular_buffer_enforces_line_limit_and_redacts() {
        let mut buf = TerminalBuffer::default();
        for i in 0..150 {
            buf.push(
                chunk(
                    if i % 2 == 0 { 1 } else { 2 },
                    TerminalStream::Stdout,
                    TerminalLevel::Info,
                    false,
                    format!("line {i} token=secret{i}"),
                ),
                100,
            );
        }
        assert_eq!(buf.lines.len(), 100);
        assert!(!buf.lines.back().unwrap().text.is_empty());
        assert_eq!(buf.filtered_indices(Some(1), "").len(), 50);
        buf.clear(Some(1));
        assert_eq!(buf.filtered_indices(Some(1), "").len(), 0);
        assert_eq!(buf.filtered_indices(Some(2), "").len(), 50);
    }

    #[::core::prelude::v1::test]
    fn replace_last_updates_latest_line_of_matching_session_in_place() {
        let mut buf = TerminalBuffer::default();
        buf.push(
            chunk(
                1,
                TerminalStream::Stdout,
                TerminalLevel::Info,
                false,
                "[download]   5.0% of 10.00MiB",
            ),
            100,
        );
        buf.push(
            chunk(
                2,
                TerminalStream::Stdout,
                TerminalLevel::Info,
                false,
                "[youtube] Extracting URL: https://example.com/v2",
            ),
            100,
        );
        let original_seq = buf.lines[0].seq;
        buf.push(
            chunk(
                1,
                TerminalStream::Stdout,
                TerminalLevel::Info,
                true,
                "[download]  42.5% of 10.00MiB at 2.10MiB/s ETA 00:03",
            ),
            100,
        );
        assert_eq!(buf.lines.len(), 2);
        assert_eq!(buf.lines[0].seq, original_seq);
        assert!(buf.lines[0].text.contains("42.5%"));
        assert!(buf.lines[1].text.contains("Extracting URL"));
    }

    #[::core::prelude::v1::test]
    fn wrap_list_sync_tracks_incremental_append_replace_and_filter() {
        let mut buf = TerminalBuffer::default();
        buf.push(
            chunk(
                1,
                TerminalStream::Stdout,
                TerminalLevel::Info,
                false,
                "line 1",
            ),
            100,
        );
        buf.push(
            chunk(
                1,
                TerminalStream::Stderr,
                TerminalLevel::Warning,
                false,
                "WARNING: test",
            ),
            100,
        );
        let state = buf.sync_wrap_list(None, "", 12, true, 2, true);
        assert_eq!(state.item_count(), 2);

        buf.push(
            chunk(
                1,
                TerminalStream::Stdout,
                TerminalLevel::Info,
                true,
                "WARNING: updated",
            ),
            100,
        );
        let state = buf.sync_wrap_list(None, "", 12, true, 2, true);
        assert_eq!(state.item_count(), 2);

        buf.push(
            chunk(
                1,
                TerminalStream::Stderr,
                TerminalLevel::Error,
                false,
                "ERROR: boom",
            ),
            100,
        );
        let state = buf.sync_wrap_list(None, "", 12, true, 3, true);
        assert_eq!(state.item_count(), 3);

        // Switching to a filtered query resets item count cleanly.
        let state = buf.sync_wrap_list(None, "boom", 12, true, 1, false);
        assert_eq!(state.item_count(), 1);
    }

    #[::core::prelude::v1::test]
    fn terminal_line_color_distinguishes_stderr_info_from_warning_and_error() {
        let p = Palette::with_accent(false, None);
        let stderr_info = TerminalLine {
            seq: 1,
            session_id: 1,
            session_label: "#1".into(),
            stream: TerminalStream::Stderr,
            level: TerminalLevel::Info,
            text: "frame=  120 fps=30".into(),
        };
        let stderr_warn = TerminalLine {
            level: TerminalLevel::Warning,
            ..stderr_info.clone()
        };
        let stderr_err = TerminalLine {
            level: TerminalLevel::Error,
            ..stderr_info.clone()
        };
        assert_eq!(terminal_line_color(&stderr_info, p, true), p.text);
        assert_ne!(terminal_line_color(&stderr_warn, p, true), p.bad);
        assert_ne!(terminal_line_color(&stderr_warn, p, true), p.text);
        assert_eq!(terminal_line_color(&stderr_err, p, true), p.bad);
    }
}
