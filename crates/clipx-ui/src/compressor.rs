use super::*;
use clipx_compressor::{
    COMPRESS_AUDIO_BITRATES, COMPRESS_AUDIO_CODECS, COMPRESS_IMAGE_FORMATS,
    COMPRESS_IMAGE_RESOLUTIONS, COMPRESS_PRESETS, COMPRESS_SAMPLE_RATES,
    COMPRESS_VIDEO_AUDIO_CODECS, COMPRESS_VIDEO_BITRATES, COMPRESS_VIDEO_CODECS, CompressKind,
    CompressionConfig, CompressionMode, CompressorEvent, CompressorJob, CompressorRequest,
    CompressorState, SizeEstimate, estimate_compressed_size, reduction_stats,
};
use clipx_core::AccelMode;
use clipx_media::{FfmpegCapabilities, RESOLUTION_OPTIONS, VIDEO_FPS_OPTIONS};
use gpui::ExternalPaths;

pub(crate) struct CompressorUi {
    pub tx: async_channel::Sender<CompressorRequest>,
    pub caps: FfmpegCapabilities,
    pub jobs: Vec<CompressorJob>,
    selected: Option<i64>,
    pub default_output_dir: PathBuf,
    pub drag_active: bool,
    pub progress_visible: bool,
    pub progress_fading: bool,
    pub was_compressing: bool,
    pub progress_timer: Option<Task<()>>,
}

impl CompressorUi {
    pub fn new(tx: async_channel::Sender<CompressorRequest>) -> Self {
        Self {
            tx,
            caps: FfmpegCapabilities::default(),
            jobs: Vec::new(),
            selected: None,
            default_output_dir: clipx_platform::default_compressed_dir(),
            drag_active: false,
            progress_visible: false,
            progress_fading: false,
            was_compressing: false,
            progress_timer: None,
        }
    }

    pub fn send(&self, req: CompressorRequest) {
        let _ = self.tx.try_send(req);
    }

    pub fn active_count(&self) -> usize {
        self.jobs.iter().filter(|j| j.state.is_active()).count()
    }

    fn edit(&mut self, id: i64, change: impl FnOnce(&mut CompressionConfig)) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            change(&mut job.config);
            let cfg = Box::new(job.config.clone());
            self.send(CompressorRequest::UpdateConfig(id, cfg));
        }
    }

    fn start_one(&self, id: i64) {
        if let Some(job) = self
            .jobs
            .iter()
            .find(|j| j.id == id && !j.state.is_active())
        {
            self.send(CompressorRequest::StartOne(
                id,
                Box::new(job.config.clone()),
            ));
        }
    }
}

fn cmp_mode_label(mode: CompressionMode) -> String {
    i18n::t(match mode {
        CompressionMode::Quality => "cmp-mode-quality",
        CompressionMode::Balanced => "cmp-mode-balanced",
        CompressionMode::MaxCompression => "cmp-mode-max",
        CompressionMode::Custom => "cmp-mode-custom",
    })
}

fn cmp_state_label(state: CompressorState) -> String {
    i18n::t(match state {
        CompressorState::Pending => "cmp-state-pending",
        CompressorState::Queued => "cmp-state-queued",
        CompressorState::Compressing => "cmp-state-compressing",
        CompressorState::Completed => "cmp-state-completed",
        CompressorState::Failed => "cmp-state-failed",
        CompressorState::Cancelled => "cmp-state-cancelled",
    })
}

fn cmp_accel_label(mode: AccelMode) -> String {
    i18n::t(match mode {
        AccelMode::Auto => "conv-accel-auto",
        AccelMode::Hardware => "conv-accel-hw",
        AccelMode::Software => "conv-accel-sw",
    })
}

fn cmp_media_glyph(kind: CompressKind) -> &'static str {
    match kind {
        CompressKind::Video => "video",
        CompressKind::Audio => "music",
        CompressKind::Image => "image",
    }
}

fn format_cmp_meta(job: &CompressorJob) -> String {
    let s = &job.source;
    let mut parts = Vec::new();
    if !s.ext.is_empty() {
        parts.push(s.ext.to_uppercase());
    }
    if s.width > 0 && s.height > 0 {
        parts.push(format!("{}×{}", s.width, s.height));
    }
    if job.kind == CompressKind::Video
        && let Some(fps) = s.fps
    {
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

fn cmp_select_button(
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

struct CompressorMenuData {
    id: i64,
    state: CompressorState,
    deleted: bool,
    file_name: String,
    source_path: PathBuf,
    output_path: Option<PathBuf>,
    output_dir: PathBuf,
    weak: WeakEntity<Screen>,
    p: Palette,
}

fn populate_compressor_menu(
    menu: gpui_component::menu::PopupMenu,
    data: &CompressorMenuData,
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

    if state == CompressorState::Completed {
        if let Some(op) = data.output_path.clone() {
            m = m.item(
                PopupMenuItem::element(move |_, _| {
                    library::menu_row(i18n::t("cmp-open-file"), "", p)
                })
                .icon(icon("play").small())
                .accessibility_label(i18n::t("cmp-open-file"))
                .on_click(move |_, _, _| clipx_platform::play_media(op.clone())),
            );
        }
        let fold = out_folder.clone();
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                library::menu_row(i18n::t("cmp-open-folder"), "", p)
            })
            .icon(icon("folder-open").small())
            .accessibility_label(i18n::t("cmp-open-folder"))
            .on_click(move |_, _, _| clipx_platform::open(fold.clone())),
        );
    }
    if !deleted {
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                library::menu_row(i18n::t("cmp-open-source-folder"), "", p)
            })
            .icon(icon("folder").small())
            .accessibility_label(i18n::t("cmp-open-source-folder"))
            .on_click(move |_, _, _| clipx_platform::open(src_folder.clone())),
        );
    }
    m = m
        .separator()
        .item(
            PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("cmp-copy-name"), "", p))
                .icon(icon("copy").small())
                .accessibility_label(i18n::t("cmp-copy-name"))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(name_copy.clone()))
                }),
        )
        .item(
            PopupMenuItem::element(move |_, _| {
                library::menu_row(i18n::t("cmp-copy-source-path"), "", p)
            })
            .icon(icon("copy").small())
            .accessibility_label(i18n::t("cmp-copy-source-path"))
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(src_copy.clone()))
            }),
        );
    if let Some(op) = out_copy {
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                library::menu_row(i18n::t("cmp-copy-output-path"), "", p)
            })
            .icon(icon("copy").small())
            .accessibility_label(i18n::t("cmp-copy-output-path"))
            .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(op.clone()))),
        );
    }
    m = m.separator();
    if matches!(state, CompressorState::Failed | CompressorState::Cancelled) && !deleted {
        let w = data.weak.clone();
        m = m.item(
            PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("cmp-retry"), "", p))
                .icon(icon("rotate-cw").small())
                .accessibility_label(i18n::t("cmp-retry"))
                .on_click(move |_, _, cx| {
                    let _ = w.update(cx, |s, _| s.compressor.send(CompressorRequest::Retry(id)));
                }),
        );
    }
    if state.is_active() {
        let w = data.weak.clone();
        m = m.item(
            PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("cmp-cancel"), "", p))
                .icon(icon("circle-stop").small())
                .accessibility_label(i18n::t("cmp-cancel"))
                .on_click(move |_, _, cx| {
                    let _ = w.update(cx, |s, _| s.compressor.send(CompressorRequest::Cancel(id)));
                }),
        );
    }
    let w = data.weak.clone();
    m.item(
        PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("cmp-remove"), "", p))
            .icon(icon("trash").small())
            .accessibility_label(i18n::t("cmp-remove"))
            .on_click(move |_, _, cx| {
                let _ = w.update(cx, |s, _| {
                    s.compressor.send(CompressorRequest::RemoveJob(id))
                });
            }),
    )
}

impl Screen {
    fn sync_compressor_progress_visibility(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let active = self.compressor.active_count();
        if active > 0 {
            self.compressor.was_compressing = true;
            self.compressor.progress_visible = true;
            self.compressor.progress_fading = false;
            self.compressor.progress_timer = None;
        } else if self.compressor.was_compressing {
            self.compressor.was_compressing = false;
            let done_count = self
                .compressor
                .jobs
                .iter()
                .filter(|j| j.state == CompressorState::Completed)
                .count();
            if done_count > 1 {
                let title = i18n::t("notif-batch-cmp-completed");
                let body = format!("{done_count} {}", i18n::t("cmp-tab-label"));
                dispatch_native_notification(
                    &self.prefs,
                    w.is_window_active(),
                    false,
                    "compression",
                    title,
                    body,
                    None,
                    None,
                );
            }
            self.compressor.progress_visible = true;
            self.compressor.progress_fading = false;
            let reduce = self.prefs.reduce;
            self.compressor.progress_timer = Some(cx.spawn_in(w, async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let should_fade = this
                    .update(cx, |s, cx| {
                        if s.compressor.active_count() > 0 {
                            return false;
                        }
                        if reduce {
                            s.compressor.progress_visible = false;
                            s.compressor.progress_fading = false;
                            cx.notify();
                            return false;
                        }
                        s.compressor.progress_fading = true;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if should_fade {
                    cx.background_executor()
                        .timer(Duration::from_millis(260))
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        if s.compressor.active_count() == 0 && s.compressor.progress_fading {
                            s.compressor.progress_visible = false;
                            s.compressor.progress_fading = false;
                            cx.notify();
                        }
                    });
                }
            }));
        }
    }

    pub(crate) fn receive_compressor(
        &mut self,
        ev: CompressorEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            CompressorEvent::Capabilities(caps) => {
                self.compressor.caps = *caps;
            }
            CompressorEvent::JobUpdated(mut job) => {
                let newly_done = job.state == CompressorState::Completed
                    && !self
                        .compressor
                        .jobs
                        .iter()
                        .any(|old| old.id == job.id && old.state == CompressorState::Completed);
                let newly_failed = job.state == CompressorState::Failed
                    && !self
                        .compressor
                        .jobs
                        .iter()
                        .any(|old| old.id == job.id && old.state == CompressorState::Failed);
                if newly_done {
                    if self.compressor.jobs.len() <= 1 {
                        let open_path = job.output_path.clone().filter(|p| p.exists());
                        let open_folder = open_path
                            .as_ref()
                            .and_then(|p| p.parent().map(std::path::Path::to_path_buf));
                        dispatch_native_notification(
                            &self.prefs,
                            w.is_window_active(),
                            false,
                            "compression",
                            i18n::t("cmp-notif-completed"),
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
                        "compression",
                        i18n::t("cmp-notif-failed"),
                        job.source.file_name.clone(),
                        None,
                        None,
                    );
                }
                if let Some(old) = self.compressor.jobs.iter_mut().find(|j| j.id == job.id) {
                    if job.source.thumbnail_path.is_none() && old.source.thumbnail_path.is_some() {
                        job.source.thumbnail_path = old.source.thumbnail_path.clone();
                    }
                    *old = *job;
                } else {
                    self.compressor.selected.get_or_insert(job.id);
                    self.compressor.jobs.push(*job);
                    self.sync_tool_monitor(cx);
                }
                self.sync_compressor_progress_visibility(w, cx);
            }
            CompressorEvent::ThumbnailReady { id, path } => {
                if let Some(job) = self.compressor.jobs.iter_mut().find(|j| j.id == id) {
                    job.source.thumbnail_path = Some(path);
                }
            }
            CompressorEvent::Progress {
                id,
                fraction,
                speed,
                elapsed_secs,
                eta_secs,
            } => {
                if let Some(job) = self.compressor.jobs.iter_mut().find(|j| j.id == id) {
                    job.progress = fraction;
                    if speed.is_some() {
                        job.speed = speed;
                    }
                    job.elapsed_secs = elapsed_secs;
                    job.eta_secs = eta_secs;
                }
                self.sync_compressor_progress_visibility(w, cx);
            }
            CompressorEvent::JobRemoved(id) => {
                self.compressor.jobs.retain(|j| j.id != id);
                self.sync_tool_monitor(cx);
                if self.compressor.selected == Some(id) {
                    self.compressor.selected = self.compressor.jobs.first().map(|j| j.id);
                }
                if self.compressor.jobs.is_empty() {
                    self.compressor.progress_visible = false;
                    self.compressor.progress_fading = false;
                    self.compressor.was_compressing = false;
                    self.compressor.progress_timer = None;
                }
            }
            CompressorEvent::Notice {
                is_warning: _,
                message,
            } => {
                self.notice = Some(message);
            }
            CompressorEvent::Error(e) => {
                self.error = e;
            }
            CompressorEvent::Log {
                job_id,
                title,
                pid,
                line,
                is_stderr,
                replace_last,
            } => {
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

    pub(crate) fn add_files_to_compressor(
        &mut self,
        paths: Vec<PathBuf>,
        navigate: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut to_add = Vec::new();
        let mut existing_id = None;
        for path in paths {
            if !path.is_file() {
                continue;
            }
            if let Some(found) = self.compressor.jobs.iter().find(|j| j.source.path == path) {
                existing_id.get_or_insert(found.id);
                continue;
            }
            to_add.push(path);
        }
        if !to_add.is_empty() {
            let out = self.compressor.default_output_dir.clone();
            self.compressor
                .send(CompressorRequest::AddFiles(to_add, out));
        } else if let Some(id) = existing_id {
            self.compressor.selected = Some(id);
        }
        if navigate {
            self.page(Page::Compressor, w, cx);
        }
        cx.notify();
    }

    fn pick_compressor_files(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::prompt_for_paths_native(
            w,
            PathPromptOptions {
                files: true,
                directories: false,
                multiple: true,
                prompt: Some(i18n::t("cmp-file-picker-title").into()),
            },
            cx,
        );
        cx.spawn_in(w, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.recv().await {
                let _ = this.update_in(cx, |s, w, cx| {
                    s.add_files_to_compressor(paths, false, w, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn pick_compressor_output_dir(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::prompt_for_paths_native(
            w,
            PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(i18n::t("cmp-output-folder").into()),
            },
            cx,
        );
        cx.spawn_in(w, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.recv().await
                && let Some(dir) = paths.into_iter().next()
            {
                let _ = this.update(cx, |s, cx| {
                    s.compressor.default_output_dir = dir.clone();
                    s.compressor.edit(id, |c| c.output_dir = dir);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn compressor_view(
        &self,
        main_w: f32,
        p: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let cmp = &self.compressor;
        let caps = &cmp.caps;
        let two_cols = main_w >= 640.;

        let query = if self.searching {
            self.search.read(cx).value().trim().to_lowercase()
        } else {
            String::new()
        };
        let visible_jobs: Vec<&CompressorJob> = cmp
            .jobs
            .iter()
            .filter(|j| {
                query.is_empty()
                    || j.source.file_name.to_lowercase().contains(&query)
                    || j.source.ext.to_lowercase().contains(&query)
            })
            .collect();

        let total_jobs = cmp.jobs.len();
        let done_jobs = cmp
            .jobs
            .iter()
            .filter(|j| j.state == CompressorState::Completed)
            .count();
        let active_jobs = cmp.active_count();
        let ready_jobs = cmp
            .jobs
            .iter()
            .filter(|j| {
                j.availability == Availability::Available
                    && matches!(
                        j.state,
                        CompressorState::Pending
                            | CompressorState::Failed
                            | CompressorState::Cancelled
                    )
            })
            .count();
        let _ = (
            done_jobs,
            ready_jobs,
            cmp.progress_visible,
            cmp.progress_fading,
        );
        let has_completed = cmp.jobs.iter().any(|j| {
            matches!(
                j.state,
                CompressorState::Completed | CompressorState::Cancelled
            )
        });
        let selected_job = visible_jobs
            .iter()
            .copied()
            .find(|j| Some(j.id) == cmp.selected);

        let is_empty = total_jobs == 0;
        let expansion = if is_empty { 1. } else { 0. };
        let drop_border = if cmp.drag_active { p.accent } else { p.line };
        let drop_bg = if cmp.drag_active {
            p.accent.opacity(0.08)
        } else {
            p.rail
        };
        let drop_zone = col()
            .id("cmp-drop-zone")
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
                if !s.compressor.drag_active {
                    s.compressor.drag_active = true;
                    cx.notify();
                }
            }))
            .on_drop::<ExternalPaths>(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                s.compressor.drag_active = false;
                s.add_files_to_compressor(paths.paths().to_vec(), false, w, cx);
                cx.notify();
            }))
            .child(
                row()
                    .justify_center()
                    .rounded(px(9.))
                    .bg(p.hover)
                    .text_color(if cmp.drag_active { p.accent } else { p.dim })
                    .with_spring(
                        "compressor-drop-icon",
                        section_spring(expansion, self.prefs.reduce),
                        |d, t| {
                            let t = t.clamp(0., 1.);
                            d.size(px(34. + 10. * t))
                                .child(icon("minimize-2").size(px(16. + 4. * t)))
                        },
                    ),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(14.))
                    .text_color(p.text)
                    .child(i18n::t("cmp-drop-title")),
            )
            .child(
                caption(i18n::t("cmp-drop-desc"), p)
                    .max_w(px(460.))
                    .whitespace_normal()
                    .text_center(),
            )
            .child(
                div().pt(px(4.)).child(
                    Button::new("cmp-add-files")
                        .outline()
                        .h(px(34.))
                        .px_4()
                        .rounded(px(7.))
                        .bg(p.bg)
                        .text_color(p.text)
                        .icon(icon("plus").size(px(14.)).text_color(p.accent))
                        .label(i18n::t("cmp-add-files"))
                        .on_click(cx.listener(|s, _, w, cx| s.pick_compressor_files(w, cx))),
                ),
            );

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
                    caption(i18n::t("cmp-ffmpeg-unavailable"), p)
                        .text_size(px(12.))
                        .text_color(p.bad)
                        .whitespace_normal(),
                )
        });

        let queue_section: Option<AnyElement> = (!is_empty).then(|| {
            let header = row()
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
                                .child(i18n::t("cmp-queue-title")),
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
                        Button::new("cmp-clear")
                            .ghost()
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .icon(icon("eraser").size(px(13.)))
                            .label(i18n::t("cmp-clear-completed"))
                            .on_click(cx.listener(|s, _, _, _| {
                                s.compressor.send(CompressorRequest::ClearCompleted);
                            })),
                    )
                });

            let rows: Vec<AnyElement> = visible_jobs
                .iter()
                .map(|job| self.compressor_job_row(job, main_w, p, cx))
                .collect();

            col()
                .w_full()
                .flex_shrink_0()
                .gap(px(8.))
                .child(header)
                .child(
                    col()
                        .w_full()
                        .gap(px(6.))
                        .on_drop::<ExternalPaths>(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                            s.compressor.drag_active = false;
                            s.add_files_to_compressor(paths.paths().to_vec(), false, w, cx);
                            cx.notify();
                        }))
                        .children(rows),
                )
                .into_any_element()
        });

        let selected_panel = selected_job.map(|job| self.compressor_settings(job, two_cols, p, cx));

        let can_compress_sel = caps.available
            && selected_job
                .is_some_and(|j| !j.state.is_active() && j.availability == Availability::Available);
        let can_compress_all = caps.available
            && cmp.jobs.iter().any(|j| {
                j.availability == Availability::Available
                    && matches!(
                        j.state,
                        CompressorState::Pending
                            | CompressorState::Failed
                            | CompressorState::Cancelled
                    )
            });
        let footer = tool_action_bar(p)
            .when(active_jobs > 0, |d| {
                d.child(
                    Button::new("cmp-cancel-all")
                        .outline()
                        .h(px(34.))
                        .px_3()
                        .rounded(px(7.))
                        .icon(icon("circle-stop").size(px(14.)))
                        .label(i18n::t("cmp-cancel-all"))
                        .on_click(cx.listener(|s, _, _, _| {
                            s.compressor.send(CompressorRequest::CancelAll);
                        })),
                )
            })
            .child(
                Button::new("cmp-start-selected")
                    .outline()
                    .h(px(34.))
                    .px_3()
                    .rounded(px(7.))
                    .disabled(!can_compress_sel)
                    .label(i18n::t("cmp-compress-selected"))
                    .on_click(cx.listener(|s, _, _, _| {
                        if let Some(id) = s.compressor.selected {
                            s.compressor.start_one(id);
                        }
                    })),
            )
            .child(
                Button::new("cmp-start-all")
                    .primary()
                    .h(px(34.))
                    .px_4()
                    .rounded(px(7.))
                    .disabled(!can_compress_all)
                    .icon(icon("minimize-2").size(px(14.)))
                    .label(i18n::t("cmp-compress-all"))
                    .on_click(cx.listener(|s, _, _, _| {
                        s.compressor.send(CompressorRequest::StartAll);
                    })),
            );

        let body_scroll = col()
            .id("cmp-page-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .px_5()
            .pt_4()
            .pb_5()
            .gap_4()
            .child(drop_zone.with_spring(
                "compressor-drop-height",
                section_spring(expansion, self.prefs.reduce),
                |d, expansion| {
                    let t = expansion.clamp(0., 1.);
                    d.min_h(relative(t))
                        .py(px(18. + 12. * t))
                        .gap(px(6. + 4. * t))
                },
            ))
            .when_some(queue_section, |d, q| d.child(q))
            .when_some(selected_panel, |d, (cmp_card, settings_card, dest_card)| {
                d.child(cmp_card).child(settings_card).child(dest_card)
            })
            .overflow_y_scrollbar();

        col()
            .flex_1()
            .min_h_0()
            .w_full()
            .when_some(ffmpeg_banner, |d, b| {
                d.child(div().flex_shrink_0().px_5().pt_4().child(b))
            })
            .child(body_scroll)
            .when(!is_empty, |d| d.child(footer))
            .into_any_element()
    }

    fn compressor_settings(
        &self,
        job: &CompressorJob,
        two_cols: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> (AnyElement, AnyElement, AnyElement) {
        let id = job.id;
        let kind = job.kind;
        let cfg = &job.config;
        let source = &job.source;
        let caps = &self.compressor.caps;
        let weak = cx.weak_entity();
        let locked = job.state.is_active();

        // 1. File Size Comparison card
        let orig_bytes = source.size_bytes;
        let est = estimate_compressed_size(source, cfg);
        let (est_size_str, est_red_str) = match est {
            SizeEstimate::Estimated { bytes, is_target } => {
                let (pct, saved) = reduction_stats(orig_bytes, bytes);
                let sz = library::format_bytes(bytes);
                let sz_lbl = if is_target {
                    i18n::t_args("cmp-estimate-target", &[("size", sz.into())])
                } else {
                    format!("~{sz}")
                };
                let red_lbl = if saved >= 0 {
                    format!(
                        "-{:.1}% ({})",
                        pct,
                        i18n::t_args(
                            "cmp-saved",
                            &[("size", library::format_bytes(saved as u64).into())]
                        )
                    )
                } else {
                    format!(
                        "+{:.1}% ({})",
                        -pct,
                        i18n::t_args(
                            "cmp-larger",
                            &[("size", library::format_bytes((-saved) as u64).into())],
                        )
                    )
                };
                (sz_lbl, red_lbl)
            }
            SizeEstimate::Unavailable => (i18n::t("cmp-estimate-unavailable"), "—".into()),
        };

        let (final_size_str, actual_red_str, actual_color) = match job.final_size_bytes {
            Some(fb) => {
                let (pct, saved) = reduction_stats(orig_bytes, fb);
                let red_lbl = if saved >= 0 {
                    format!(
                        "-{:.1}% ({})",
                        pct,
                        i18n::t_args(
                            "cmp-saved",
                            &[("size", library::format_bytes(saved as u64).into())]
                        )
                    )
                } else {
                    format!(
                        "+{:.1}% ({})",
                        -pct,
                        i18n::t_args(
                            "cmp-larger",
                            &[("size", library::format_bytes((-saved) as u64).into())],
                        )
                    )
                };
                (
                    library::format_bytes(fb),
                    red_lbl,
                    if saved >= 0 { p.ok } else { p.bad },
                )
            }
            None => (i18n::t("cmp-pending-final"), "—".into(), p.dim),
        };

        let stat_cell = |label: String, value: String, color: Hsla| -> AnyElement {
            col()
                .flex_1()
                .min_w(px(120.))
                .gap(px(3.))
                .p_3()
                .rounded(px(8.))
                .bg(p.bg)
                .border_1()
                .border_color(p.line)
                .child(caption(label, p).text_size(px(11.)))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .truncate()
                        .child(value),
                )
                .into_any_element()
        };

        let comparison_card = col()
            .w_full()
            .flex_shrink_0()
            .p_4()
            .gap_3()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.rail)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(13.5))
                    .text_color(p.text)
                    .child(i18n::t("cmp-comparison-title")),
            )
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .gap_2()
                    .child(stat_cell(
                        i18n::t("cmp-original-size"),
                        library::format_bytes(orig_bytes),
                        p.text,
                    ))
                    .child(stat_cell(
                        i18n::t("cmp-estimated-size"),
                        est_size_str,
                        p.text,
                    ))
                    .child(stat_cell(
                        i18n::t("cmp-estimated-reduction"),
                        est_red_str,
                        p.dim,
                    ))
                    .child(stat_cell(
                        i18n::t("cmp-final-size"),
                        final_size_str,
                        actual_color,
                    ))
                    .child(stat_cell(
                        i18n::t("cmp-actual-reduction"),
                        actual_red_str,
                        actual_color,
                    )),
            )
            .into_any_element();

        // 2. Settings card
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

        let mut fields: Vec<AnyElement> = Vec::new();
        {
            let w_m = weak.clone();
            let cur_mode = cfg.mode;
            let src_clone = source.clone();
            let dd = cmp_select_button(
                "cmp-mode-dd",
                cmp_mode_label(cur_mode),
                p,
                move |mut m, _, _| {
                    for mode in [
                        CompressionMode::Quality,
                        CompressionMode::Balanced,
                        CompressionMode::MaxCompression,
                        CompressionMode::Custom,
                    ] {
                        let w = w_m.clone();
                        let s_ref = src_clone.clone();
                        m = m.item(
                            PopupMenuItem::new(cmp_mode_label(mode))
                                .checked(cur_mode == mode)
                                .on_click(move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| c.apply_mode(mode, kind, &s_ref));
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                    m
                },
            );
            fields.push(field_cell(i18n::t("cmp-mode"), dd, None));
        }

        type ToggleFn = Box<dyn Fn(&mut Screen, bool, &mut Context<Screen>)>;
        let toggle_cell = |tid: &'static str, label: String, checked: bool, on_change: ToggleFn| {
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
                    gpui_component::switch::Switch::new(tid)
                        .checked(checked)
                        .disabled(locked)
                        .color(p.accent)
                        .on_change(cx.listener(move |s, v: &bool, _, cx| {
                            on_change(s, *v, cx);
                            cx.notify();
                        })),
                )
                .into_any_element()
        };
        let mut toggles: Vec<AnyElement> = Vec::new();

        match kind {
            CompressKind::Video => {
                let w_vc = weak.clone();
                let cur_vc = cfg.video_codec.clone();
                let vc_lbl = if cur_vc == "auto" {
                    i18n::t("cmp-auto")
                } else {
                    cur_vc.to_uppercase()
                };
                fields.push(field_cell(
                    i18n::t("cmp-video-codec"),
                    cmp_select_button("cmp-vc-dd", vc_lbl, p, move |mut m, _, _| {
                        for &vc in COMPRESS_VIDEO_CODECS {
                            let lbl = if vc == "auto" {
                                i18n::t("cmp-auto")
                            } else {
                                vc.to_uppercase()
                            };
                            let w = w_vc.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_vc == vc).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.video_codec = vc.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_crf = cfg.video_crf.unwrap_or(26);
                let w_crf = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-crf"),
                    cmp_select_button(
                        "cmp-crf-dd",
                        format!("CRF {cur_crf}"),
                        p,
                        move |mut m, _, _| {
                            for crf in [18u32, 20, 23, 26, 28, 32, 36] {
                                let w = w_crf.clone();
                                m = m.item(
                                    PopupMenuItem::new(format!("CRF {crf}"))
                                        .checked(cur_crf == crf)
                                        .on_click(move |_, _, cx| {
                                            let _ = w.update(cx, |s, cx| {
                                                s.compressor.edit(id, |c| {
                                                    c.video_crf = Some(crf);
                                                    c.video_bitrate = "original".into();
                                                    c.target_size_mb = None;
                                                    c.mode = CompressionMode::Custom;
                                                });
                                                cx.notify();
                                            });
                                        }),
                                );
                            }
                            m
                        },
                    ),
                    None,
                ));

                let cur_vb = cfg.video_bitrate.clone();
                let vb_lbl = if cur_vb == "original" {
                    i18n::t("cmp-auto")
                } else {
                    cur_vb.clone()
                };
                let w_vb = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-video-bitrate"),
                    cmp_select_button("cmp-vb-dd", vb_lbl, p, move |mut m, _, _| {
                        for &br in COMPRESS_VIDEO_BITRATES {
                            let lbl = if br == "original" {
                                i18n::t("cmp-auto")
                            } else {
                                br.into()
                            };
                            let w = w_vb.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_vb == br).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.video_bitrate = br.into();
                                            c.target_size_mb = None;
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_ts = cfg.target_size_mb;
                let ts_lbl = cur_ts
                    .map(|v| format!("{v:.0} MB"))
                    .unwrap_or_else(|| i18n::t("cmp-target-size-none"));
                let w_ts = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-target-size"),
                    cmp_select_button("cmp-ts-dd", ts_lbl, p, move |mut m, _, _| {
                        for opt in [
                            None,
                            Some(5.0f32),
                            Some(10.0),
                            Some(25.0),
                            Some(50.0),
                            Some(100.0),
                        ] {
                            let lbl = opt
                                .map(|v| format!("{v:.0} MB"))
                                .unwrap_or_else(|| i18n::t("cmp-target-size-none"));
                            let w = w_ts.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_ts == opt).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.target_size_mb = opt;
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_res = cfg.resolution.clone();
                let res_lbl = if cur_res == "original" {
                    i18n::t("cmp-original")
                } else {
                    format!("{cur_res}p")
                };
                let w_res = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-resolution"),
                    cmp_select_button("cmp-res-dd", res_lbl, p, move |mut m, _, _| {
                        for &opt in RESOLUTION_OPTIONS {
                            let lbl = if opt == "original" {
                                i18n::t("cmp-original")
                            } else {
                                format!("{opt}p")
                            };
                            let w = w_res.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_res == opt).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.resolution = opt.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_fps = cfg.fps.clone();
                let fps_lbl = if cur_fps == "original" {
                    i18n::t("cmp-original")
                } else {
                    format!("{cur_fps} FPS")
                };
                let w_fps = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-fps"),
                    cmp_select_button("cmp-fps-dd", fps_lbl, p, move |mut m, _, _| {
                        for &opt in VIDEO_FPS_OPTIONS {
                            let lbl = if opt == "original" {
                                i18n::t("cmp-original")
                            } else {
                                format!("{opt} FPS")
                            };
                            let w = w_fps.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_fps == opt).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.fps = opt.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_pr = cfg.encoder_preset.clone();
                let w_pr = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-preset"),
                    cmp_select_button("cmp-preset-dd", cur_pr.clone(), p, move |mut m, _, _| {
                        for &pr in COMPRESS_PRESETS {
                            let w = w_pr.clone();
                            m = m.item(PopupMenuItem::new(pr).checked(cur_pr == pr).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.encoder_preset = pr.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_ac = cfg.audio_codec.clone();
                let ac_lbl = match cur_ac.as_str() {
                    "copy" => i18n::t("cmp-copy"),
                    "auto" => i18n::t("cmp-auto"),
                    other => other.to_uppercase(),
                };
                let w_ac = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-audio-codec"),
                    cmp_select_button("cmp-vac-dd", ac_lbl, p, move |mut m, _, _| {
                        for &ac in COMPRESS_VIDEO_AUDIO_CODECS {
                            let lbl = match ac {
                                "copy" => i18n::t("cmp-copy"),
                                "auto" => i18n::t("cmp-auto"),
                                other => other.to_uppercase(),
                            };
                            let w = w_ac.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_ac == ac).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.audio_codec = ac.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_acc = cfg.accel_mode;
                let w_acc = weak.clone();
                let backends = caps.detected_backends_summary();
                let hw_note = if backends.is_empty() {
                    i18n::t("conv-accel-none")
                } else {
                    i18n::t_args(
                        "conv-accel-detected",
                        &[("backends", backends.join(", ").into())],
                    )
                };
                fields.push(field_cell(
                    i18n::t("cmp-accel-mode"),
                    cmp_select_button(
                        "cmp-acc-dd",
                        cmp_accel_label(cur_acc),
                        p,
                        move |mut m, _, _| {
                            for mode in [AccelMode::Auto, AccelMode::Hardware, AccelMode::Software]
                            {
                                let w = w_acc.clone();
                                m = m.item(
                                    PopupMenuItem::new(cmp_accel_label(mode))
                                        .checked(cur_acc == mode)
                                        .on_click(move |_, _, cx| {
                                            let _ = w.update(cx, |s, cx| {
                                                s.compressor.edit(id, |c| c.accel_mode = mode);
                                                cx.notify();
                                            });
                                        }),
                                );
                            }
                            m
                        },
                    ),
                    Some(hw_note),
                ));

                toggles.push(toggle_cell(
                    "cmp-keep-aspect",
                    i18n::t("cmp-keep-aspect"),
                    cfg.keep_aspect,
                    Box::new(move |s, v, _| s.compressor.edit(id, |c| c.keep_aspect = v)),
                ));
                toggles.push(toggle_cell(
                    "cmp-meta",
                    i18n::t("cmp-preserve-metadata"),
                    cfg.preserve_metadata,
                    Box::new(move |s, v, _| s.compressor.edit(id, |c| c.preserve_metadata = v)),
                ));
            }
            CompressKind::Audio => {
                let cur_ac = cfg.audio_codec.clone();
                let ac_lbl = if cur_ac == "auto" {
                    i18n::t("cmp-auto")
                } else {
                    cur_ac.to_uppercase()
                };
                let w_ac = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-audio-codec"),
                    cmp_select_button("cmp-ac-dd", ac_lbl, p, move |mut m, _, _| {
                        for &ac in COMPRESS_AUDIO_CODECS {
                            let lbl = if ac == "auto" {
                                i18n::t("cmp-auto")
                            } else {
                                ac.to_uppercase()
                            };
                            let w = w_ac.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_ac == ac).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.audio_codec = ac.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_ab = cfg.audio_bitrate.clone();
                let ab_lbl = if cur_ab == "original" {
                    i18n::t("cmp-auto")
                } else {
                    cur_ab.clone()
                };
                let w_ab = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-audio-bitrate"),
                    cmp_select_button("cmp-ab-dd", ab_lbl, p, move |mut m, _, _| {
                        for &br in COMPRESS_AUDIO_BITRATES {
                            let lbl = if br == "original" {
                                i18n::t("cmp-auto")
                            } else {
                                br.into()
                            };
                            let w = w_ab.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_ab == br).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.audio_bitrate = br.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                let cur_sr = cfg.sample_rate;
                let sr_lbl = cur_sr
                    .map(|v| format!("{v} Hz"))
                    .unwrap_or_else(|| i18n::t("cmp-original"));
                let w_sr = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-sample-rate"),
                    cmp_select_button("cmp-sr-dd", sr_lbl, p, move |mut m, _, _| {
                        let w0 = w_sr.clone();
                        m = m.item(
                            PopupMenuItem::new(i18n::t("cmp-original"))
                                .checked(cur_sr.is_none())
                                .on_click(move |_, _, cx| {
                                    let _ = w0.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.sample_rate = None;
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                }),
                        );
                        for &sr in COMPRESS_SAMPLE_RATES {
                            let w = w_sr.clone();
                            m = m.item(
                                PopupMenuItem::new(format!("{sr} Hz"))
                                    .checked(cur_sr == Some(sr))
                                    .on_click(move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.compressor.edit(id, |c| {
                                                c.sample_rate = Some(sr);
                                                c.mode = CompressionMode::Custom;
                                            });
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        m
                    }),
                    None,
                ));

                let cur_ch = cfg.channels;
                let ch_lbl = match cur_ch {
                    Some(1) => i18n::t("cmp-channels-mono"),
                    Some(2) => i18n::t("cmp-channels-stereo"),
                    _ => i18n::t("cmp-original"),
                };
                let w_ch = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-channels"),
                    cmp_select_button("cmp-ch-dd", ch_lbl, p, move |mut m, _, _| {
                        for (val, key) in [
                            (None, "cmp-original"),
                            (Some(1u32), "cmp-channels-mono"),
                            (Some(2u32), "cmp-channels-stereo"),
                        ] {
                            let w = w_ch.clone();
                            m = m.item(
                                PopupMenuItem::new(i18n::t(key))
                                    .checked(cur_ch == val)
                                    .on_click(move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.compressor.edit(id, |c| {
                                                c.channels = val;
                                                c.mode = CompressionMode::Custom;
                                            });
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        m
                    }),
                    None,
                ));

                toggles.push(toggle_cell(
                    "cmp-vbr",
                    i18n::t("cmp-audio-vbr"),
                    cfg.audio_vbr,
                    Box::new(move |s, v, _| {
                        s.compressor.edit(id, |c| {
                            c.audio_vbr = v;
                            c.mode = CompressionMode::Custom;
                        })
                    }),
                ));
                toggles.push(toggle_cell(
                    "cmp-meta-a",
                    i18n::t("cmp-preserve-metadata"),
                    cfg.preserve_metadata,
                    Box::new(move |s, v, _| s.compressor.edit(id, |c| c.preserve_metadata = v)),
                ));
            }
            CompressKind::Image => {
                let cur_fmt = cfg.image_format.clone();
                let fmt_lbl = if cur_fmt == "same" {
                    i18n::t("cmp-image-same")
                } else {
                    cur_fmt.to_uppercase()
                };
                let w_f = weak.clone();
                let alpha_warn =
                    (source.has_alpha && cur_fmt == "jpg").then(|| i18n::t("cmp-alpha-warning"));
                fields.push(field_cell(
                    i18n::t("cmp-image-format"),
                    cmp_select_button("cmp-ifmt-dd", fmt_lbl, p, move |mut m, _, _| {
                        for &f in COMPRESS_IMAGE_FORMATS {
                            let lbl = if f == "same" {
                                i18n::t("cmp-image-same")
                            } else {
                                f.to_uppercase()
                            };
                            let w = w_f.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_fmt == f).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.image_format = f.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    alpha_warn,
                ));

                let cur_q = cfg.image_quality;
                let w_q = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-image-quality"),
                    cmp_select_button("cmp-iq-dd", format!("{cur_q}%"), p, move |mut m, _, _| {
                        for q in [95u32, 90, 85, 78, 70, 60, 50, 40] {
                            let w = w_q.clone();
                            m = m.item(
                                PopupMenuItem::new(format!("{q}%"))
                                    .checked(cur_q == q)
                                    .on_click(move |_, _, cx| {
                                        let _ = w.update(cx, |s, cx| {
                                            s.compressor.edit(id, |c| {
                                                c.image_quality = q;
                                                c.lossless = false;
                                                c.mode = CompressionMode::Custom;
                                            });
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        m
                    }),
                    None,
                ));

                let cur_res = cfg.resolution.clone();
                let res_lbl = if cur_res == "original" {
                    i18n::t("cmp-original")
                } else {
                    format!("Max {cur_res}px")
                };
                let w_r = weak.clone();
                fields.push(field_cell(
                    i18n::t("cmp-resolution"),
                    cmp_select_button("cmp-ires-dd", res_lbl, p, move |mut m, _, _| {
                        for &r in COMPRESS_IMAGE_RESOLUTIONS {
                            let lbl = if r == "original" {
                                i18n::t("cmp-original")
                            } else {
                                format!("Max {r}px")
                            };
                            let w = w_r.clone();
                            m = m.item(PopupMenuItem::new(lbl).checked(cur_res == r).on_click(
                                move |_, _, cx| {
                                    let _ = w.update(cx, |s, cx| {
                                        s.compressor.edit(id, |c| {
                                            c.resolution = r.into();
                                            c.mode = CompressionMode::Custom;
                                        });
                                        cx.notify();
                                    });
                                },
                            ));
                        }
                        m
                    }),
                    None,
                ));

                toggles.push(toggle_cell(
                    "cmp-lossless",
                    i18n::t("cmp-lossless"),
                    cfg.lossless,
                    Box::new(move |s, v, _| {
                        s.compressor.edit(id, |c| {
                            c.lossless = v;
                            c.mode = CompressionMode::Custom;
                        })
                    }),
                ));
                toggles.push(toggle_cell(
                    "cmp-keep-aspect-i",
                    i18n::t("cmp-keep-aspect"),
                    cfg.keep_aspect,
                    Box::new(move |s, v, _| s.compressor.edit(id, |c| c.keep_aspect = v)),
                ));
                if source.has_alpha {
                    toggles.push(toggle_cell(
                        "cmp-alpha",
                        i18n::t("cmp-preserve-transparency"),
                        cfg.preserve_transparency,
                        Box::new(move |s, v, _| {
                            s.compressor.edit(id, |c| c.preserve_transparency = v)
                        }),
                    ));
                }
            }
        }

        let mut field_rows: Vec<AnyElement> = Vec::new();
        if two_cols {
            let mut it = fields.into_iter();
            while let Some(a) = it.next() {
                let mut r = row().w_full().items_start().gap_4().child(a);
                if let Some(b) = it.next() {
                    r = r.child(b);
                } else {
                    r = r.child(div().flex_1().min_w_0());
                }
                field_rows.push(r.into_any_element());
            }
        } else {
            field_rows.extend(fields);
        }

        let mut toggle_rows: Vec<AnyElement> = Vec::new();
        if two_cols {
            let mut it = toggles.into_iter();
            while let Some(a) = it.next() {
                let mut r = row().w_full().items_center().gap_3().child(a);
                if let Some(b) = it.next() {
                    r = r.child(b);
                } else {
                    r = r.child(div().flex_1().min_w_0());
                }
                toggle_rows.push(r.into_any_element());
            }
        } else {
            toggle_rows.extend(toggles);
        }

        let cfg_for_apply = cfg.clone();
        let settings_card = col()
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
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(13.5))
                            .text_color(p.text)
                            .child(i18n::t("cmp-settings-title")),
                    )
                    .child(
                        Button::new("cmp-apply-compat")
                            .outline()
                            .h(px(28.))
                            .px_3()
                            .rounded(px(6.))
                            .label(i18n::t("cmp-apply-compatible"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.compressor
                                    .send(CompressorRequest::ApplyConfigToCompatible(
                                        kind,
                                        Box::new(cfg_for_apply.clone()),
                                    ));
                                cx.notify();
                            })),
                    ),
            )
            .child(col().w_full().gap_3().children(field_rows))
            .when(!toggle_rows.is_empty(), |d| {
                d.child(div().w_full().h(px(1.)).bg(p.line))
                    .child(col().w_full().gap_2().children(toggle_rows))
            })
            .into_any_element();

        // 3. Destination folder card
        let dest_path = if cfg.output_dir.as_os_str().is_empty() {
            clipx_platform::default_compressed_dir()
        } else {
            cfg.output_dir.clone()
        };
        let dest_display = dest_path.display().to_string();
        let dest_open = dest_path.clone();
        let dest_card = col()
            .w_full()
            .flex_shrink_0()
            .p_4()
            .gap_2()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.rail)
            .child(
                caption(i18n::t("cmp-output-folder"), p)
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
                        "tip-cmp-open-dest",
                        i18n::t("cmp-open-folder"),
                        Button::new("cmp-open-dest")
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
                        Button::new("cmp-browse")
                            .outline()
                            .h(px(34.))
                            .px_4()
                            .rounded(px(7.))
                            .bg(p.bg)
                            .text_color(p.text)
                            .label(i18n::t("cmp-browse"))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.pick_compressor_output_dir(id, w, cx)
                            })),
                    ),
            )
            .into_any_element();

        (comparison_card, settings_card, dest_card)
    }

    fn compressor_job_row(
        &self,
        job: &CompressorJob,
        main_w: f32,
        p: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let reduce = self.prefs.reduce;
        let id = job.id;
        let state = job.state;
        let deleted = job.availability == Availability::Deleted;
        let weak = cx.weak_entity();
        let (status_glyph, status_color) = match state {
            CompressorState::Pending => ("clock", p.dim),
            CompressorState::Queued => ("clock", p.accent),
            CompressorState::Compressing => ("loader-circle", p.accent),
            CompressorState::Completed => ("circle-check", p.ok),
            CompressorState::Failed => ("circle-alert", p.bad),
            CompressorState::Cancelled => ("circle-x", p.dim),
        };
        let status_icon: AnyElement = if state == CompressorState::Compressing && !reduce {
            icon(status_glyph)
                .size(px(12.))
                .text_color(status_color)
                .with_animation(
                    ("cmp-spin", id as usize),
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
            ("tool-deleted-thumb", (-id) as usize),
            thumb_path,
            cmp_media_glyph(job.kind),
            deleted,
            slot_style,
            reduce,
            p,
        );

        let mut transfer_parts: Vec<String> = Vec::new();
        let mut status_parts = vec![cmp_state_label(state)];
        if state == CompressorState::Compressing {
            if let Some(ref sp) = job.speed {
                transfer_parts.push(sp.clone());
            }
            if job.elapsed_secs > 0 {
                transfer_parts.push(i18n::t_args(
                    "cmp-elapsed",
                    &[("time", library::time(job.elapsed_secs).into())],
                ));
            }
            if let Some(eta) = job.eta_secs {
                transfer_parts.push(i18n::t_args(
                    "cmp-eta",
                    &[("time", library::time(eta).into())],
                ));
            }
        } else if state == CompressorState::Completed
            && let Some(fb) = job.final_size_bytes
        {
            let (pct, saved) = reduction_stats(job.source.size_bytes, fb);
            if saved >= 0 {
                status_parts.push(format!("{} (-{:.1}%)", library::format_bytes(fb), pct));
            } else {
                status_parts.push(format!("{} (+{:.1}%)", library::format_bytes(fb), -pct));
            }
        }
        if job.fell_back_to_software {
            status_parts.push(i18n::t("cmp-fallback-sw"));
        }

        let out_path = job.output_path.clone();
        let out_folder = out_path
            .as_ref()
            .and_then(|op| op.parent().map(PathBuf::from))
            .unwrap_or_else(|| job.config.output_dir.clone());
        let menu_data = std::rc::Rc::new(CompressorMenuData {
            id,
            state,
            deleted,
            file_name: job.source.file_name.clone(),
            source_path: job.source.path.clone(),
            output_path: out_path.clone(),
            output_dir: out_folder.clone(),
            weak: weak.clone(),
            p,
        });
        let menu_ctx = menu_data.clone();
        let btn_variant = slot_action_variant(p, cx);
        let more_btn = Button::new(("cmp-more-btn", id as usize))
            .custom(btn_variant)
            .size(px(30.))
            .rounded(px(7.))
            .icon(icon("ellipsis").size(px(16.)))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                populate_compressor_menu(menu, &menu_data)
            });

        let mut actions = row().gap(px(4.)).flex_shrink_0().items_center();
        if state == CompressorState::Completed {
            if let Some(path) = out_path {
                actions = actions.child(crate::widgets::with_tooltip(
                    ("tip-cmp-open", id as usize),
                    i18n::t("cmp-open-file"),
                    Button::new(("cmp-open", id as usize))
                        .custom(btn_variant)
                        .size(px(30.))
                        .rounded(px(7.))
                        .icon(icon("play").size(px(15.)))
                        .on_click(move |_, _, _| clipx_platform::play_media(path.clone())),
                ));
            }
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-cmp-dir", id as usize),
                i18n::t("cmp-open-folder"),
                Button::new(("cmp-dir", id as usize))
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon("folder-open").size(px(15.)))
                    .on_click(move |_, _, _| clipx_platform::open(out_folder.clone())),
            ));
        } else if matches!(state, CompressorState::Failed | CompressorState::Cancelled) && !deleted
        {
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-cmp-retry", id as usize),
                i18n::t("cmp-retry"),
                Button::new(("cmp-retry", id as usize))
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon("rotate-cw").size(px(15.)))
                    .on_click(cx.listener(move |s, _, _, _| {
                        s.compressor.send(CompressorRequest::Retry(id));
                    })),
            ));
        } else if state.is_active() {
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-cmp-cancel", id as usize),
                i18n::t("cmp-cancel"),
                Button::new(("cmp-cancel", id as usize))
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon("circle-stop").size(px(15.)))
                    .on_click(cx.listener(move |s, _, _, _| {
                        s.compressor.send(CompressorRequest::Cancel(id));
                    })),
            ));
        } else {
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-cmp-remove", id as usize),
                i18n::t("cmp-remove"),
                Button::new(("cmp-remove", id as usize))
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon("x").size(px(15.)))
                    .on_click(cx.listener(move |s, _, _, _| {
                        s.compressor.send(CompressorRequest::RemoveJob(id));
                    })),
            ));
        }
        actions = actions.child(more_btn);

        let mono = mono_font(cx);
        let pct_text = i18n::fmt_percent(job.progress.clamp(0.0, 1.0) * 100.0);
        let status_block: AnyElement = if state == CompressorState::Compressing {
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
                icon(cmp_media_glyph(job.kind))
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
                        deleted,
                        |d| d.line_through().text_color(p.dim),
                        |d| d.flex_1().text_color(p.text),
                    )
                    .child(job.source.file_name.clone())
                    .into_any_element(),
                deleted.then(|| {
                    library::deleted_badge(("cmp-deleted", id as usize), p).into_any_element()
                }),
            ))
            .child(caption(format_cmp_meta(job), p).truncate())
            .child(status_block)
            .when_some(job.error.clone(), |d, err| {
                d.child(caption(err, p).text_color(p.bad).truncate())
            });

        let selected = self.compressor.selected == Some(id);
        crate::media_slot::media_slot_card(("cmp-job", id as usize), slot_style, selected, p)
            .on_click(cx.listener(move |s, _, _, cx| {
                s.compressor.selected = Some(id);
                cx.notify();
            }))
            .child(thumb)
            .child(crate::media_slot::media_slot_content(
                slot_style,
                info,
                Some(actions.into_any_element()),
            ))
            .context_menu(move |menu, _, _| populate_compressor_menu(menu, &menu_ctx))
            .into_any_element()
    }
}
