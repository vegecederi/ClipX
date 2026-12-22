use super::*;
use gpui_component::WindowExt;
pub fn time(sec: u64) -> String {
    if sec >= 3600 {
        format!("{}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60)
    } else {
        format!("{}:{:02}", sec / 60, sec % 60)
    }
}
pub fn format_bytes(bytes: u64) -> String {
    i18n::fmt_bytes(bytes)
}
/// Formats a Unix timestamp (seconds) as a locale-aware date and time.
pub fn format_timestamp(secs: i64) -> String {
    let sod = secs.rem_euclid(86_400);
    let hour = sod / 3600;
    let min = (sod % 3600) / 60;
    format!(
        "{} {hour:02}:{min:02}",
        i18n::fmt_date_unix(secs.max(0) as u64)
    )
}
pub fn metadata_summary(j: &Job, prefs: &MetadataPrefs) -> String {
    if !prefs.show_technical {
        return String::new();
    }
    let is_audio = j.media_kind() == MediaKind::Audio;
    let mut parts: Vec<String> = Vec::new();
    if prefs.format && !j.output.is_empty() {
        parts.push(j.output.to_uppercase());
    }
    if prefs.resolution
        && !is_audio
        && let Some(h) = j
            .meta
            .height
            .or_else(|| (j.format.height > 0).then_some(j.format.height))
    {
        parts.push(format!("{h}p"));
    }
    if prefs.fps
        && !is_audio
        && let Some(fps) = j.meta.fps.or(j.format.fps)
        && fps > 0.0
    {
        parts.push(format!("{:.0} FPS", fps.round()));
    }
    if prefs.codecs {
        let vc = if is_audio {
            ""
        } else if !j.meta.video_codec.is_empty() {
            j.meta.video_codec.as_str()
        } else {
            j.format.vcodec.as_str()
        };
        let ac = if !j.meta.audio_codec.is_empty() {
            j.meta.audio_codec.as_str()
        } else {
            j.format.acodec.as_str()
        };
        match (vc.is_empty(), ac.is_empty()) {
            (false, false) => parts.push(format!("{}/{}", vc.to_uppercase(), ac.to_uppercase())),
            (false, true) => parts.push(vc.to_uppercase()),
            (true, false) => {
                if !(prefs.format && ac.eq_ignore_ascii_case(&j.output)) {
                    parts.push(ac.to_uppercase());
                }
            }
            (true, true) => {}
        }
    }
    if prefs.bitrate
        && let Some(br) = j.meta.bitrate_kbps.or(j.format.bitrate_kbps)
        && br > 0
    {
        parts.push(format!("{br} kbps"));
    }
    if prefs.duration
        && let Some(d) = j.meta.duration
        && d > 0
    {
        parts.push(time(d));
    }
    if prefs.file_size
        && let Some(sz) = j.meta.size_bytes.or(j.format.bytes)
        && sz > 0
    {
        parts.push(format_bytes(sz));
    }
    if prefs.author && !j.meta.author.is_empty() {
        parts.push(j.meta.author.clone());
    }
    if prefs.platform && !j.meta.platform.is_empty() {
        parts.push(j.meta.platform.clone());
    }
    if prefs.completion_date
        && j.state == State::Completed
        && let Some(ts) = j.meta.completed_at
    {
        parts.push(format_timestamp(ts));
    }
    parts.join(" · ")
}
fn menu_row(
    label: impl Into<SharedString>,
    shortcut: &'static str,
    p: Palette,
) -> impl IntoElement {
    menu_row_enabled(label, shortcut, true, p)
}
fn menu_row_enabled(
    label: impl Into<SharedString>,
    shortcut: &'static str,
    enabled: bool,
    p: Palette,
) -> impl IntoElement {
    let label: SharedString = label.into();
    let fg = if enabled { p.text } else { p.dim.opacity(0.45) };
    let sc_fg = if enabled { p.dim } else { p.dim.opacity(0.35) };
    row()
        .w_full()
        .justify_between()
        .gap_4()
        .child(div().text_size(px(13.)).text_color(fg).child(label))
        .when(!shortcut.is_empty(), |d| {
            d.child(caption(shortcut, p).text_size(px(11.)).text_color(sc_fg))
        })
}
fn speed(v: f64) -> String {
    i18n::fmt_speed(v.abs())
}
#[derive(Default)]
pub struct Speed(pub HashMap<i64, f64>);
impl Render for Speed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(speed(self.0.values().sum::<f64>().max(0.0)))
    }
}
#[derive(Default)]
pub struct Meter(pub Progress);
impl Render for Meter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let v = self.0;
        let fill = div()
            .h_full()
            .bg(p.accent)
            .with_spring(
                "progress",
                spring(v.fraction, cx.reduce_motion()),
                |d, t| d.w(relative(t.clamp(0., 1.))),
            )
            .into_any_element();
        col()
            .gap_1()
            .child(caption(
                format!(
                    "{:.1}%   ·   {}   {}",
                    v.fraction * 100.,
                    speed(v.speed),
                    v.eta
                        .map(|n| format!("·   {} left", time(n)))
                        .unwrap_or_default()
                ),
                p,
            ))
            .child(div().h(px(3.)).rounded(px(2.)).bg(p.line).child(fill))
    }
}
pub fn thumbnail(path: &std::path::Path, width: f32, height: f32, p: Palette) -> Div {
    let radius = px(5.);
    row()
        .justify_center()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .rounded(radius)
        .overflow_hidden()
        .bg(p.hover)
        .text_color(p.dim)
        .when_else(
            path.as_os_str().is_empty(),
            |d| d.child(icon("film")),
            |d| {
                d.child(
                    img(path.to_owned())
                        .size_full()
                        .rounded(radius)
                        .object_fit(ObjectFit::Cover),
                )
            },
        )
}
impl Screen {
    pub fn visible(&self, cx: &App) -> Vec<usize> {
        let query = if self.searching {
            self.search.read(cx).value().to_lowercase()
        } else {
            String::new()
        };
        self.jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| {
                let page = match self.page {
                    Page::Downloads => true,
                    Page::Queue => {
                        matches!(j.state, State::Queued | State::Paused | State::Interrupted)
                    }
                    Page::Completed => j.state == State::Completed,
                    Page::History => {
                        matches!(j.state, State::Completed | State::Failed | State::Cancelled)
                    }
                    Page::Video => j.media_kind() == MediaKind::Video,
                    Page::Audio => j.media_kind() == MediaKind::Audio,
                    Page::Playlists => j.playlist,
                    Page::Other => j.media_kind() == MediaKind::Other,
                    Page::Terminal | Page::Settings => false,
                };
                page && match self.filter {
                    1 => j.media_kind() == MediaKind::Video,
                    2 => j.media_kind() == MediaKind::Audio,
                    3 => j.state == State::Failed,
                    _ => true,
                } && (query.is_empty() || j.name.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn navigate(&mut self, forward: bool, cx: &mut Context<Self>) {
        let indices = self.visible(cx);
        if indices.is_empty() {
            return;
        }
        let current = indices
            .iter()
            .position(|&i| self.selected.contains(&self.jobs[i].id));
        let index = current
            .map(|i| {
                if forward {
                    (i + 1).min(indices.len() - 1)
                } else {
                    i.saturating_sub(1)
                }
            })
            .unwrap_or_default();
        self.selected = HashSet::from([self.jobs[indices[index]].id]);
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        cx.notify()
    }
    pub fn copy(&self, cx: &mut App) {
        let urls = self
            .jobs
            .iter()
            .filter(|j| self.selected.contains(&j.id))
            .map(|j| j.url.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if !urls.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(urls))
        }
    }
    pub fn remove(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            return;
        }
        let ids = self.selected.clone();
        let tx = self.tx.clone();
        w.open_dialog(cx, move |dialog, _, _| {
            let ids = ids.clone();
            let tx = tx.clone();
            let confirm = move || {
                for id in &ids {
                    let _ = tx.try_send(Request::Remove(*id));
                }
            };
            let enter = confirm.clone();
            dialog
                .centered()
                .w(px(385.))
                .title(i18n::t("dialog-remove-title"))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .child("Active downloads will stop. Files already on disk will be kept."),
                )
                .on_ok(move |_, _, _| {
                    enter();
                    true
                })
                .footer(
                    row()
                        .justify_end()
                        .child(
                            Button::new("cancel")
                                .ghost()
                                .label(i18n::t("action-cancel"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("delete")
                                .danger()
                                .label(i18n::t("dialog-remove-confirm"))
                                .on_click(move |_, w, cx| {
                                    confirm();
                                    w.close_dialog(cx)
                                }),
                        ),
                )
        });
    }
    pub fn delete_file_confirm(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else {
            return;
        };
        let name = job.name.clone();
        let tx = self.tx.clone();
        w.open_dialog(cx, move |dialog, _, _| {
            let tx = tx.clone();
            let confirm = move || {
                let _ = tx.try_send(Request::DeleteFile(id));
            };
            let enter = confirm.clone();
            dialog
                .centered()
                .w(px(410.))
                .title(i18n::t("dialog-delete-title"))
                .child(div().w_full().min_w_0().child(format!(
                    "\"{name}\" will be moved to the system trash (or deleted) and removed from ClipX."
                )))
                .on_ok(move |_, _, _| {
                    enter();
                    true
                })
                .footer(
                    row()
                        .justify_end()
                        .child(
                            Button::new("cancel-del-file")
                                .ghost()
                                .label(i18n::t("action-cancel"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-del-file")
                                .danger()
                                .label(i18n::t("dialog-delete-confirm"))
                                .on_click(move |_, w, cx| {
                                    confirm();
                                    w.close_dialog(cx)
                                }),
                        ),
                )
        });
    }
    pub fn show_properties(&self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(j) = self.jobs.iter().find(|j| j.id == id).cloned() else {
            return;
        };
        let p = Palette::for_app(cx);
        let is_audio = j.media_kind() == MediaKind::Audio;
        let codecs = {
            let vc = if is_audio {
                ""
            } else if !j.meta.video_codec.is_empty() {
                j.meta.video_codec.as_str()
            } else {
                j.format.vcodec.as_str()
            };
            let ac = if !j.meta.audio_codec.is_empty() {
                j.meta.audio_codec.as_str()
            } else {
                j.format.acodec.as_str()
            };
            match (vc.is_empty(), ac.is_empty()) {
                (false, false) => format!("{} / {}", vc.to_uppercase(), ac.to_uppercase()),
                (false, true) => vc.to_uppercase(),
                (true, false) => ac.to_uppercase(),
                (true, true) => "—".into(),
            }
        };
        let res = if is_audio {
            "—".into()
        } else {
            j.meta
                .height
                .or_else(|| (j.format.height > 0).then_some(j.format.height))
                .map(|h| format!("{h}p"))
                .unwrap_or_else(|| "—".into())
        };
        let fps = if is_audio {
            "—".into()
        } else {
            j.meta
                .fps
                .or(j.format.fps)
                .map(|f| format!("{f:.1} FPS"))
                .unwrap_or_else(|| "—".into())
        };
        let bitrate = j
            .meta
            .bitrate_kbps
            .or(j.format.bitrate_kbps)
            .map(|b| format!("{b} kbps"))
            .unwrap_or_else(|| "—".into());
        let duration = j
            .meta
            .duration
            .filter(|&d| d > 0)
            .map(time)
            .unwrap_or_else(|| "—".into());
        let size = j
            .meta
            .size_bytes
            .or(j.format.bytes)
            .filter(|&s| s > 0)
            .map(format_bytes)
            .unwrap_or_else(|| "—".into());
        let file_path = if j.file.as_os_str().is_empty() {
            j.folder.display().to_string()
        } else {
            j.file.display().to_string()
        };
        let created = j
            .meta
            .created_at
            .map(format_timestamp)
            .unwrap_or_else(|| "—".into());
        let completed = j
            .meta
            .completed_at
            .map(format_timestamp)
            .unwrap_or_else(|| "—".into());

        w.open_dialog(cx, move |dialog, _, _| {
            let prop_row = |k: &'static str, v: String, copy_val: Option<String>| {
                row()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(caption(k, p).w(px(108.)).flex_shrink_0())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(META_FONT)
                            .text_size(px(12.))
                            .text_color(p.text)
                            .child(v),
                    )
                    .when_some(copy_val, |d, val| {
                        d.child(
                            tool(
                                SharedString::from(format!("copy-prop-{k}")),
                                "copy",
                                "Copy value",
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(val.clone()))
                            }),
                        )
                    })
            };
            let body = col()
                .gap(px(6.))
                .child(
                    row()
                        .gap_3()
                        .pb_2()
                        .border_b_1()
                        .border_color(p.line)
                        .child(thumbnail(&j.thumbnail, 88., 50., p))
                        .child(
                            col()
                                .flex_1()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(j.name.clone()),
                                )
                                .child(caption(format!("{:?}", j.state), p)),
                        ),
                )
                .child(prop_row("URL", j.url.clone(), Some(j.url.clone())))
                .child(prop_row("File", file_path.clone(), Some(file_path.clone())))
                .child(prop_row(
                    "Platform",
                    if j.meta.platform.is_empty() {
                        "—".into()
                    } else {
                        j.meta.platform.clone()
                    },
                    None,
                ))
                .child(prop_row(
                    "Author",
                    if j.meta.author.is_empty() {
                        "—".into()
                    } else {
                        j.meta.author.clone()
                    },
                    None,
                ))
                .child(prop_row("Format", j.output.to_uppercase(), None))
                .child(prop_row("Codecs", codecs.clone(), None))
                .child(prop_row("Resolution", res.clone(), None))
                .child(prop_row("FPS", fps.clone(), None))
                .child(prop_row("Bitrate", bitrate.clone(), None))
                .child(prop_row("Duration", duration.clone(), None))
                .child(prop_row("Size", size.clone(), None))
                .child(prop_row("Added", created.clone(), None))
                .child(prop_row("Completed", completed.clone(), None));
            dialog
                .centered()
                .w(px(500.))
                .title(i18n::t("props-title"))
                .child(body)
                .footer(
                    row().justify_end().child(
                        Button::new("close-props")
                            .ghost()
                            .label(i18n::t("action-close"))
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    ),
                )
        });
    }
    pub fn edit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected.len() != 1 {
            return;
        }
        if let Some(j) = self
            .jobs
            .iter()
            .find(|j| self.selected.contains(&j.id) && !j.state.running())
        {
            self.editing = Some(j.id);
            set(&self.rename, j.name.clone(), w, cx);
            focus(&self.rename, w, cx);
            cx.notify()
        }
    }
    fn item(&self, j: &Job, p: Palette, cx: &Context<Self>) -> AnyElement {
        let id = j.id;
        let selected = self.selected.contains(&id);
        let done = j.state == State::Completed;
        let failed = j.state == State::Failed;
        let editing = self.editing == Some(id);
        let stopped = j.state.retryable();
        let file = j.file.clone();
        let folder = j.folder.clone();
        let mut info = col().flex_1().gap(px(3.));
        if editing {
            info = info.child(Input::new(&self.rename).small())
        } else {
            info = info.child(
                div()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(j.name.clone()),
            )
        }
        let meta_line = metadata_summary(j, &self.prefs.metadata);
        let full_meta_tooltip = metadata_summary(j, &MetadataPrefs::default());
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let show_completed_status = if done {
            j.meta
                .completed_at
                .map(|ts| now_secs.saturating_sub(ts) < 6)
                .unwrap_or(false)
        } else {
            true
        };
        let completed_opacity = if done {
            j.meta
                .completed_at
                .map(|ts| {
                    let age = now_secs.saturating_sub(ts);
                    if age < 5 { 1.0 } else { 0.0 }
                })
                .unwrap_or(0.0)
        } else {
            1.0
        };
        let status_text = if let Some(secs) = j.retry_in_secs {
            i18n::t_args(
                "retry-attempt-status",
                &[
                    ("attempt", j.retry_count.into()),
                    ("max", self.prefs.max_auto_retries.into()),
                    ("secs", secs.into()),
                ],
            )
        } else {
            state_label(j.state)
        };
        info = info.child(
            row()
                .min_w_0()
                .gap(px(6.))
                .when(!meta_line.is_empty(), |d| {
                    let tip = full_meta_tooltip.clone();
                    d.child(
                        caption(meta_line, p)
                            .id(("meta", id as usize))
                            .min_w_0()
                            .when(!tip.is_empty(), |c| {
                                c.tooltip(move |w, cx| {
                                    gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                                })
                            }),
                    )
                    .when(show_completed_status, |d| {
                        d.child(caption("·", p).flex_shrink_0().opacity(completed_opacity))
                    })
                })
                .when(show_completed_status, |d| {
                    d.child(
                        caption(status_text, p)
                            .flex_shrink_0()
                            .opacity(completed_opacity)
                            .text_color(if done {
                                p.ok
                            } else if failed {
                                p.bad
                            } else {
                                p.dim
                            }),
                    )
                }),
        );
        if j.state == State::Downloading {
            info = info.child(self.meters[&id].clone())
        }
        if failed {
            info = info.child(caption(j.error.clone(), p).text_color(p.bad))
        }
        let weak = cx.weak_entity();
        let state = j.state;
        let url = j.url.clone();
        let title_str = j.name.clone();
        let file_path_str = if j.file.as_os_str().is_empty() {
            j.folder.display().to_string()
        } else {
            j.file.display().to_string()
        };
        let folder_for_menu = j.folder.clone();
        let handle = self.focus.clone();
        let error = j.error.clone();
        let error_for_menu = j.error.clone();
        let has_retry_timer = j.retry_in_secs.is_some();
        let enter_enabled = self.prefs.open_on_enter;
        let mut actions = row()
            .id(("job-actions", id as usize))
            .gap(px(4.))
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation());
        if done {
            actions = actions
                .child(
                    tool("open", "play", "Open file")
                        .on_click(cx.listener(move |s, _, w, cx| s.open_completed_job(id, w, cx))),
                )
                .child(
                    tool("folder", "folder-open", "Open destination")
                        .on_click(move |_, _, _| clipx_platform::open(folder.clone())),
                )
        } else {
            if failed {
                actions = actions.child(tool("details", "info", "View error").on_click(
                    cx.listener(move |s, _, _, cx| {
                        s.error = error.clone();
                        cx.notify()
                    }),
                ))
            }
            actions = actions.child(
                tool(
                    "pause",
                    if stopped { "play" } else { "pause" },
                    if stopped {
                        "Resume / retry"
                    } else {
                        "Pause download"
                    },
                )
                .on_click(cx.listener(move |s, _, _, _| {
                    s.send(if stopped {
                        Request::Resume(id)
                    } else {
                        Request::Pause(id)
                    })
                })),
            )
        }
        if j.state.running() || j.state == State::Queued {
            actions = actions.child(
                tool("cancel-job", "circle-stop", "Cancel download")
                    .on_click(cx.listener(move |s, _, _, _| s.send(Request::Cancel(id)))),
            );
        }
        actions = actions.child(tool("remove", "trash", "Remove from library").on_click(
            cx.listener(move |s, _, w, cx| {
                s.selected = HashSet::from([id]);
                s.remove(w, cx)
            }),
        ));
        let _ = file;
        let line = row()
            .id(("job", id as usize))
            .h(px(90.))
            .w_full()
            .gap_3()
            .border_b_1()
            .border_color(p.line)
            .px_3()
            .when(selected, |d| d.bg(p.selected))
            .when(!selected, |d| d.hover(|d| d.bg(p.hover)))
            .when(!editing, |d| {
                d.on_click(cx.listener(move |s, ev: &ClickEvent, w, cx| {
                    s.selected = HashSet::from([id]);
                    w.focus(&s.focus, cx);
                    if ev.click_count() == 2 && s.prefs.open_on_double_click {
                        s.open_completed_job(id, w, cx);
                    }
                    cx.notify()
                }))
            })
            .child(thumbnail(&j.thumbnail, 94., 54., p))
            .child(info)
            .child(actions);
        line.context_menu(move |menu, _, _| {
            let mut m = menu.action_context(handle.clone()).min_w(px(230.));
            match state {
                State::Completed => {
                    let w_open = weak.clone();
                    let w_rename = weak.clone();
                    let w_props = weak.clone();
                    let w_term = weak.clone();
                    let w_again = weak.clone();
                    let w_remove = weak.clone();
                    let w_delete = weak.clone();
                    let u1 = url.clone();
                    let u2 = url.clone();
                    let u3 = url.clone();
                    let t1 = title_str.clone();
                    let fp = file_path_str.clone();
                    let fold = folder_for_menu.clone();
                    let open_sc = if enter_enabled { "Enter" } else { "" };
                    m = m
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-open-file"), open_sc, p)
                            })
                            .icon(icon("play").small())
                            .accessibility_label(i18n::t("ctx-open-file"))
                            .on_click(move |_, w, cx| {
                                let _ = w_open.update(cx, |s, cx| s.open_completed_job(id, w, cx));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-open-folder"), "", p)
                            })
                            .icon(icon("folder-open").small())
                            .accessibility_label(i18n::t("ctx-open-folder"))
                            .on_click(move |_, _, _| clipx_platform::open(fold.clone())),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-copy-url"), "Ctrl+C", p)
                            })
                            .icon(icon("copy").small())
                            .accessibility_label(i18n::t("ctx-copy-url"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()))
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-copy-title"), "", p)
                            })
                            .icon(icon("copy").small())
                            .accessibility_label(i18n::t("ctx-copy-title"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(t1.clone()))
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-copy-path"), "", p)
                            })
                            .icon(icon("copy").small())
                            .accessibility_label(i18n::t("ctx-copy-path"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(fp.clone()))
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-open-source"), "", p)
                            })
                            .icon(icon("external-link").small())
                            .accessibility_label(i18n::t("ctx-open-source"))
                            .on_click(move |_, _, _| clipx_platform::open(u2.clone().into())),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-rename"), "F2", p)
                            })
                            .icon(icon("pencil").small())
                            .accessibility_label(i18n::t("ctx-rename"))
                            .on_click(move |_, w, cx| {
                                let _ = w_rename.update(cx, |s, cx| {
                                    s.selected = HashSet::from([id]);
                                    s.edit(w, cx)
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-properties"), "Alt+Enter", p)
                            })
                            .icon(icon("info").small())
                            .accessibility_label(i18n::t("ctx-properties"))
                            .on_click(move |_, w, cx| {
                                let _ = w_props.update(cx, |s, cx| s.show_properties(id, w, cx));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-view-in-terminal"), "", p)
                            })
                            .icon(icon("terminal").small())
                            .accessibility_label(i18n::t("ctx-view-in-terminal"))
                            .on_click(move |_, w, cx| {
                                let _ = w_term.update(cx, |s, cx| s.view_in_terminal(id, w, cx));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-download-again"), "", p)
                            })
                            .icon(icon("download").small())
                            .accessibility_label(i18n::t("ctx-download-again"))
                            .on_click(move |_, w, cx| {
                                let _ = w_again.update(cx, |s, cx| {
                                    s.page(Page::Downloads, w, cx);
                                    set(&s.url, u3.clone(), w, cx);
                                    s.inspect(w, cx);
                                });
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-remove-from-list"), "Del", p)
                            })
                            .icon(icon("trash").small())
                            .accessibility_label(i18n::t("ctx-remove-from-list"))
                            .on_click(move |_, w, cx| {
                                let _ = w_remove.update(cx, |s, cx| {
                                    s.selected = HashSet::from([id]);
                                    s.remove(w, cx)
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new(i18n::t("ctx-delete-file"))
                                .danger()
                                .icon(icon("trash").small())
                                .on_click(move |_, w, cx| {
                                    let _ = w_delete
                                        .update(cx, |s, cx| s.delete_file_confirm(id, w, cx));
                                }),
                        );
                }
                State::Downloading | State::Processing => {
                    let w_pause = weak.clone();
                    let w_cancel = weak.clone();
                    let w_props = weak.clone();
                    let w_term = weak.clone();
                    let u1 = url.clone();
                    let u2 = url.clone();
                    m = m
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-pause"), "", p)
                            })
                            .icon(icon("pause").small())
                            .accessibility_label(i18n::t("ctx-pause"))
                            .on_click(move |_, _, cx| {
                                let _ = w_pause.update(cx, |s, _| s.send(Request::Pause(id)));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-cancel"), "", p)
                            })
                            .icon(icon("circle-stop").small())
                            .accessibility_label(i18n::t("ctx-cancel"))
                            .on_click(move |_, _, cx| {
                                let _ = w_cancel.update(cx, |s, _| s.send(Request::Cancel(id)));
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-copy-url"), "Ctrl+C", p)
                            })
                            .icon(icon("copy").small())
                            .accessibility_label(i18n::t("ctx-copy-url"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()))
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-open-source"), "", p)
                            })
                            .icon(icon("external-link").small())
                            .accessibility_label(i18n::t("ctx-open-source"))
                            .on_click(move |_, _, _| clipx_platform::open(u2.clone().into())),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-properties"), "Alt+Enter", p)
                            })
                            .icon(icon("info").small())
                            .accessibility_label(i18n::t("ctx-properties"))
                            .on_click(move |_, w, cx| {
                                let _ = w_props.update(cx, |s, cx| s.show_properties(id, w, cx));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-view-in-terminal"), "", p)
                            })
                            .icon(icon("terminal").small())
                            .accessibility_label(i18n::t("ctx-view-in-terminal"))
                            .on_click(move |_, w, cx| {
                                let _ = w_term.update(cx, |s, cx| s.view_in_terminal(id, w, cx));
                            }),
                        );
                }
                State::Queued => {
                    let w_start = weak.clone();
                    let w_up = weak.clone();
                    let w_down = weak.clone();
                    let w_props = weak.clone();
                    let w_term = weak.clone();
                    let w_remove = weak.clone();
                    let u1 = url.clone();
                    m = m
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-start-now"), "", p)
                            })
                            .icon(icon("play").small())
                            .accessibility_label(i18n::t("ctx-start-now"))
                            .on_click(move |_, _, cx| {
                                let _ = w_start.update(cx, |s, _| s.send(Request::StartNow(id)));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-move-up"), "", p)
                            })
                            .icon(icon("chevron-up").small())
                            .accessibility_label(i18n::t("ctx-move-up"))
                            .on_click(move |_, _, cx| {
                                let _ = w_up.update(cx, |s, _| s.send(Request::MoveQueue(id, -1)));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-move-down"), "", p)
                            })
                            .icon(icon("chevron-down").small())
                            .accessibility_label(i18n::t("ctx-move-down"))
                            .on_click(move |_, _, cx| {
                                let _ = w_down.update(cx, |s, _| s.send(Request::MoveQueue(id, 1)));
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-copy-url"), "Ctrl+C", p)
                            })
                            .icon(icon("copy").small())
                            .accessibility_label(i18n::t("ctx-copy-url"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()))
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-properties"), "Alt+Enter", p)
                            })
                            .icon(icon("info").small())
                            .accessibility_label(i18n::t("ctx-properties"))
                            .on_click(move |_, w, cx| {
                                let _ = w_props.update(cx, |s, cx| s.show_properties(id, w, cx));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-view-in-terminal"), "", p)
                            })
                            .icon(icon("terminal").small())
                            .accessibility_label(i18n::t("ctx-view-in-terminal"))
                            .on_click(move |_, w, cx| {
                                let _ = w_term.update(cx, |s, cx| s.view_in_terminal(id, w, cx));
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-remove-from-queue"), "Del", p)
                            })
                            .icon(icon("trash").small())
                            .accessibility_label(i18n::t("ctx-remove-from-queue"))
                            .on_click(move |_, w, cx| {
                                let _ = w_remove.update(cx, |s, cx| {
                                    s.selected = HashSet::from([id]);
                                    s.remove(w, cx)
                                });
                            }),
                        );
                }
                State::Failed | State::Interrupted | State::Paused | State::Cancelled => {
                    let w_retry = weak.clone();
                    let w_err = weak.clone();
                    let w_props = weak.clone();
                    let w_term = weak.clone();
                    let w_remove = weak.clone();
                    let u1 = url.clone();
                    let err_msg = error_for_menu.clone();
                    let resume_key = if matches!(state, State::Paused | State::Interrupted) {
                        "ctx-resume"
                    } else {
                        "ctx-retry"
                    };
                    let w_cancel_retry = weak.clone();
                    m = m
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t(resume_key), "", p)
                            })
                            .icon(icon("play").small())
                            .accessibility_label(i18n::t(resume_key))
                            .on_click(move |_, _, cx| {
                                let _ = w_retry.update(cx, |s, _| s.send(Request::Resume(id)));
                            }),
                        )
                        .when(has_retry_timer, |menu| {
                            menu.item(
                                PopupMenuItem::element(move |_, _| {
                                    menu_row(i18n::t("ctx-cancel-retry"), "", p)
                                })
                                .icon(icon("circle-stop").small())
                                .accessibility_label(i18n::t("ctx-cancel-retry"))
                                .on_click(move |_, _, cx| {
                                    let _ = w_cancel_retry
                                        .update(cx, |s, _| s.send(Request::CancelRetry(id)));
                                }),
                            )
                        })
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-copy-url"), "Ctrl+C", p)
                            })
                            .icon(icon("copy").small())
                            .accessibility_label(i18n::t("ctx-copy-url"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()))
                            }),
                        )
                        .when(!err_msg.is_empty(), |menu| {
                            let err_msg = err_msg.clone();
                            menu.item(
                                PopupMenuItem::element(move |_, _| {
                                    menu_row(i18n::t("ctx-view-error"), "", p)
                                })
                                .icon(icon("circle-alert").small())
                                .accessibility_label(i18n::t("ctx-view-error"))
                                .on_click(move |_, _, cx| {
                                    let _ = w_err.update(cx, |s, cx| {
                                        s.error = err_msg.clone();
                                        cx.notify();
                                    });
                                }),
                            )
                        })
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-properties"), "Alt+Enter", p)
                            })
                            .icon(icon("info").small())
                            .accessibility_label(i18n::t("ctx-properties"))
                            .on_click(move |_, w, cx| {
                                let _ = w_props.update(cx, |s, cx| s.show_properties(id, w, cx));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-view-in-terminal"), "", p)
                            })
                            .icon(icon("terminal").small())
                            .accessibility_label(i18n::t("ctx-view-in-terminal"))
                            .on_click(move |_, w, cx| {
                                let _ = w_term.update(cx, |s, cx| s.view_in_terminal(id, w, cx));
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-remove-from-list"), "Del", p)
                            })
                            .icon(icon("trash").small())
                            .accessibility_label(i18n::t("ctx-remove-from-list"))
                            .on_click(move |_, w, cx| {
                                let _ = w_remove.update(cx, |s, cx| {
                                    s.selected = HashSet::from([id]);
                                    s.remove(w, cx)
                                });
                            }),
                        );
                }
            }
            m
        })
        .into_any_element()
    }
    pub fn list(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let indices = self.visible(cx);
        if indices.is_empty() {
            let (glyph, title, hint) = if self.searching {
                (
                    "search",
                    i18n::t("empty-search-title"),
                    i18n::t("empty-search-desc"),
                )
            } else if self.filter != 0 {
                (
                    "funnel-x",
                    i18n::t("empty-filter-title"),
                    i18n::t("empty-search-desc"),
                )
            } else {
                match self.page {
                    Page::Downloads => (
                        "arrow-down-to-line",
                        i18n::t("empty-downloads-title"),
                        i18n::t("empty-downloads-desc"),
                    ),
                    Page::Queue => (
                        "list-video",
                        i18n::t("empty-queue-title"),
                        i18n::t("empty-queue-desc"),
                    ),
                    Page::Completed => (
                        "circle-check",
                        i18n::t("empty-completed-title"),
                        i18n::t("empty-completed-desc"),
                    ),
                    Page::History => (
                        "rotate-ccw-clock",
                        i18n::t("empty-history-title"),
                        i18n::t("empty-history-desc"),
                    ),
                    Page::Video => (
                        "film",
                        i18n::t("empty-video-title"),
                        i18n::t("empty-video-desc"),
                    ),
                    Page::Audio => (
                        "music",
                        i18n::t("empty-audio-title"),
                        i18n::t("empty-audio-desc"),
                    ),
                    Page::Playlists => (
                        "list-video",
                        i18n::t("empty-playlists-title"),
                        i18n::t("empty-playlists-desc"),
                    ),
                    Page::Other => (
                        "file",
                        i18n::t("empty-other-title"),
                        i18n::t("empty-other-desc"),
                    ),
                    Page::Terminal | Page::Settings => ("settings", String::new(), String::new()),
                }
            };
            let empty_view = col()
                .flex_1()
                .justify_center()
                .items_center()
                .gap_2()
                .pb(px(55.))
                .child(
                    row()
                        .size(px(48.))
                        .justify_center()
                        .rounded(px(10.))
                        .bg(p.hover)
                        .text_color(p.dim)
                        .mb_1()
                        .child(icon(glyph).large()),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.))
                        .child(title),
                )
                .child(caption(hint, p));
            return self
                .wrap_downloads_bg_menu(empty_view.into_any_element(), p, cx)
                .into_any_element();
        }
        let entity = cx.entity();
        let list_el = uniform_list("library", indices.len(), move |range, _, cx| {
            entity.update(cx, |s, cx| {
                range
                    .map(|i| s.item(&s.jobs[indices[i]], p, cx))
                    .collect::<Vec<_>>()
            })
        })
        .track_scroll(&self.scroll)
        .flex_1()
        .size_full();
        self.wrap_downloads_bg_menu(list_el.into_any_element(), p, cx)
            .into_any_element()
    }

    fn wrap_downloads_bg_menu(
        &self,
        child: AnyElement,
        p: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        if self.page != Page::Downloads {
            return col().flex_1().size_full().child(child).into_any_element();
        }
        let weak = cx.weak_entity();
        let has_any = !self.jobs.is_empty();
        let has_active = self.jobs.iter().any(|j| {
            matches!(
                j.state,
                State::Queued | State::Downloading | State::Processing
            )
        });
        let has_paused = self
            .jobs
            .iter()
            .any(|j| matches!(j.state, State::Paused | State::Interrupted));
        let has_failed = self
            .jobs
            .iter()
            .any(|j| matches!(j.state, State::Failed | State::Cancelled));
        let has_completed = self.jobs.iter().any(|j| j.state == State::Completed);
        let root_folder = if self.prefs.folder.as_os_str().is_empty() {
            clipx_platform::directories().1
        } else {
            self.prefs.folder.clone()
        };
        col()
            .id("downloads-bg-area")
            .flex_1()
            .size_full()
            .child(child)
            .context_menu(move |menu, _, _| {
                let w1 = weak.clone();
                let w2 = weak.clone();
                let w3 = weak.clone();
                let w4 = weak.clone();
                let w5 = weak.clone();
                let w6 = weak.clone();
                let w7 = weak.clone();
                let w8 = weak.clone();
                let folder = root_folder.clone();
                menu.item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row(i18n::t("action-smart-download"), "", p)
                    })
                    .icon(icon("zap").small())
                    .on_click(move |_, w, cx| {
                        let _ = w1.update(cx, |s, cx| s.smart_download(w, cx));
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row(i18n::t("action-custom-download"), "", p)
                    })
                    .icon(icon("sliders-horizontal").small())
                    .on_click(move |_, w, cx| {
                        let _ = w2.update(cx, |s, cx| s.custom_download(w, cx));
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row(i18n::t("ctx-paste-url"), "Ctrl+N", p)
                    })
                    .icon(icon("clipboard").small())
                    .on_click(move |_, w, cx| {
                        if let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            let _ = w3.update(cx, |s, cx| {
                                set(&s.url, clip.trim().to_string(), w, cx);
                                focus(&s.url, w, cx);
                            });
                        } else {
                            let _ = w3.update(cx, |s, cx| focus(&s.url, w, cx));
                        }
                    }),
                )
                .separator()
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-select-all"), "Ctrl+A", has_any, p)
                    })
                    .icon(icon("check-check").small().text_color(if has_any {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!has_any)
                    .on_click(move |_, _, cx| {
                        if !has_any {
                            return;
                        }
                        let _ = w4.update(cx, |s, cx| {
                            s.selected = s.jobs.iter().map(|j| j.id).collect();
                            cx.notify();
                        });
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-pause-all"), "", has_active, p)
                    })
                    .icon(icon("pause").small().text_color(if has_active {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!has_active)
                    .on_click(move |_, _, cx| {
                        if !has_active {
                            return;
                        }
                        let _ = w5.update(cx, |s, _| s.send(Request::PauseAll));
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-resume-all"), "", has_paused, p)
                    })
                    .icon(icon("play").small().text_color(if has_paused {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!has_paused)
                    .on_click(move |_, _, cx| {
                        if !has_paused {
                            return;
                        }
                        let _ = w6.update(cx, |s, _| s.send(Request::ResumeAll));
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-retry-failed"), "", has_failed, p)
                    })
                    .icon(icon("rotate-cw").small().text_color(if has_failed {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!has_failed)
                    .on_click(move |_, _, cx| {
                        if !has_failed {
                            return;
                        }
                        let _ = w7.update(cx, |s, _| s.send(Request::RetryFailed));
                    }),
                )
                .separator()
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-clear-completed"), "", has_completed, p)
                    })
                    .icon(icon("eraser").small().text_color(if has_completed {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!has_completed)
                    .on_click(move |_, _, cx| {
                        if !has_completed {
                            return;
                        }
                        let _ = w8.update(cx, |s, _| s.send(Request::ClearCompleted));
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row(i18n::t("ctx-open-downloads-folder"), "", p)
                    })
                    .icon(icon("folder-open").small())
                    .on_click(move |_, _, _| {
                        let _ = std::fs::create_dir_all(&folder);
                        clipx_platform::open(folder.clone());
                    }),
                )
            })
            .into_any_element()
    }
}
