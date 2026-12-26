use super::*;
use clipx_converter::{
    ConversionConfig, ConverterEvent, ConverterJob, ConverterRequest, ConverterState,
    FfmpegCapabilities, MediaCategory, OutputFormat, RESOLUTION_OPTIONS, VIDEO_FPS_OPTIONS,
};
use clipx_core::AccelMode;
use gpui::ExternalPaths;

pub(crate) struct ConverterUi {
    pub tx: async_channel::Sender<ConverterRequest>,
    pub caps: FfmpegCapabilities,
    pub jobs: Vec<ConverterJob>,
    pub defaults: ConversionConfig,
    selected: Option<i64>,
    pub drag_active: bool,
    pub progress_visible: bool,
    pub progress_fading: bool,
    pub was_converting: bool,
    pub progress_timer: Option<Task<()>>,
}

impl ConverterUi {
    pub fn new(tx: async_channel::Sender<ConverterRequest>, prefs: &Settings) -> Self {
        let mut config = ConversionConfig {
            accel_mode: prefs.converter.accel_mode,
            output_dir: if prefs.converter.output_dir.as_os_str().is_empty() {
                clipx_platform::default_converted_dir()
            } else {
                prefs.converter.output_dir.clone()
            },
            ..Default::default()
        };
        config.sanitize_for_format(OutputFormat::Mp4);
        Self {
            tx,
            caps: FfmpegCapabilities::default(),
            jobs: Vec::new(),
            defaults: config,
            selected: None,
            drag_active: false,
            progress_visible: false,
            progress_fading: false,
            was_converting: false,
            progress_timer: None,
        }
    }

    pub fn send(&self, req: ConverterRequest) {
        let _ = self.tx.try_send(req);
    }

    fn start_one(&self, id: i64) {
        if let Some(job) = self
            .jobs
            .iter()
            .find(|j| j.id == id && !j.state.is_active())
        {
            self.send(ConverterRequest::StartOne(id, job.config.clone()));
        }
    }

    fn edit(&mut self, id: i64, change: impl FnOnce(&mut ConversionConfig)) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            change(&mut job.config);
        }
    }

    pub fn active_count(&self) -> usize {
        self.jobs.iter().filter(|j| j.state.is_active()).count()
    }
}

fn format_source_meta(job: &ConverterJob) -> String {
    let s = &job.source;
    let mut parts = Vec::new();
    if !s.ext.is_empty() {
        parts.push(s.ext.to_uppercase());
    }
    if s.has_video && s.width > 0 && s.height > 0 {
        parts.push(format!("{}×{}", s.width, s.height));
    }
    if let Some(fps) = s.fps {
        parts.push(format!("{:.0} FPS", fps.round()));
    }
    if s.duration_secs > 0.0 {
        parts.push(library::time(s.duration_secs.round() as u64));
    }
    if s.size_bytes > 0 {
        parts.push(library::format_bytes(s.size_bytes));
    }
    parts.join(" · ")
}

fn source_media_glyph(job: &ConverterJob) -> &'static str {
    let ext = job.source.ext.as_str();
    if matches!(ext, "gif" | "webp" | "apng") {
        "image"
    } else if job.source.has_video {
        "video"
    } else if job.source.has_audio {
        "music"
    } else {
        "file"
    }
}

fn conv_state_label(state: ConverterState) -> String {
    i18n::t(match state {
        ConverterState::Pending => "conv-state-pending",
        ConverterState::Queued => "conv-state-queued",
        ConverterState::Converting => "conv-state-converting",
        ConverterState::Completed => "conv-state-completed",
        ConverterState::Failed => "conv-state-failed",
        ConverterState::Cancelled => "conv-state-cancelled",
    })
}

fn accel_label(mode: AccelMode) -> String {
    i18n::t(match mode {
        AccelMode::Auto => "conv-accel-auto",
        AccelMode::Hardware => "conv-accel-hw",
        AccelMode::Software => "conv-accel-sw",
    })
}

fn quality_label(crf: u32) -> String {
    i18n::t(match crf {
        0..=20 => "conv-quality-high",
        21..=25 => "conv-quality-balanced",
        26..=30 => "conv-quality-compact",
        _ => "conv-quality-small",
    })
}

fn converter_select_button(
    id: &'static str,
    label: String,
    p: Palette,
    builder: impl Fn(
        gpui_component::menu::PopupMenu,
        &mut Window,
        &mut Context<gpui_component::menu::PopupMenu>,
    ) -> gpui_component::menu::PopupMenu
    + 'static,
) -> AnyElement {
    Button::new(id)
        .outline()
        .w_full()
        .h(px(34.))
        .px_3()
        .rounded(px(7.))
        .bg(p.bg)
        .text_color(p.text)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.))
                        .text_color(p.text)
                        .child(label),
                )
                .child(
                    icon("chevron-down")
                        .size(px(14.))
                        .flex_shrink_0()
                        .text_color(p.dim),
                ),
        )
        .dropdown_menu_with_anchor(Anchor::TopRight, builder)
        .into_any_element()
}

struct ConverterMenuData {
    id: i64,
    state: ConverterState,
    deleted: bool,
    file_name: String,
    source_path: PathBuf,
    output_path: Option<PathBuf>,
    output_dir: PathBuf,
    weak: WeakEntity<Screen>,
    p: Palette,
}

fn populate_converter_menu(
    menu: gpui_component::menu::PopupMenu,
    data: &ConverterMenuData,
) -> gpui_component::menu::PopupMenu {
    let id = data.id;
    let p = data.p;
    let state = data.state;
    let deleted = data.deleted;
    let src_folder = data
        .source_path
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| data.source_path.clone());
    let out_folder = data
        .output_path
        .as_ref()
        .and_then(|op| op.parent().map(PathBuf::from))
        .unwrap_or_else(|| data.output_dir.clone());
    let name_copy = data.file_name.clone();
    let src_copy = data.source_path.display().to_string();
    let out_copy = data.output_path.as_ref().map(|op| op.display().to_string());
    let mut m = menu.min_w(px(220.));

    if state == ConverterState::Completed {
        if let Some(op) = data.output_path.clone() {
            m = m.item(
                PopupMenuItem::element(move |_, _| {
                    library::menu_row(i18n::t("conv-open-file"), "", p)
                })
                .icon(icon("play").small())
                .accessibility_label(i18n::t("conv-open-file"))
                .on_click(move |_, _, _| clipx_platform::play_media(op.clone())),
            );
        }
        let fold = out_folder.clone();
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                library::menu_row(i18n::t("conv-open-folder"), "", p)
            })
            .icon(icon("folder-open").small())
            .accessibility_label(i18n::t("conv-open-folder"))
            .on_click(move |_, _, _| clipx_platform::open(fold.clone())),
        );
    }
    if !deleted {
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                library::menu_row(i18n::t("conv-open-source-folder"), "", p)
            })
            .icon(icon("folder").small())
            .accessibility_label(i18n::t("conv-open-source-folder"))
            .on_click(move |_, _, _| clipx_platform::open(src_folder.clone())),
        );
    }
    m = m
        .separator()
        .item(
            PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("conv-copy-name"), "", p))
                .icon(icon("copy").small())
                .accessibility_label(i18n::t("conv-copy-name"))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(name_copy.clone()))
                }),
        )
        .item(
            PopupMenuItem::element(move |_, _| {
                library::menu_row(i18n::t("conv-copy-source-path"), "", p)
            })
            .icon(icon("copy").small())
            .accessibility_label(i18n::t("conv-copy-source-path"))
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(src_copy.clone()))
            }),
        );
    if let Some(op) = out_copy {
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                library::menu_row(i18n::t("conv-copy-output-path"), "", p)
            })
            .icon(icon("copy").small())
            .accessibility_label(i18n::t("conv-copy-output-path"))
            .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(op.clone()))),
        );
    }
    m = m.separator();
    if matches!(state, ConverterState::Failed | ConverterState::Cancelled) && !deleted {
        let w = data.weak.clone();
        m = m.item(
            PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("conv-retry"), "", p))
                .icon(icon("rotate-cw").small())
                .accessibility_label(i18n::t("conv-retry"))
                .on_click(move |_, _, cx| {
                    let _ = w.update(cx, |s, _| s.converter.start_one(id));
                }),
        );
    }
    if state.is_active() {
        let w = data.weak.clone();
        m = m.item(
            PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("conv-cancel"), "", p))
                .icon(icon("circle-stop").small())
                .accessibility_label(i18n::t("conv-cancel"))
                .on_click(move |_, _, cx| {
                    let _ = w.update(cx, |s, _| s.converter.send(ConverterRequest::Cancel(id)));
                }),
        );
    }
    let w = data.weak.clone();
    m.item(
        PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("conv-remove"), "", p))
            .icon(icon("trash").small())
            .accessibility_label(i18n::t("conv-remove"))
            .on_click(move |_, _, cx| {
                let _ = w.update(cx, |s, _| s.converter.send(ConverterRequest::RemoveJob(id)));
            }),
    )
}

impl Screen {
    fn sync_converter_progress_visibility(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let active = self.converter.active_count();
        if active > 0 {
            self.converter.was_converting = true;
            self.converter.progress_visible = true;
            self.converter.progress_fading = false;
            self.converter.progress_timer = None;
        } else if self.converter.was_converting {
            self.converter.was_converting = false;
            let done_count = self
                .converter
                .jobs
                .iter()
                .filter(|j| j.state == ConverterState::Completed)
                .count();
            if done_count > 1 {
                let title = i18n::t("notif-batch-conv-completed");
                let body = format!("{done_count} {}", i18n::t("conv-tab-label"));
                dispatch_native_notification(
                    &self.prefs,
                    w.is_window_active(),
                    false,
                    "conversion",
                    title,
                    body,
                    None,
                    None,
                );
            }
            self.converter.progress_visible = true;
            self.converter.progress_fading = false;
            let reduce = self.prefs.reduce;
            self.converter.progress_timer = Some(cx.spawn_in(w, async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let should_fade = this
                    .update(cx, |s, cx| {
                        if s.converter.active_count() > 0 {
                            return false;
                        }
                        if reduce {
                            s.converter.progress_visible = false;
                            s.converter.progress_fading = false;
                            cx.notify();
                            return false;
                        }
                        s.converter.progress_fading = true;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if should_fade {
                    cx.background_executor()
                        .timer(Duration::from_millis(260))
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        if s.converter.active_count() == 0 && s.converter.progress_fading {
                            s.converter.progress_visible = false;
                            s.converter.progress_fading = false;
                            cx.notify();
                        }
                    });
                }
            }));
        }
    }

    pub(crate) fn receive_converter(
        &mut self,
        ev: ConverterEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            ConverterEvent::Capabilities(caps) => {
                self.converter.caps = *caps;
            }
            ConverterEvent::JobUpdated(mut job) => {
                let newly_done = job.state == ConverterState::Completed
                    && !self
                        .converter
                        .jobs
                        .iter()
                        .any(|old| old.id == job.id && old.state == ConverterState::Completed);
                let newly_failed = job.state == ConverterState::Failed
                    && !self
                        .converter
                        .jobs
                        .iter()
                        .any(|old| old.id == job.id && old.state == ConverterState::Failed);
                if newly_done {
                    if self.converter.jobs.len() <= 1 {
                        let open_path = job.output_path.clone().filter(|p| p.exists());
                        let open_folder = open_path
                            .as_ref()
                            .and_then(|p| p.parent().map(std::path::Path::to_path_buf));
                        dispatch_native_notification(
                            &self.prefs,
                            w.is_window_active(),
                            false,
                            "conversion",
                            i18n::t("conv-notif-completed"),
                            job.source.file_name.clone(),
                            open_path,
                            open_folder,
                        );
                    }
                } else if newly_failed {
                    dispatch_native_notification(
                        &self.prefs,
                        w.is_window_active(),
                        true,
                        "conversion",
                        i18n::t("conv-notif-failed"),
                        job.source.file_name.clone(),
                        None,
                        None,
                    );
                }
                if let Some(old) = self.converter.jobs.iter_mut().find(|j| j.id == job.id) {
                    // Never clobber an already extracted thumbnail if an update arrives without one.
                    if job.source.thumbnail_path.is_none() && old.source.thumbnail_path.is_some() {
                        job.source.thumbnail_path = old.source.thumbnail_path.clone();
                    }
                    // Backend events describe a running snapshot, not the editable draft.
                    job.config = old.config.clone();
                    *old = *job;
                } else {
                    self.converter.selected.get_or_insert(job.id);
                    self.converter.jobs.push(*job);
                    self.sync_tool_monitor(cx);
                }
                self.sync_converter_progress_visibility(w, cx);
            }
            ConverterEvent::ThumbnailReady { id, path } => {
                if let Some(job) = self.converter.jobs.iter_mut().find(|j| j.id == id) {
                    job.source.thumbnail_path = Some(path);
                }
            }
            ConverterEvent::Progress {
                id,
                fraction,
                speed,
                elapsed_secs,
                eta_secs,
            } => {
                if let Some(job) = self.converter.jobs.iter_mut().find(|j| j.id == id) {
                    job.progress = fraction;
                    if speed.is_some() {
                        job.speed = speed;
                    }
                    job.elapsed_secs = elapsed_secs;
                    job.eta_secs = eta_secs;
                }
                self.sync_converter_progress_visibility(w, cx);
            }
            ConverterEvent::JobRemoved(id) => {
                self.converter.jobs.retain(|j| j.id != id);
                self.sync_tool_monitor(cx);
                if self.converter.selected == Some(id) {
                    self.converter.selected = self.converter.jobs.first().map(|j| j.id);
                }
                if self.converter.jobs.is_empty() {
                    self.converter.progress_visible = false;
                    self.converter.progress_fading = false;
                    self.converter.was_converting = false;
                    self.converter.progress_timer = None;
                }
            }
            ConverterEvent::Notice {
                is_warning: _,
                message,
            } => {
                self.notice = Some(message);
            }
            ConverterEvent::Error(e) => {
                self.error = e;
            }
            ConverterEvent::Log {
                job_id,
                title,
                pid,
                line,
                is_stderr,
                replace_last,
            } => {
                // Negative session IDs identify FFmpeg converter processes in the Terminal.
                let chunk = clipx_downloader::TerminalChunk {
                    session_id: -job_id.max(1),
                    title: format!("FFmpeg · {title}"),
                    pid,
                    stream: if is_stderr {
                        clipx_downloader::TerminalStream::Stderr
                    } else {
                        clipx_downloader::TerminalStream::Stdout
                    },
                    level: if is_stderr && line.to_ascii_lowercase().contains("error") {
                        clipx_downloader::TerminalLevel::Error
                    } else {
                        clipx_downloader::TerminalLevel::Info
                    },
                    line,
                    replace_last,
                };
                let max_lines = self.prefs.terminal.scrollback_limit;
                self.terminal.push(chunk, max_lines);
                if self.page != Page::Terminal {
                    self.terminal_unread = true;
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn add_files_to_converter(
        &mut self,
        paths: Vec<PathBuf>,
        open_tab: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let valid: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_file()).collect();
        if valid.is_empty() {
            return;
        }
        if open_tab {
            if !self.prefs.converter.enabled {
                self.prefs.converter.enabled = true;
                self.save(cx);
            }
            self.page(Page::Converter, w, cx);
        }
        let cfg = self.converter.defaults.clone();
        self.converter.send(ConverterRequest::AddFiles(valid, cfg));
    }

    pub(crate) fn pick_converter_files(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::prompt_for_paths_native(
            w,
            PathPromptOptions {
                files: true,
                directories: false,
                multiple: true,
                prompt: Some(i18n::t("conv-file-picker-title").into()),
            },
            cx,
        );
        cx.spawn_in(w, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.recv().await {
                let _ = this.update_in(cx, |s, w, cx| {
                    s.add_files_to_converter(paths, false, w, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn pick_converter_output_dir(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.converter.selected else {
            return;
        };
        let prompt = crate::prompt_for_paths_native(
            w,
            PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(i18n::t("conv-output-folder").into()),
            },
            cx,
        );
        cx.spawn_in(w, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.recv().await
                && let Some(dir) = paths.into_iter().next()
            {
                let _ = this.update(cx, |s, cx| {
                    s.converter.edit(id, |cfg| cfg.output_dir = dir);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn converter_view(&self, main_w: f32, p: Palette, cx: &Context<Self>) -> AnyElement {
        let conv = &self.converter;

        let caps = &conv.caps;
        let reduce = self.prefs.reduce;
        let two_cols = main_w >= 640.;

        let query = if self.searching {
            self.search.read(cx).value().trim().to_lowercase()
        } else {
            String::new()
        };
        let visible_jobs: Vec<&ConverterJob> = conv
            .jobs
            .iter()
            .filter(|j| {
                query.is_empty()
                    || j.source.file_name.to_lowercase().contains(&query)
                    || j.source.ext.to_lowercase().contains(&query)
            })
            .collect();

        let selected = visible_jobs
            .iter()
            .copied()
            .find(|j| Some(j.id) == conv.selected);
        let total_jobs = conv.jobs.len();
        let active_jobs = conv.active_count();
        let has_startable = conv.jobs.iter().any(|j| j.state.is_startable());
        let has_completed = conv.jobs.iter().any(|j| {
            matches!(
                j.state,
                ConverterState::Completed | ConverterState::Cancelled
            )
        });
        let overall_progress = if total_jobs == 0 {
            0.0
        } else {
            conv.jobs
                .iter()
                .map(|j| match j.state {
                    ConverterState::Completed => 1.0,
                    _ => j.progress.clamp(0.0, 1.0),
                })
                .sum::<f32>()
                / total_jobs as f32
        };

        // 1. Drag & drop zone
        let drop_border = if conv.drag_active { p.accent } else { p.line };
        let drop_bg = if conv.drag_active {
            p.accent.opacity(0.08)
        } else {
            p.rail
        };
        let expansion = if total_jobs == 0 { 1. } else { 0. };
        let drop_zone = col()
            .id("conv-drop-zone")
            .w_full()
            .flex_shrink_0()
            .px_5()
            .justify_center()
            .items_center()
            .rounded(px(10.))
            .border_1()
            .border_dashed()
            .border_color(drop_border)
            .bg(drop_bg)
            .on_drag_move::<ExternalPaths>(cx.listener(|s, _, _, cx| {
                if !s.converter.drag_active {
                    s.converter.drag_active = true;
                    cx.notify();
                }
            }))
            .on_drop::<ExternalPaths>(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                s.converter.drag_active = false;
                let files = paths.paths().to_vec();
                s.add_files_to_converter(files, false, w, cx);
                cx.notify();
            }))
            .child(
                row()
                    .justify_center()
                    .rounded(px(9.))
                    .bg(p.hover)
                    .text_color(if conv.drag_active { p.accent } else { p.dim })
                    .with_spring(
                        "converter-drop-icon",
                        section_spring(expansion, self.prefs.reduce),
                        |d, t| {
                            let t = t.clamp(0., 1.);
                            d.size(px(34. + 10. * t))
                                .child(icon("arrow-left-right").size(px(16. + 4. * t)))
                        },
                    ),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(14.))
                    .text_color(p.text)
                    .child(i18n::t("conv-drop-title")),
            )
            .child(
                caption(i18n::t("conv-drop-desc"), p)
                    .max_w(px(440.))
                    .whitespace_normal()
                    .text_center(),
            )
            .child(
                div().pt(px(4.)).child(
                    Button::new("conv-add-files")
                        .outline()
                        .h(px(34.))
                        .px_4()
                        .rounded(px(7.))
                        .bg(p.bg)
                        .text_color(p.text)
                        .icon(icon("plus").size(px(14.)).text_color(p.accent))
                        .label(i18n::t("conv-add-files"))
                        .on_click(cx.listener(|s, _, w, cx| s.pick_converter_files(w, cx))),
                ),
            );

        // FFmpeg missing warning banner (if unavailable)
        let ffmpeg_banner = (!caps.available).then(|| {
            row()
                .w_full()
                .flex_shrink_0()
                .gap(px(8.))
                .px_3()
                .py(px(10.))
                .rounded(px(8.))
                .bg(p.bad.opacity(0.10))
                .border_1()
                .border_color(p.bad.opacity(0.28))
                .child(
                    icon("circle-alert")
                        .size(px(15.))
                        .flex_shrink_0()
                        .text_color(p.bad),
                )
                .child(
                    caption(i18n::t("conv-ffmpeg-unavailable"), p)
                        .text_size(px(12.))
                        .text_color(p.bad)
                        .whitespace_normal(),
                )
        });

        // 2. Added media list
        let queue_section: Option<AnyElement> = (total_jobs > 0).then(|| {
            let header = row()
                .flex_wrap()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    row()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(13.5))
                                .text_color(p.text)
                                .child(i18n::t("conv-queue-title")),
                        )
                        .child(
                            div()
                                .px(px(7.))
                                .py(px(1.))
                                .rounded_full()
                                .bg(p.badge_bg)
                                .text_size(px(11.))
                                .text_color(p.badge_text)
                                .child(total_jobs.to_string()),
                        ),
                )
                .when(has_completed, |d| {
                    d.child(
                        Button::new("conv-clear")
                            .ghost()
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .icon(icon("eraser").size(px(13.)))
                            .label(i18n::t("conv-clear-completed"))
                            .on_click(cx.listener(|s, _, _, _| {
                                s.converter.send(ConverterRequest::ClearCompleted);
                            })),
                    )
                });

            let list_body: AnyElement = if visible_jobs.is_empty() {
                col()
                    .w_full()
                    .py_6()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(13.))
                            .text_color(p.text)
                            .child(i18n::t("empty-search-title")),
                    )
                    .child(caption(i18n::t("empty-search-desc"), p))
                    .into_any_element()
            } else {
                let rows: Vec<AnyElement> = visible_jobs
                    .into_iter()
                    .map(|job| self.converter_job_row(job, p, main_w, cx))
                    .collect();
                col()
                    .w_full()
                    .gap(px(6.))
                    .on_drop::<ExternalPaths>(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                        s.converter.drag_active = false;
                        let files = paths.paths().to_vec();
                        s.add_files_to_converter(files, false, w, cx);
                        cx.notify();
                    }))
                    .children(rows)
                    .into_any_element()
            };

            col()
                .w_full()
                .flex_shrink_0()
                .gap(px(8.))
                .child(header)
                .child(list_body)
                .into_any_element()
        });

        let settings_cards = selected.map(|job| self.converter_settings(job, two_cols, p, cx));

        // 5. Fixed footer with transient progress and conversion actions.
        let show_overall_bar = active_jobs > 0 || conv.progress_visible;
        let progress_bar_el: Option<AnyElement> = show_overall_bar.then(|| {
            let bar = div()
                .w_full()
                .max_w(px(360.))
                .h(px(4.))
                .rounded_full()
                .bg(p.line)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .bg(p.accent)
                        .w(relative(overall_progress)),
                );
            if conv.progress_fading && !reduce {
                bar.with_animation(
                    "conv-overall-fade",
                    Animation::new(Duration::from_millis(240)).with_easing(gpui::ease_in_out),
                    |d, t| d.opacity(1.0 - t),
                )
                .into_any_element()
            } else {
                bar.into_any_element()
            }
        });

        let convert_selected = Button::new("conv-start-selected")
            .outline()
            .h(px(34.))
            .px_3()
            .rounded(px(7.))
            .disabled(
                !caps.available
                    || !selected.is_some_and(|j| {
                        !j.state.is_active() && j.availability == Availability::Available
                    }),
            )
            .label(i18n::t("conv-convert-selected"))
            .on_click(cx.listener(|s, _, _, _| {
                if let Some(id) = s.converter.selected {
                    s.converter.start_one(id);
                }
            }));
        let convert_btn = Button::new("conv-start-all")
            .primary()
            .h(px(34.))
            .px_4()
            .rounded(px(7.))
            .disabled(
                !caps.available
                    || !conv.jobs.iter().any(|j| {
                        j.availability == Availability::Available && j.state.is_startable()
                    }),
            )
            .icon(icon("arrow-left-right").size(px(14.)))
            .label(i18n::t("conv-convert-all"))
            .on_click(cx.listener(|s, _, _, _| {
                let batch = s
                    .converter
                    .jobs
                    .iter()
                    .filter(|j| j.availability == Availability::Available && j.state.is_startable())
                    .map(|j| (j.id, j.config.clone()))
                    .collect();
                s.converter.send(ConverterRequest::StartBatch(batch));
            }));

        let _ = (
            has_startable,
            overall_progress,
            show_overall_bar,
            progress_bar_el,
        );
        let footer = tool_action_bar(p)
            .when(active_jobs > 0, |d| {
                d.child(
                    Button::new("conv-cancel-all")
                        .ghost()
                        .h(px(34.))
                        .px_3()
                        .rounded(px(7.))
                        .border_1()
                        .border_color(p.line)
                        .bg(p.bg)
                        .icon(icon("circle-stop").size(px(14.)))
                        .label(i18n::t("conv-cancel-all"))
                        .on_click(cx.listener(|s, _, _, _| {
                            s.converter.send(ConverterRequest::CancelAll);
                        })),
                )
            })
            .child(convert_selected)
            .child(convert_btn);

        let body_scroll = col()
            .id("conv-page-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .px_5()
            .pt_4()
            .pb_5()
            .gap_4()
            .child(drop_zone.with_spring(
                "converter-drop-height",
                section_spring(expansion, self.prefs.reduce),
                |d, expansion| {
                    let t = expansion.clamp(0., 1.);
                    d.min_h(relative(t))
                        .py(px(18. + 12. * t))
                        .gap(px(6. + 4. * t))
                },
            ))
            .when_some(queue_section, |d, q| d.child(q))
            .when_some(settings_cards, |d, (output, destination)| {
                d.child(output).child(destination)
            })
            .overflow_y_scrollbar();

        col()
            .flex_1()
            .min_h_0()
            .w_full()
            .when_some(ffmpeg_banner, |d, banner| {
                d.child(div().flex_shrink_0().px_5().pt_4().child(banner))
            })
            .child(body_scroll)
            .when(total_jobs > 0, |d| d.child(footer))
            .into_any_element()
    }

    fn converter_settings(
        &self,
        job: &ConverterJob,
        two_cols: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> (Div, Div) {
        let caps = &self.converter.caps;
        let id = job.id;
        let cfg = &job.config;
        let fmt = cfg.output_format;
        let job_has_video = job.source.has_video;
        let job_has_audio = job.source.has_audio;
        let weak = cx.weak_entity();
        let field_cell = |label: String, control: AnyElement, note: Option<String>| -> AnyElement {
            col()
                .flex_1()
                .min_w_0()
                .gap(px(5.))
                .child(
                    caption(label, p)
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.dim),
                )
                .child(control)
                .when_some(note, |d, n| {
                    d.child(caption(n, p).text_size(px(10.5)).whitespace_normal())
                })
                .into_any_element()
        };

        let mut grid_fields: Vec<AnyElement> = Vec::new();
        {
            let weak_fmt = weak.clone();
            let caps_fmt = caps.clone();
            let fmt_dd = converter_select_button(
                "conv-format-dd",
                fmt.label().into(),
                p,
                move |mut menu, _, _| {
                    menu = menu.scrollable(true).max_h(px(320.));
                    let mut first = true;
                    for (label, formats, supported) in [
                        (
                            "conv-format-video",
                            OutputFormat::VIDEO.as_slice(),
                            job_has_video,
                        ),
                        (
                            "conv-format-audio",
                            OutputFormat::AUDIO.as_slice(),
                            job_has_audio,
                        ),
                        (
                            "conv-format-animated",
                            OutputFormat::ANIMATED.as_slice(),
                            job_has_video,
                        ),
                    ] {
                        if !supported {
                            continue;
                        }
                        if !first {
                            menu = menu.separator();
                        }
                        first = false;
                        menu = menu.label(i18n::t(label));
                        for &f in formats {
                            let w = weak_fmt.clone();
                            menu = menu.item(
                                PopupMenuItem::new(f.label())
                                    .checked(fmt == f)
                                    .disabled(caps_fmt.available && !caps_fmt.supports_format(f))
                                    .on_click(move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.converter.edit(id, |cfg| cfg.sanitize_for_format(f));
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                    }
                    menu
                },
            );
            grid_fields.push(field_cell(i18n::t("conv-format"), fmt_dd, None));
        }

        let remux_active = cfg.remux_only && fmt.supports_remux() && !cfg.extract_audio;
        let show_video_opts = fmt.supports_video() && !remux_active && !cfg.extract_audio;
        if show_video_opts {
            let res_label = if cfg.resolution == "original" {
                i18n::t("conv-original")
            } else {
                format!("{}p", cfg.resolution)
            };
            let w_res = weak.clone();
            let cur_res = cfg.resolution.clone();
            let res_dd =
                converter_select_button("conv-res-dd", res_label, p, move |mut menu, _, _| {
                    for &opt in RESOLUTION_OPTIONS {
                        let lbl = if opt == "original" {
                            i18n::t("conv-original")
                        } else {
                            format!("{opt}p")
                        };
                        let w = w_res.clone();
                        menu = menu.item(PopupMenuItem::new(lbl).checked(cur_res == opt).on_click(
                            move |_, _, cx| {
                                let _ = w.update(cx, |s, cx| {
                                    s.converter.edit(id, |cfg| cfg.resolution = opt.into());
                                    cx.notify();
                                });
                            },
                        ));
                    }
                    menu
                });
            grid_fields.push(field_cell(i18n::t("conv-resolution"), res_dd, None));

            let fps_label = if cfg.fps == "original" {
                i18n::t("conv-original")
            } else {
                format!("{} FPS", cfg.fps)
            };
            let w_fps = weak.clone();
            let cur_fps = cfg.fps.clone();
            let fps_dd =
                converter_select_button("conv-fps-dd", fps_label, p, move |mut menu, _, _| {
                    for &opt in VIDEO_FPS_OPTIONS {
                        let lbl = if opt == "original" {
                            i18n::t("conv-original")
                        } else {
                            format!("{opt} FPS")
                        };
                        let w = w_fps.clone();
                        menu = menu.item(PopupMenuItem::new(lbl).checked(cur_fps == opt).on_click(
                            move |_, _, cx| {
                                let _ = w.update(cx, |s, cx| {
                                    s.converter.edit(id, |cfg| cfg.fps = opt.into());
                                    cx.notify();
                                });
                            },
                        ));
                    }
                    menu
                });
            grid_fields.push(field_cell(i18n::t("conv-fps"), fps_dd, None));

            let vcodecs = fmt.video_codecs();
            if vcodecs.len() > 1 {
                let vc_label = if cfg.video_codec == "auto" {
                    i18n::t("conv-auto")
                } else {
                    cfg.video_codec.to_uppercase()
                };
                let w_vc = weak.clone();
                let cur_vc = cfg.video_codec.clone();
                let vc_dd =
                    converter_select_button("conv-vc-dd", vc_label, p, move |mut menu, _, _| {
                        for &vc in vcodecs {
                            let lbl = if vc == "auto" {
                                i18n::t("conv-auto")
                            } else {
                                vc.to_uppercase()
                            };
                            let w = w_vc.clone();
                            menu =
                                menu.item(PopupMenuItem::new(lbl).checked(cur_vc == vc).on_click(
                                    move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.converter.edit(id, |cfg| cfg.video_codec = vc.into());
                                            cx.notify();
                                        });
                                    },
                                ));
                        }
                        menu
                    });
                grid_fields.push(field_cell(i18n::t("conv-video-codec"), vc_dd, None));
            }

            if fmt.supports_crf() && fmt.category() == MediaCategory::Video {
                let cur_crf = cfg.quality_crf.unwrap_or(23);
                let w_q = weak.clone();
                let q_dd = converter_select_button(
                    "conv-q-dd",
                    quality_label(cur_crf),
                    p,
                    move |mut menu, _, _| {
                        for crf in [18u32, 23, 28, 32] {
                            let w = w_q.clone();
                            menu = menu.item(
                                PopupMenuItem::new(quality_label(crf))
                                    .checked(cur_crf == crf)
                                    .on_click(move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.converter.edit(id, |cfg| {
                                                cfg.quality_crf = Some(crf);
                                                cfg.video_bitrate = "original".into();
                                            });
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        menu
                    },
                );
                grid_fields.push(field_cell(i18n::t("conv-quality"), q_dd, None));

                let vb_label = if cfg.video_bitrate == "original" {
                    i18n::t("conv-auto")
                } else {
                    cfg.video_bitrate.clone()
                };
                let w_vb = weak.clone();
                let cur_vb = cfg.video_bitrate.clone();
                let vb_dd =
                    converter_select_button("conv-vb-dd", vb_label, p, move |mut menu, _, _| {
                        for &br in clipx_converter::formats::VIDEO_BITRATE_OPTIONS {
                            let lbl = if br == "original" {
                                i18n::t("conv-auto")
                            } else {
                                br.to_string()
                            };
                            let w = w_vb.clone();
                            menu =
                                menu.item(PopupMenuItem::new(lbl).checked(cur_vb == br).on_click(
                                    move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.converter
                                                .edit(id, |cfg| cfg.video_bitrate = br.into());
                                            cx.notify();
                                        });
                                    },
                                ));
                        }
                        menu
                    });
                grid_fields.push(field_cell(i18n::t("conv-video-bitrate"), vb_dd, None));
            }
        }

        if job.source.has_audio && fmt.supports_audio() && !remux_active {
            let acodecs = fmt.audio_codecs();
            if acodecs.len() > 1 {
                let ac_label = if cfg.audio_codec == "auto" {
                    i18n::t("conv-auto")
                } else {
                    cfg.audio_codec.to_uppercase()
                };
                let w_ac = weak.clone();
                let cur_ac = cfg.audio_codec.clone();
                let ac_dd =
                    converter_select_button("conv-ac-dd", ac_label, p, move |mut menu, _, _| {
                        for &ac in acodecs {
                            let lbl = if ac == "auto" {
                                i18n::t("conv-auto")
                            } else {
                                ac.to_uppercase()
                            };
                            let w = w_ac.clone();
                            menu =
                                menu.item(PopupMenuItem::new(lbl).checked(cur_ac == ac).on_click(
                                    move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.converter.edit(id, |cfg| cfg.audio_codec = ac.into());
                                            cx.notify();
                                        });
                                    },
                                ));
                        }
                        menu
                    });
                grid_fields.push(field_cell(i18n::t("conv-audio-codec"), ac_dd, None));
            }

            if !matches!(fmt, OutputFormat::Wav | OutputFormat::Flac) {
                let ab_label = if cfg.audio_bitrate == "original" {
                    i18n::t("conv-auto")
                } else {
                    cfg.audio_bitrate.clone()
                };
                let w_ab = weak.clone();
                let cur_ab = cfg.audio_bitrate.clone();
                let ab_dd =
                    converter_select_button("conv-ab-dd", ab_label, p, move |mut menu, _, _| {
                        for &br in clipx_converter::formats::AUDIO_BITRATE_OPTIONS {
                            let lbl = if br == "original" {
                                i18n::t("conv-auto")
                            } else {
                                br.to_string()
                            };
                            let w = w_ab.clone();
                            menu =
                                menu.item(PopupMenuItem::new(lbl).checked(cur_ab == br).on_click(
                                    move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.converter
                                                .edit(id, |cfg| cfg.audio_bitrate = br.into());
                                            cx.notify();
                                        });
                                    },
                                ));
                        }
                        menu
                    });
                grid_fields.push(field_cell(i18n::t("conv-audio-bitrate"), ab_dd, None));
            }
        }

        if show_video_opts && fmt.category() == MediaCategory::Video {
            let cur_accel = cfg.accel_mode;
            let w_acc = weak.clone();
            let acc_dd = converter_select_button(
                "conv-accel-dd",
                accel_label(cur_accel),
                p,
                move |mut menu, _, _| {
                    for mode in [AccelMode::Auto, AccelMode::Hardware, AccelMode::Software] {
                        let w = w_acc.clone();
                        menu = menu.item(
                            PopupMenuItem::new(accel_label(mode))
                                .checked(cur_accel == mode)
                                .on_click(move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.converter.edit(id, |cfg| cfg.accel_mode = mode);
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                    menu
                },
            );
            let backends = caps.detected_backends_summary();
            let hw_caption = if backends.is_empty() {
                i18n::t("conv-accel-none")
            } else {
                i18n::t_args(
                    "conv-accel-detected",
                    &[("backends", backends.join(", ").into())],
                )
            };
            grid_fields.push(field_cell(
                i18n::t("conv-accel-mode"),
                acc_dd,
                Some(hw_caption),
            ));
        }

        // Pack fields into responsive rows of 2 (or 1 on narrow widths)
        let mut field_rows: Vec<AnyElement> = Vec::new();
        if two_cols {
            let mut iter = grid_fields.into_iter();
            while let Some(first) = iter.next() {
                let mut r = row().w_full().items_start().gap_4().child(first);
                if let Some(second) = iter.next() {
                    r = r.child(second);
                } else {
                    r = r.child(div().flex_1().min_w_0());
                }
                field_rows.push(r.into_any_element());
            }
        } else {
            for f in grid_fields {
                field_rows.push(f);
            }
        }

        // Toggle switches
        type ToggleCallback = Box<dyn Fn(&mut Screen, bool, &mut Context<Screen>)>;
        let toggle_cell =
            |id: &'static str, label: String, checked: bool, on_change: ToggleCallback| {
                row()
                    .flex_1()
                    .min_w_0()
                    .min_h(px(32.))
                    .px_3()
                    .py_2()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.bg)
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .text_color(p.text)
                            .child(label),
                    )
                    .child(
                        gpui_component::switch::Switch::new(id)
                            .checked(checked)
                            .color(p.accent)
                            .on_change(cx.listener(move |s, v: &bool, _, cx| {
                                on_change(s, *v, cx);
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            };

        let mut toggle_cells: Vec<AnyElement> = Vec::new();
        if fmt.supports_remux() {
            toggle_cells.push(toggle_cell(
                "conv-remux-sw",
                i18n::t("conv-remux"),
                cfg.remux_only,
                Box::new(move |s, v, _| {
                    s.converter.edit(id, |cfg| {
                        cfg.remux_only = v;
                        if v {
                            cfg.extract_audio = false;
                            cfg.resolution = "original".into();
                            cfg.fps = "original".into();
                        }
                    })
                }),
            ));
        }
        if job.source.has_audio && fmt.category() == MediaCategory::Video && !cfg.remux_only {
            toggle_cells.push(toggle_cell(
                "conv-extract-audio-sw",
                i18n::t("conv-extract-audio"),
                cfg.extract_audio,
                Box::new(move |s, v, _| s.converter.edit(id, |cfg| cfg.extract_audio = v)),
            ));
        }
        if fmt.supports_metadata() {
            toggle_cells.push(toggle_cell(
                "conv-meta-sw",
                i18n::t("conv-preserve-metadata"),
                cfg.preserve_metadata,
                Box::new(move |s, v, _| s.converter.edit(id, |cfg| cfg.preserve_metadata = v)),
            ));
        }
        if job.source.has_subtitles && fmt.supports_subtitles() && !cfg.extract_audio {
            toggle_cells.push(toggle_cell(
                "conv-subs-sw",
                i18n::t("conv-preserve-subtitles"),
                cfg.preserve_subtitles,
                Box::new(move |s, v, _| s.converter.edit(id, |cfg| cfg.preserve_subtitles = v)),
            ));
        }

        let mut toggle_rows: Vec<AnyElement> = Vec::new();
        if two_cols {
            let mut iter = toggle_cells.into_iter();
            while let Some(first) = iter.next() {
                let mut r = row().w_full().items_center().gap_3().child(first);
                if let Some(second) = iter.next() {
                    r = r.child(second);
                } else {
                    r = r.child(div().flex_1().min_w_0());
                }
                toggle_rows.push(r.into_any_element());
            }
        } else {
            for t in toggle_cells {
                toggle_rows.push(t);
            }
        }

        let output_settings_card = col()
            .w_full()
            .flex_shrink_0()
            .p_4()
            .gap_4()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.rail)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(13.5))
                            .text_color(p.text)
                            .child(i18n::t("conv-output-settings")),
                    )
                    .child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(p.accent.opacity(0.14))
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .child(fmt.label()),
                    ),
            )
            .child(col().w_full().gap_3().children(field_rows))
            .when(!toggle_rows.is_empty(), |d| {
                d.child(div().w_full().h(px(1.)).bg(p.line))
                    .child(col().w_full().gap_2().children(toggle_rows))
            });

        // 4. Destination folder section
        let dest_path = if cfg.output_dir.as_os_str().is_empty() {
            clipx_platform::default_converted_dir()
        } else {
            cfg.output_dir.clone()
        };
        let dest_display = dest_path.display().to_string();
        let dest_open = dest_path.clone();
        let destination_card = col()
            .w_full()
            .flex_shrink_0()
            .p_4()
            .gap_2()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.rail)
            .child(
                caption(i18n::t("conv-output-folder"), p)
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.dim),
            )
            .child(
                row()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(34.))
                            .px_3()
                            .rounded(px(7.))
                            .border_1()
                            .border_color(p.line)
                            .bg(p.bg)
                            .flex()
                            .items_center()
                            .child(caption(dest_display, p).text_color(p.text).truncate()),
                    )
                    .child(crate::widgets::with_tooltip(
                        "tip-conv-open-dest",
                        i18n::t("conv-open-folder"),
                        Button::new("conv-open-dest")
                            .ghost()
                            .size(px(34.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(p.line)
                            .bg(p.bg)
                            .icon(icon("folder-open").size(px(15.)))
                            .on_click(move |_, _, _| clipx_platform::open(dest_open.clone())),
                    ))
                    .child(
                        Button::new("conv-browse")
                            .outline()
                            .h(px(34.))
                            .px_4()
                            .rounded(px(7.))
                            .bg(p.bg)
                            .text_color(p.text)
                            .label(i18n::t("conv-browse"))
                            .on_click(
                                cx.listener(|s, _, w, cx| s.pick_converter_output_dir(w, cx)),
                            ),
                    ),
            );

        (output_settings_card, destination_card)
    }

    fn converter_job_row(
        &self,
        job: &ConverterJob,
        p: Palette,
        main_w: f32,
        cx: &Context<Self>,
    ) -> AnyElement {
        let reduce = self.prefs.reduce;
        let id = job.id;
        let state = job.state;
        let deleted = job.availability == Availability::Deleted;
        let weak = cx.weak_entity();
        let (status_glyph, status_color) = match state {
            ConverterState::Pending => ("clock", p.dim),
            ConverterState::Queued => ("clock", p.accent),
            ConverterState::Converting => ("loader-circle", p.accent),
            ConverterState::Completed => ("circle-check", p.ok),
            ConverterState::Failed => ("circle-alert", p.bad),
            ConverterState::Cancelled => ("circle-x", p.dim),
        };
        let status_icon: AnyElement = if state == ConverterState::Converting && !reduce {
            icon(status_glyph)
                .size(px(12.))
                .text_color(status_color)
                .with_animation(
                    ("conv-spin", id as usize),
                    Animation::new(Duration::from_millis(1000)).repeat(),
                    |i, t| i.rotate(Radians(t * std::f32::consts::TAU)),
                )
                .into_any_element()
        } else {
            icon(status_glyph)
                .size(px(12.))
                .text_color(status_color)
                .into_any_element()
        };

        let slot_style = if main_w < 380. {
            crate::media_slot::MediaSlotSize::Compact.style()
        } else {
            crate::media_slot::MediaSlotSize::Regular.style()
        };
        let thumb_path = job
            .source
            .thumbnail_path
            .as_deref()
            .filter(|tp| tp.is_file())
            .unwrap_or_else(|| std::path::Path::new(""));
        let thumb = crate::media_slot::full_bleed_availability_thumbnail(
            ("tool-deleted-thumb", id as usize),
            thumb_path,
            source_media_glyph(job),
            deleted,
            slot_style,
            reduce,
            p,
        );

        let mut transfer_parts: Vec<String> = Vec::new();
        let mut status_parts = vec![conv_state_label(state)];
        if state == ConverterState::Converting {
            if let Some(ref sp) = job.speed {
                transfer_parts.push(sp.clone());
            }
            if job.elapsed_secs > 0 {
                transfer_parts.push(i18n::t_args(
                    "conv-elapsed",
                    &[("time", library::time(job.elapsed_secs).into())],
                ));
            }
            if let Some(eta) = job.eta_secs {
                transfer_parts.push(i18n::t_args(
                    "conv-eta",
                    &[("time", library::time(eta).into())],
                ));
            }
        }
        if job.fell_back_to_software {
            status_parts.push(i18n::t("conv-fallback-sw"));
        }

        let out_path = job.output_path.clone();
        let out_folder = out_path
            .as_ref()
            .and_then(|op| op.parent().map(PathBuf::from))
            .unwrap_or_else(|| job.config.output_dir.clone());
        let menu_data = ConverterMenuData {
            id,
            state,
            deleted,
            file_name: job.source.file_name.clone(),
            source_path: job.source.path.clone(),
            output_path: out_path.clone(),
            output_dir: out_folder.clone(),
            weak: weak.clone(),
            p,
        };
        let more_data_rc = std::rc::Rc::new(menu_data);
        let more_data_ctx = more_data_rc.clone();
        let btn_variant = slot_action_variant(p, cx);
        let more_popover = Button::new(("conv-more-btn", id as usize))
            .custom(btn_variant)
            .size(px(30.))
            .rounded(px(7.))
            .icon(icon("ellipsis").size(px(16.)))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                populate_converter_menu(menu, &more_data_rc)
            });

        let mut actions = row().gap(px(4.)).flex_shrink_0().items_center();
        if state == ConverterState::Completed {
            if let Some(path) = out_path {
                actions = actions.child(crate::widgets::with_tooltip(
                    ("tip-conv-open", id as usize),
                    i18n::t("conv-open-file"),
                    Button::new(("conv-open", id as usize))
                        .custom(btn_variant)
                        .size(px(30.))
                        .rounded(px(7.))
                        .icon(icon("play").size(px(15.)))
                        .on_click(move |_, _, _| clipx_platform::play_media(path.clone())),
                ));
            }
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-conv-dir", id as usize),
                i18n::t("conv-open-folder"),
                Button::new(("conv-dir", id as usize))
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon("folder-open").size(px(15.)))
                    .on_click(move |_, _, _| clipx_platform::open(out_folder.clone())),
            ));
        } else if matches!(state, ConverterState::Failed | ConverterState::Cancelled) && !deleted {
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-conv-retry", id as usize),
                i18n::t("conv-retry"),
                Button::new(("conv-retry", id as usize))
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon("rotate-cw").size(px(15.)))
                    .on_click(cx.listener(move |s, _, _, _| {
                        s.converter.start_one(id);
                    })),
            ));
        } else if state.is_active() {
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-conv-cancel", id as usize),
                i18n::t("conv-cancel"),
                Button::new(("conv-cancel", id as usize))
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon("circle-stop").size(px(15.)))
                    .on_click(cx.listener(move |s, _, _, _| {
                        s.converter.send(ConverterRequest::Cancel(id));
                    })),
            ));
        } else {
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-conv-remove", id as usize),
                i18n::t("conv-remove"),
                Button::new(("conv-remove", id as usize))
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon("x").size(px(15.)))
                    .on_click(cx.listener(move |s, _, _, _| {
                        s.converter.send(ConverterRequest::RemoveJob(id));
                    })),
            ));
        }
        actions = actions.child(more_popover);

        let mono = mono_font(cx);
        let pct_text = i18n::fmt_percent(job.progress.clamp(0.0, 1.0) * 100.0);
        let status_block: AnyElement = if state == ConverterState::Converting {
            col()
                .w_full()
                .min_w_0()
                .pt(px(7.))
                .gap(px(5.))
                .child(crate::media_slot::compact_progress_bar(
                    job.progress,
                    p.accent,
                    p,
                ))
                .child(
                    row()
                        .w_full()
                        .min_w_0()
                        .min_h(px(15.))
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(p.dim)
                                .child(transfer_parts.join(" · ")),
                        )
                        .child(
                            row()
                                .flex_shrink_0()
                                .items_center()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_secondary)
                                        .child(pct_text),
                                )
                                .child(div().text_size(px(11.)).text_color(p.dim).child("·"))
                                .child(status_icon)
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(status_color)
                                        .child(status_parts.join(" · ")),
                                ),
                        ),
                )
                .into_any_element()
        } else {
            row()
                .pt(px(3.))
                .gap(px(6.))
                .items_center()
                .child(status_icon)
                .child(
                    caption(status_parts.join(" · "), p)
                        .text_color(status_color)
                        .truncate(),
                )
                .into_any_element()
        };
        let info = col()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(library::media_title_row(
                self.prefs.metadata.show_type_icons,
                icon(source_media_glyph(job))
                    .size(px(13.))
                    .flex_shrink_0()
                    .text_color(p.dim)
                    .into_any_element(),
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(13.5))
                    .when_else(
                        job.availability == Availability::Deleted,
                        |d| d.line_through().text_color(p.dim),
                        |d| d.flex_1().text_color(p.text),
                    )
                    .child(job.source.file_name.clone())
                    .into_any_element(),
                (job.availability == Availability::Deleted).then(|| {
                    library::deleted_badge(("conv-deleted", id as usize), p).into_any_element()
                }),
            ))
            .child(caption(format_source_meta(job), p).truncate())
            .child(status_block)
            .when_some(job.error.clone(), |d, err| {
                d.child(caption(err, p).text_color(p.bad).truncate())
            });

        let selected = self.converter.selected == Some(id);
        crate::media_slot::media_slot_card(("conv-job", id as usize), slot_style, selected, p)
            .on_click(cx.listener(move |s, _, _, cx| {
                s.converter.selected = Some(id);
                cx.notify();
            }))
            .child(thumb)
            .child(crate::media_slot::media_slot_content(
                slot_style,
                info,
                Some(actions.into_any_element()),
            ))
            .context_menu(move |menu, _, _| populate_converter_menu(menu, &more_data_ctx))
            .into_any_element()
    }
}
