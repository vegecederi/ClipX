use super::*;
use crate::tool_layout::{self, ListPanel, ToolPanelState};
use clipx_compressor::{
    COMPRESS_AUDIO_BITRATES, COMPRESS_AUDIO_CODECS, COMPRESS_IMAGE_FORMATS,
    COMPRESS_IMAGE_RESOLUTIONS, COMPRESS_PRESETS, COMPRESS_SAMPLE_RATES,
    COMPRESS_VIDEO_AUDIO_CODECS, COMPRESS_VIDEO_BITRATES, COMPRESS_VIDEO_CODECS, CompressKind,
    CompressionConfig, CompressionMode, CompressorEvent, CompressorJob, CompressorRequest,
    CompressorState, SizeEstimate, estimate_compressed_size, reduction_stats,
};
use clipx_core::AccelMode;
use clipx_media::{FfmpegCapabilities, RESOLUTION_OPTIONS, VIDEO_FPS_OPTIONS};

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
    panel: ToolPanelState,
    /// Last configured file, still drawn while its settings panel slides away.
    shown: std::cell::RefCell<Option<CompressorJob>>,
}

impl CompressorUi {
    pub fn new(tx: async_channel::Sender<CompressorRequest>, prefs: &Settings) -> Self {
        let default_output_dir = if prefs.compressor.output_dir.as_os_str().is_empty() {
            clipx_platform::default_compressed_dir()
        } else {
            prefs.compressor.output_dir.clone()
        };
        Self {
            tx,
            caps: FfmpegCapabilities::default(),
            jobs: Vec::new(),
            selected: None,
            default_output_dir,
            drag_active: false,
            progress_visible: false,
            progress_fading: false,
            was_compressing: false,
            progress_timer: None,
            panel: ToolPanelState::default(),
            shown: Default::default(),
        }
    }

    pub fn send(&self, req: CompressorRequest) {
        let _ = self.tx.try_send(req);
    }

    /// Clears the selection, returning whether there was one.
    pub(crate) fn deselect(&mut self) -> bool {
        self.selected.take().is_some()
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
    if !deleted {
        let (weak, path) = (data.weak.clone(), data.source_path.clone());
        m = m.item(
            PopupMenuItem::element(move |_, _| library::menu_row(i18n::t("ctx-trim-media"), "", p))
                .icon(icon("scissors").small().text_color(p.dim))
                .accessibility_label(i18n::t("ctx-trim-media"))
                .on_click(move |_, w, cx| {
                    let _ = weak.update(cx, |s, cx| s.open_in_trimmer(path.clone(), w, cx));
                }),
        );
    }

    if state == CompressorState::Completed {
        if let Some(op) = data.output_path.clone() {
            let w_open = data.weak.clone();
            m = m.item(
                PopupMenuItem::element(move |_, _| {
                    library::menu_row(i18n::t("cmp-open-file"), "", p)
                })
                .icon(icon("play").small())
                .accessibility_label(i18n::t("cmp-open-file"))
                .on_click(move |_, w, cx| {
                    let p = op.clone();
                    let _ = w_open.update(cx, |s, cx| {
                        s.launch_media_with_spinner(("cmp", id), p, w, cx);
                    });
                }),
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
        let (accepted, rejected) =
            clipx_media::partition_media_inputs(paths.into_iter().filter(|p| p.is_file()));
        if let Some(msg) = clipx_media::media_input_rejection_notice(&rejected) {
            self.show_notice(msg, w, cx);
        }
        let mut to_add = Vec::new();
        let mut existing_id = None;
        for path in accepted {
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
            if !self.prefs.compressor.enabled {
                self.prefs.compressor.enabled = true;
                self.save(cx);
            }
            self.page(Page::Compressor, w, cx);
        }
        cx.notify();
    }

    pub(crate) fn pick_compressor_files(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::prompt_for_media_files_native(
            w,
            true,
            Some(i18n::t("cmp-file-picker-title").into()),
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
        let narrow = tool_layout::is_narrow(main_w);
        let list_w = if narrow || cmp.selected.is_none() {
            main_w
        } else {
            main_w - tool_layout::panel_width()
        };

        let visible_jobs: Vec<&CompressorJob> = cmp.jobs.iter().collect();
        let selected = visible_jobs
            .iter()
            .copied()
            .find(|j| Some(j.id) == cmp.selected);
        let total = cmp.jobs.len();
        let active = cmp.active_count();
        let in_state = |state| cmp.jobs.iter().filter(|j| j.state == state).count();
        let completed = in_state(CompressorState::Completed);
        let clearable = completed + in_state(CompressorState::Cancelled) > 0;
        let startable = |j: &CompressorJob| {
            j.availability == Availability::Available
                && matches!(
                    j.state,
                    CompressorState::Pending | CompressorState::Failed | CompressorState::Cancelled
                )
        };

        let clear_completed = clearable.then(|| {
            Button::new("cmp-clear")
                .ghost()
                .h(rem_px(30.))
                .px_3()
                .rounded_full()
                .icon(icon("eraser").size(px(13.)))
                .label(i18n::t("cmp-clear-completed"))
                .on_click(cx.listener(|s, _, _, _| {
                    s.compressor.send(CompressorRequest::ClearCompleted);
                }))
                .into_any_element()
        });
        let list = tool_layout::list_panel(
            ListPanel {
                id: "cmp-list",
                title: i18n::t("cmp-queue-title"),
                total,
                rows: visible_jobs
                    .iter()
                    .map(|job| self.compressor_job_row(job, list_w, p, cx))
                    .collect(),
                clear_completed,
                drop_icon: "minimize-2",
                drop_title: i18n::t("cmp-drop-title"),
                drop_desc: i18n::t("cmp-drop-desc"),
                drag_active: |s| &mut s.compressor.drag_active,
                pick_files: Screen::pick_compressor_files,
                add_files: Screen::add_files_to_compressor,
            },
            cmp.drag_active,
            p,
            cx,
        );

        if let Some(job) = selected {
            *cmp.shown.borrow_mut() = Some(job.clone());
        }
        let settings = cmp.shown.borrow().as_ref().map(|job| {
            let (sections, destination) = self.compressor_settings(job, p, cx);
            tool_layout::settings_panel(
                narrow,
                &cmp.panel,
                |s| &mut s.compressor.panel,
                sections,
                destination,
                p,
                cx,
            )
        });
        let panel = tool_layout::reveal(
            "cmp-panel-reveal",
            narrow,
            cmp.panel.collapsed,
            selected.is_some(),
            self.prefs.reduce,
            settings,
        );

        let footer = (total > 0).then(|| {
            let mut actions = Vec::new();
            if active > 0 {
                actions.push(
                    Button::new("cmp-cancel-all")
                        .ghost()
                        .h(rem_px(34.))
                        .px_4()
                        .rounded_full()
                        .icon(icon("circle-stop").size(px(14.)))
                        .label(i18n::t("cmp-cancel-all"))
                        .on_click(cx.listener(|s, _, _, _| {
                            s.compressor.send(CompressorRequest::CancelAll);
                        }))
                        .into_any_element(),
                );
            }
            actions.push(
                Button::new("cmp-start-selected")
                    .outline()
                    .h(rem_px(34.))
                    .px_4()
                    .rounded_full()
                    .disabled(
                        !caps.available
                            || !selected.is_some_and(|j| {
                                !j.state.is_active() && j.availability == Availability::Available
                            }),
                    )
                    .label(i18n::t("cmp-compress-selected"))
                    .on_click(cx.listener(|s, _, _, _| {
                        if let Some(id) = s.compressor.selected {
                            s.compressor.start_one(id);
                        }
                    }))
                    .into_any_element(),
            );
            actions.push(
                Button::new("cmp-start-all")
                    .primary()
                    .h(rem_px(34.))
                    .px_4()
                    .rounded_full()
                    .disabled(!caps.available || !cmp.jobs.iter().any(startable))
                    .icon(icon("minimize-2").size(px(14.)))
                    .label(i18n::t("cmp-compress-all"))
                    .on_click(cx.listener(|s, _, _, _| {
                        s.compressor.send(CompressorRequest::StartAll);
                    }))
                    .into_any_element(),
            );
            tool_layout::action_bar(
                total,
                active,
                completed,
                in_state(CompressorState::Failed),
                None,
                actions,
                p,
            )
        });

        tool_layout::tool_page(
            narrow,
            (!caps.available).then(|| i18n::t("cmp-ffmpeg-unavailable")),
            list,
            Some(panel),
            footer,
            p,
        )
    }

    fn compressor_settings(
        &self,
        job: &CompressorJob,
        p: Palette,
        cx: &Context<Self>,
    ) -> (Vec<AnyElement>, AnyElement) {
        let id = job.id;
        let kind = job.kind;
        let cfg = &job.config;
        let source = &job.source;
        let caps = &self.compressor.caps;
        let weak = cx.weak_entity();
        let locked = job.state.is_active();

        // Size estimate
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

        let mut estimate_rows = vec![
            tool_layout::info_row(
                i18n::t("cmp-original-size"),
                library::format_bytes(orig_bytes),
                p.text,
            ),
            tool_layout::info_row(i18n::t("cmp-estimated-size"), est_size_str, p.text),
            tool_layout::info_row(i18n::t("cmp-estimated-reduction"), est_red_str, p.dim),
        ];
        if job.final_size_bytes.is_some() {
            estimate_rows.push(tool_layout::info_row(
                i18n::t("cmp-final-size"),
                final_size_str,
                actual_color,
            ));
            estimate_rows.push(tool_layout::info_row(
                i18n::t("cmp-actual-reduction"),
                actual_red_str,
                actual_color,
            ));
        }

        // 2. Settings card
        let field_cell = |label: String, control: AnyElement, note: Option<String>| {
            tool_layout::setting_row(label, control, note, p)
        };

        let mut compression: Vec<AnyElement> = Vec::new();
        let mut video: Vec<AnyElement> = Vec::new();
        let mut audio: Vec<AnyElement> = Vec::new();
        let mut image: Vec<AnyElement> = Vec::new();
        let mut advanced: Vec<AnyElement> = Vec::new();
        {
            let w_m = weak.clone();
            let cur_mode = cfg.mode;
            let src_clone = source.clone();
            let dd = tool_layout::select(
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
            compression.push(field_cell(i18n::t("cmp-mode"), dd, None));
        }

        type ToggleFn = Box<dyn Fn(&mut Screen, bool, &mut Context<Screen>)>;
        let toggle = |tid: &'static str, label: String, checked: bool, on_change: ToggleFn| {
            let control = gpui_component::switch::Switch::new(tid)
                .checked(checked)
                .disabled(locked)
                .color(p.accent)
                .on_change(cx.listener(move |s, v: &bool, _, cx| {
                    on_change(s, *v, cx);
                    cx.notify();
                }))
                .into_any_element();
            tool_layout::setting_row(label, control, None, p)
        };

        match kind {
            CompressKind::Video => {
                let w_vc = weak.clone();
                let cur_vc = cfg.video_codec.clone();
                let vc_lbl = if cur_vc == "auto" {
                    i18n::t("cmp-auto")
                } else {
                    cur_vc.to_uppercase()
                };
                advanced.push(field_cell(
                    i18n::t("cmp-video-codec"),
                    tool_layout::select("cmp-vc-dd", vc_lbl, p, move |mut m, _, _| {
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
                compression.push(field_cell(
                    i18n::t("cmp-crf"),
                    tool_layout::select(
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
                advanced.push(field_cell(
                    i18n::t("cmp-video-bitrate"),
                    tool_layout::select("cmp-vb-dd", vb_lbl, p, move |mut m, _, _| {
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
                compression.push(field_cell(
                    i18n::t("cmp-target-size"),
                    tool_layout::select("cmp-ts-dd", ts_lbl, p, move |mut m, _, _| {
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
                video.push(field_cell(
                    i18n::t("cmp-resolution"),
                    tool_layout::select("cmp-res-dd", res_lbl, p, move |mut m, _, _| {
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
                video.push(field_cell(
                    i18n::t("cmp-fps"),
                    tool_layout::select("cmp-fps-dd", fps_lbl, p, move |mut m, _, _| {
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
                advanced.push(field_cell(
                    i18n::t("cmp-preset"),
                    tool_layout::select("cmp-preset-dd", cur_pr.clone(), p, move |mut m, _, _| {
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
                audio.push(field_cell(
                    i18n::t("cmp-audio-codec"),
                    tool_layout::select("cmp-vac-dd", ac_lbl, p, move |mut m, _, _| {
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
                advanced.push(field_cell(
                    i18n::t("cmp-accel-mode"),
                    tool_layout::select(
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

                advanced.push(toggle(
                    "cmp-keep-aspect",
                    i18n::t("cmp-keep-aspect"),
                    cfg.keep_aspect,
                    Box::new(move |s, v, _| s.compressor.edit(id, |c| c.keep_aspect = v)),
                ));
                advanced.push(toggle(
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
                audio.push(field_cell(
                    i18n::t("cmp-audio-codec"),
                    tool_layout::select("cmp-ac-dd", ac_lbl, p, move |mut m, _, _| {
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
                compression.push(field_cell(
                    i18n::t("cmp-audio-bitrate"),
                    tool_layout::select("cmp-ab-dd", ab_lbl, p, move |mut m, _, _| {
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
                audio.push(field_cell(
                    i18n::t("cmp-sample-rate"),
                    tool_layout::select("cmp-sr-dd", sr_lbl, p, move |mut m, _, _| {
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
                audio.push(field_cell(
                    i18n::t("cmp-channels"),
                    tool_layout::select("cmp-ch-dd", ch_lbl, p, move |mut m, _, _| {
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

                audio.push(toggle(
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
                advanced.push(toggle(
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
                image.push(field_cell(
                    i18n::t("cmp-image-format"),
                    tool_layout::select("cmp-ifmt-dd", fmt_lbl, p, move |mut m, _, _| {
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
                compression.push(field_cell(
                    i18n::t("cmp-image-quality"),
                    tool_layout::select("cmp-iq-dd", format!("{cur_q}%"), p, move |mut m, _, _| {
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
                image.push(field_cell(
                    i18n::t("cmp-resolution"),
                    tool_layout::select("cmp-ires-dd", res_lbl, p, move |mut m, _, _| {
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

                compression.push(toggle(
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
                advanced.push(toggle(
                    "cmp-keep-aspect-i",
                    i18n::t("cmp-keep-aspect"),
                    cfg.keep_aspect,
                    Box::new(move |s, v, _| s.compressor.edit(id, |c| c.keep_aspect = v)),
                ));
                if source.has_alpha {
                    image.push(toggle(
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

        let cfg_for_apply = cfg.clone();
        let apply_compatible = div()
            .w_full()
            .flex_shrink_0()
            .pt_2()
            .child(
                Button::new("cmp-apply-compat")
                    .outline()
                    .w_full()
                    .h(rem_px(30.))
                    .rounded_full()
                    .label(i18n::t("cmp-apply-compatible"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.compressor
                            .send(CompressorRequest::ApplyConfigToCompatible(
                                kind,
                                Box::new(cfg_for_apply.clone()),
                            ));
                        cx.notify();
                    })),
            )
            .into_any_element();

        let sections = [
            tool_layout::section("tool-section-compression", compression, p),
            tool_layout::section("tool-section-estimate", estimate_rows, p),
            tool_layout::section("tool-section-video", video, p),
            tool_layout::section("tool-section-audio", audio, p),
            tool_layout::section("tool-section-image", image, p),
            tool_layout::advanced_section(
                self.compressor.panel.advanced_open,
                |s| &mut s.compressor.panel,
                advanced,
                p,
                cx,
            ),
            Some(apply_compatible),
        ]
        .into_iter()
        .flatten()
        .collect();

        let destination = tool_layout::destination(
            "cmp-dest",
            i18n::t("cmp-output-folder"),
            i18n::t("cmp-open-folder"),
            if cfg.output_dir.as_os_str().is_empty() {
                clipx_platform::default_compressed_dir()
            } else {
                cfg.output_dir.clone()
            },
            move |s, w, cx| s.pick_compressor_output_dir(id, w, cx),
            p,
            cx,
        );

        (sections, destination)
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
        let status_icon: AnyElement = if state == CompressorState::Compressing {
            crate::motion::spinner(
                icon(status_glyph).size(px(12.)).text_color(status_color),
                Duration::from_millis(1000),
            )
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
            .icon_box(30., 16.)
            .custom(btn_variant)
            .rounded(px(7.))
            .icon(icon("ellipsis").size(px(16.)))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                populate_compressor_menu(menu, &menu_data)
            });

        let mut actions = row().gap(px(4.)).flex_shrink_0().items_center();
        if state == CompressorState::Completed {
            actions = actions.child(crate::widgets::with_tooltip(
                ("tip-cmp-dir", id as usize),
                i18n::t("cmp-open-folder"),
                Button::new(("cmp-dir", id as usize))
                    .icon_box(30., 15.)
                    .custom(btn_variant)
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
                    .icon_box(30., 15.)
                    .custom(btn_variant)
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
                    .icon_box(30., 15.)
                    .custom(btn_variant)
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
                    .icon_box(30., 15.)
                    .custom(btn_variant)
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
                                .text_size(rem_px(11.))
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
                                        .text_size(rem_px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_secondary)
                                        .child(pct_text),
                                )
                                .child(div().text_size(rem_px(11.)).text_color(p.dim).child("·"))
                                .child(status_icon)
                                .child(
                                    div()
                                        .text_size(rem_px(11.5))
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
                    .text_size(rem_px(13.5))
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
        let overlay_path = out_path.filter(|_| state == CompressorState::Completed && !deleted);
        let overlay_loading = self.opening_media_slots.contains(&("cmp", id));
        let overlay_visible =
            overlay_loading || selected || self.hovered_media_slot == Some(("cmp", id));
        let play_glyph = if job.kind == CompressKind::Image {
            "external-link"
        } else {
            "play-filled"
        };
        let weak_cmp_open = weak.clone();
        let thumb_el = crate::media_slot::thumbnail_with_overlay(
            thumb,
            slot_style,
            overlay_path.map(|path| {
                crate::media_slot::thumbnail_play_overlay(
                    ("cmp-play-overlay", id as usize),
                    ("cmp-play-ov", id as usize),
                    play_glyph,
                    i18n::t("cmp-open-file"),
                    slot_style,
                    overlay_visible,
                    overlay_loading,
                    reduce,
                    move |_, w, cx| {
                        let p = path.clone();
                        let _ = weak_cmp_open.update(cx, |s, cx| {
                            s.launch_media_with_spinner(("cmp", id), p, w, cx);
                        });
                    },
                )
            }),
        );
        crate::media_slot::media_slot_list_row(("cmp-job", id as usize), slot_style, selected, p)
            .on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                if *hovered {
                    s.hovered_media_slot = Some(("cmp", id));
                    cx.notify();
                } else if s.hovered_media_slot == Some(("cmp", id)) {
                    s.hovered_media_slot = None;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.compressor.selected = (s.compressor.selected != Some(id)).then_some(id);
                cx.notify();
            }))
            .child(thumb_el)
            .child(crate::media_slot::media_slot_content(
                slot_style,
                info,
                // Row actions must not also toggle the row's selection.
                Some(
                    div()
                        .id(("cmp-row-actions", id as usize))
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(actions)
                        .into_any_element(),
                ),
            ))
            .context_menu(move |menu, _, _| populate_compressor_menu(menu, &menu_ctx))
            .into_any_element()
    }
}
