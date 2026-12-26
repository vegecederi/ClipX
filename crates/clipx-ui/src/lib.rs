mod batch_window;
mod clipboard;
mod compressor;
mod converter;
mod design;
mod download_window;
mod library;
mod media_slot;
mod panel;
mod profiles_window;
mod settings;
mod settings_window;
mod storage_settings;
mod terminal;
mod theme_reveal;
mod updater_ui;
mod widgets;
use clipx_compressor::{CompressorClient, CompressorRequest};
use clipx_converter::{ConverterClient, ConverterRequest};
use clipx_core::*;
use clipx_downloader::{Client, Event, Request, ToolDiagnostics, media::SmartPlan};
use clipx_platform::TrayEvent;
use clipx_updater::{ReleaseMetadata, UpdateState, UpdaterClient};
use design::*;
use gpui::{prelude::*, *};
use gpui_component::{
    Disableable, Icon, Root, Sizable, Theme, ThemeMode, TitleBar, WindowExt,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt, DropdownMenu, PopupMenuItem},
    scroll::ScrollableElement,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::Duration,
};
use terminal::{TerminalBuffer, TerminalSourceFilter};

const SIDEBAR_AUTO_COLLAPSE_PX: f32 = 820.;

actions!(
    clipx,
    [
        NewDownload,
        ToggleSidebar,
        Find,
        Preferences,
        Dismiss,
        Rename,
        Remove,
        CopyUrl,
        SelectAllJobs,
        NextPage,
        PreviousPage,
        NextJob,
        PreviousJob,
        OpenSelected,
        ShowProperties,
        ShowWindowMenu
    ]
);
struct AppController {
    tx: async_channel::Sender<Request>,
    converter_tx: async_channel::Sender<ConverterRequest>,
    compressor_tx: async_channel::Sender<CompressorRequest>,
    updater: UpdaterClient,
    update_state: UpdateState,
    last_update_meta: Option<ReleaseMetadata>,
    update_dialog_open: bool,
    tool_watch_tx: clipx_downloader::monitor::WatchSender<Vec<clipx_downloader::monitor::Target>>,
    prefs: Settings,
    jobs: Vec<Job>,
    versions: String,
    tools: ToolDiagnostics,
    seen_history: HashSet<i64>,
    window: Option<WindowHandle<Root>>,
    settings_window: Option<WindowHandle<Root>>,
    settings_ui: settings_window::SettingsUiState,
    profiles_window: Option<WindowHandle<Root>>,
    download_window: Option<WindowHandle<Root>>,
    download_view: Option<WeakEntity<download_window::NewDownloadView>>,
    notified_batches: HashSet<String>,
    #[cfg(debug_assertions)]
    update_preview_open: bool,
    screen: Option<WeakEntity<Screen>>,
    opening: bool,
    pending_quit_confirm: bool,
    pending_tray_download: Option<InspectMode>,
    pending_url_download: Option<(InspectMode, String)>,
    dest_status_cache: HashMap<PathBuf, clipx_platform::storage::DestinationPathStatus>,
    dest_status_pending: HashSet<PathBuf>,
}
impl Global for AppController {}

pub(crate) fn job_meta_from_media(m: &Media, f: &Format) -> JobMeta {
    JobMeta {
        video_codec: if f.audio {
            String::new()
        } else {
            f.vcodec.clone()
        },
        audio_codec: f.acodec.clone(),
        height: if f.audio || f.height == 0 {
            None
        } else {
            Some(f.height)
        },
        fps: if f.audio { None } else { f.fps },
        bitrate_kbps: f.bitrate_kbps,
        size_bytes: f.bytes,
        duration: (m.duration > 0).then_some(m.duration),
        author: m.author.clone(),
        platform: m.site.clone(),
        created_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs() as i64),
        completed_at: None,
    }
}

fn open_quit_dialog(handle: WindowHandle<Root>, cx: &mut App) {
    let active_count = cx
        .global::<AppController>()
        .jobs
        .iter()
        .filter(|j| j.state.running())
        .count()
        .max(1);
    let _ = handle.update(cx, |_, w, cx| {
        if w.has_active_dialog(cx) {
            return;
        }
        w.open_dialog(cx, move |dialog, _, _| {
            dialog
                .centered()
                .w(px(420.))
                .title(i18n::t("dialog-quit-title"))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .whitespace_normal()
                        .child(i18n::t_args(
                            "dialog-quit-desc",
                            &[("count", active_count.into())],
                        )),
                )
                .on_ok(|_, _, cx| {
                    cx.quit();
                    true
                })
                .footer(
                    row()
                        .justify_end()
                        .child(
                            Button::new("cancel-quit")
                                .ghost()
                                .label(i18n::t("action-cancel"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-quit")
                                .danger()
                                .label(i18n::t("dialog-quit-confirm"))
                                .on_click(|_, w, cx| {
                                    w.close_dialog(cx);
                                    cx.quit();
                                }),
                        ),
                )
        });
    });
}

fn close(w: &mut Window, cx: &mut App) {
    let minimize = cx.global::<AppController>().prefs.minimize;
    if minimize {
        let controller = cx.global_mut::<AppController>();
        controller.window = None;
        controller.screen = None;
        controller.opening = false;
        w.remove_window();
    } else {
        request_quit(cx);
    }
}

pub(crate) fn request_quit(cx: &mut App) {
    let active = cx
        .global::<AppController>()
        .jobs
        .iter()
        .any(|j| j.state.running());
    if !active {
        cx.quit();
        return;
    }
    if let Some(handle) = cx.global::<AppController>().window
        && handle
            .update(cx, |_, w, _cx| {
                #[cfg(not(target_os = "linux"))]
                _cx.activate(true);
                w.activate_window();
            })
            .is_ok()
    {
        open_quit_dialog(handle, cx);
        return;
    }
    cx.global_mut::<AppController>().pending_quit_confirm = true;
    show_or_open_window(cx);
}

fn show_or_open_window(cx: &mut App) {
    if let Some(handle) = cx.global::<AppController>().window {
        if handle
            .update(cx, |_, w, _cx| {
                #[cfg(not(target_os = "linux"))]
                _cx.activate(true);
                w.activate_window();
            })
            .is_ok()
        {
            return;
        }
        let controller = cx.global_mut::<AppController>();
        controller.window = None;
        controller.screen = None;
    }
    if cx.global::<AppController>().opening {
        return;
    }
    cx.global_mut::<AppController>().opening = true;

    let bounds = Bounds::centered(None, size(px(1080.), px(690.)), cx);
    let options = WindowOptions {
        app_id: Some("clipx".into()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(720.), px(470.))),
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    };
    let task = cx.open_window(options, |w, cx| {
        w.set_window_title("ClipX");
        let prefs = cx.global::<AppController>().prefs.clone();
        theme(&prefs, w, cx);
        w.on_window_should_close(cx, |w, cx| {
            close(w, cx);
            false
        });
        let view = cx.new(|cx| Screen::new(w, cx));
        cx.global_mut::<AppController>().screen = Some(view.downgrade());
        cx.new(|cx| Root::new(view, w, cx))
    });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            let controller = cx.global_mut::<AppController>();
            controller.opening = false;
            match result {
                Ok(handle) => {
                    controller.window = Some(handle);
                    let confirm_quit = std::mem::take(&mut controller.pending_quit_confirm);
                    let pending_dl = controller.pending_tray_download.take();
                    let pending_url = controller.pending_url_download.take();
                    let screen_weak = controller.screen.clone();
                    #[cfg(not(target_os = "linux"))]
                    cx.activate(true);
                    if confirm_quit {
                        open_quit_dialog(handle, cx);
                    } else if let (Some((mode, url)), Some(screen)) =
                        (pending_url, screen_weak.clone())
                    {
                        let _ = handle.update(cx, |_, w, cx| {
                            let _ = screen.update(cx, |s, cx| {
                                s.page(Page::Downloads, w, cx);
                                s.start_inspect_url(url, mode, w, cx);
                            });
                        });
                    } else if let (Some(mode), Some(screen)) = (pending_dl, screen_weak) {
                        let _ = handle.update(cx, |_, w, cx| {
                            let _ = screen.update(cx, |s, cx| {
                                s.launch_from_clipboard(mode, w, cx);
                            });
                        });
                    }
                }
                Err(e) => {
                    controller.screen = None;
                    controller.pending_quit_confirm = false;
                    controller.pending_tray_download = None;
                    controller.pending_url_download = None;
                    eprintln!("Could not open ClipX window: {e:#}");
                }
            }
        });
    })
    .detach();
}

fn sync_gpui_theme_colors(p: Palette, active: bool, cx: &mut App) {
    let primary = primary_font(cx);
    let mono = mono_font(cx);
    let ft = FloatingTokens::from_palette(p);
    Theme::update(cx, |t| {
        t.font_family = primary;
        t.mono_font_family = mono;
        t.font_size = px(BODY);
        t.mono_font_size = px(SECONDARY);
        t.motion.duration_fast = Duration::from_millis(120);
        t.motion.duration_normal = Duration::from_millis(160);
        t.motion.duration_slow = Duration::from_millis(240);
        t.radius = ft.popup_radius;
        t.shadow = true;
        t.window_radius = px(9.);
        t.window_border = window_frame_border_color(active, p);

        // Core surfaces & typography
        t.background = p.bg;
        t.foreground = p.text;
        t.popover = ft.popup_bg;
        t.popover_foreground = p.text;
        t.muted = ft.kbd_bg;
        t.muted_foreground = p.dim;
        t.overlay = p.scrim;
        t.title_bar = p.rail;
        t.title_bar_border = p.line;
        t.status_bar = p.rail;
        t.status_bar_border = p.line;
        t.sidebar = p.rail;
        t.sidebar_foreground = p.text;
        t.sidebar_border = p.line;
        t.sidebar_primary = p.accent;
        t.sidebar_primary_foreground = p.ink;
        t.sidebar_accent = ft.item_hover_bg;
        t.sidebar_accent_foreground = p.text;

        // Borders, inputs & scrollbars
        t.border = ft.popup_border;
        t.input = p.line;
        t.caret = p.accent;
        t.selection = ft.item_selected_bg;
        t.scrollbar = p.scrollbar_track;
        t.scrollbar_thumb = p.scrollbar_thumb;
        t.scrollbar_thumb_hover = p.scrollbar_thumb_hover;

        // Primary, secondary & interactive states
        t.primary = p.accent;
        t.primary_hover = p.accent_hover;
        t.primary_active = p.accent_pressed;
        t.primary_foreground = p.ink;
        t.accent = ft.item_hover_bg;
        t.accent_foreground = p.text;
        t.secondary = p.rail;
        t.secondary_foreground = p.text;
        t.secondary_hover = ft.item_hover_bg;
        t.secondary_active = ft.item_pressed_bg;
        t.button_foreground = p.text;
        t.button_hover = ft.item_hover_bg;
        t.button_active = ft.item_pressed_bg;
        t.button_primary = p.accent;
        t.button_primary_hover = p.accent_hover;
        t.button_primary_active = p.accent_pressed;
        t.button_primary_foreground = p.ink;
        t.button_secondary = p.rail;
        t.button_secondary_hover = p.hover;
        t.button_secondary_active = p.selected;
        t.button_secondary_foreground = p.text;
        t.switch = p.line;
        t.switch_thumb = p.elevated;
        t.colors.list = p.bg;
        t.list_even = p.bg;
        t.list_head = p.rail;
        t.list_hover = p.hover;
        t.list_active = p.selected;
        t.list_active_border = p.line_active;
        t.list_highlight_foreground = p.accent;

        // Semantic feedback colors
        t.danger = p.bad;
        t.danger_hover = p.bad.opacity(0.88);
        t.danger_active = p.bad.opacity(0.76);
        t.danger_foreground = p.on_danger;
        t.warning = p.warn;
        t.warning_hover = p.warn.opacity(0.88);
        t.warning_active = p.warn.opacity(0.76);
        t.warning_foreground = p.ink;
        t.success = p.ok;
        t.success_hover = p.ok.opacity(0.88);
        t.success_active = p.ok.opacity(0.76);
        t.success_foreground = p.ink;
        t.info = p.info;
        t.info_hover = p.info.opacity(0.88);
        t.info_active = p.info.opacity(0.76);
        t.info_foreground = p.ink;

        // Sync gpui-component ThemeTokens explicitly for components reading tokens directly.
        t.tokens.background = p.bg.into();
        t.tokens.foreground = p.text.into();
        t.tokens.popover = p.popover_bg.into();
        t.tokens.popover_foreground = p.text.into();
        t.tokens.border = p.line.into();
        t.tokens.input = p.line.into();
        t.tokens.muted = p.badge_bg.into();
        t.tokens.muted_foreground = p.dim.into();
        t.tokens.accent = p.hover.into();
        t.tokens.accent_foreground = p.text.into();
        t.tokens.button_hover = p.hover.into();
        t.tokens.button_active = p.selected.into();
        t.tokens.button_primary = p.accent.into();
        t.tokens.button_primary_hover = p.accent_hover.into();
        t.tokens.button_primary_active = p.accent_pressed.into();
        t.tokens.button_primary_foreground = p.ink.into();
        t.tokens.button_secondary = p.rail.into();
        t.tokens.button_secondary_hover = p.hover.into();
        t.tokens.button_secondary_active = p.selected.into();
        t.tokens.button_secondary_foreground = p.text.into();
        t.tokens.secondary = p.rail.into();
        t.tokens.secondary_foreground = p.text.into();
        t.tokens.secondary_hover = p.hover.into();
        t.tokens.secondary_active = p.selected.into();
        t.tokens.scrollbar = p.scrollbar_track.into();
        t.tokens.scrollbar_thumb = p.scrollbar_thumb.into();
        t.tokens.scrollbar_thumb_hover = p.scrollbar_thumb_hover.into();
        t.tokens.selection = p.selected.into();
        t.tokens.caret = p.accent.into();
        t.tokens.danger = p.bad.into();
        t.tokens.warning = p.warn.into();
        t.tokens.success = p.ok.into();
        t.tokens.info = p.info.into();
        t.ring = p.accent;
        t.link = p.accent;
        t.link_hover = p.accent_hover;
        t.link_active = p.accent_pressed;
        t.slider_bar = p.accent;
        t.progress_bar = p.accent;
    });
}

#[allow(clippy::too_many_arguments)]
fn dispatch_native_notification(
    prefs: &Settings,
    main_focused: bool,
    is_error: bool,
    category: &str,
    title: String,
    body: String,
    open_path: Option<PathBuf>,
    open_folder: Option<PathBuf>,
) {
    let np = &prefs.notification_prefs;
    if !prefs.notifications || !np.enabled {
        tracing::debug!(%category, %title, "Native notification suppressed: notifications disabled");
        return;
    }
    if main_focused && !np.when_focused {
        tracing::debug!(
            %category,
            %title,
            "Native notification suppressed: window is focused and when_focused is disabled"
        );
        return;
    }
    let allowed = if is_error {
        np.errors
    } else {
        match category {
            "download" => np.downloads,
            "conversion" => np.conversions,
            "compression" => np.compressions,
            _ => true,
        }
    };
    if !allowed {
        tracing::debug!(%category, %title, is_error, "Native notification suppressed: category disabled");
        return;
    }
    clipx_platform::notify_rich(clipx_platform::NativeNotification {
        title,
        body,
        open_file_label: open_path.as_ref().map(|_| i18n::t("ctx-open-file")),
        open_folder_label: open_folder.as_ref().map(|_| i18n::t("ctx-open-folder")),
        open_path,
        open_folder,
    });
}

fn dispatch_native_for_job(j: &Job, prefs: &Settings, main_focused: bool) {
    let (is_error, title_key) = match j.state {
        State::Completed if j.playlist => (false, "notif-playlist-completed"),
        State::Completed => (false, "notif-event-completed"),
        State::Failed => (true, "notif-event-failed"),
        _ => return,
    };
    let open_path = (!is_error && !j.playlist && !j.file.as_os_str().is_empty() && j.file.exists())
        .then(|| j.file.clone());
    let open_folder = (!is_error && !j.folder.as_os_str().is_empty() && j.folder.exists())
        .then(|| j.folder.clone());
    dispatch_native_notification(
        prefs,
        main_focused,
        is_error,
        "download",
        i18n::t(title_key),
        j.name.clone(),
        open_path,
        open_folder,
    );
}

fn apply_theme_to_app(
    theme_id: ThemeId,
    custom_rgb: Option<u32>,
    active: bool,
    reduce: bool,
    cx: &mut App,
) {
    let prev_theme = cx.try_global::<ActiveTheme>().map(|t| t.0);
    let prev_accent = cx.try_global::<AccentOverride>().and_then(|a| a.0);
    let changed = prev_theme != Some(theme_id) || prev_accent != custom_rgb;
    let prev_palette = prev_theme.map(|id| Palette::for_theme(id, prev_accent));
    let target_p = Palette::for_theme(theme_id, custom_rgb);
    if changed
        && let Some(prev_p) = prev_palette
        && prev_p.id != target_p.id
    {
        theme_reveal::begin_theme_reveal(prev_p, target_p, reduce, cx);
    } else if reduce && cx.try_global::<theme_reveal::ActiveThemeReveal>().is_some() {
        cx.set_global(theme_reveal::ActiveThemeReveal(None));
    }
    cx.set_global(ActiveTheme(theme_id));
    cx.set_global(AccentOverride(custom_rgb));
    clipx_platform::set_live_theme_snapshot(clipx_core::native_ipc::ThemeSnapshot::from_theme_id(
        theme_id, custom_rgb, reduce,
    ));
    // Start at the interpolated palette when animating so frame 0 preserves the previous theme.
    let initial_p = theme_reveal::current_interpolated_palette(cx).unwrap_or(target_p);
    sync_gpui_theme_colors(initial_p, active, cx);
    if changed {
        cx.refresh_windows();
    }
}

fn theme(s: &Settings, w: &mut Window, cx: &mut App) {
    let locale = i18n::set_language_pref(&s.language);
    gpui_component::set_locale(locale.code());
    let pref = ThemePreference::parse(&s.theme);
    let system_dark = ThemeMode::from(w.appearance()).is_dark();
    let theme_id = pref.resolve(system_dark);
    let mode = if theme_id.is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    if Theme::global(cx).is_dark() != mode.is_dark() {
        Theme::change(mode, Some(w), cx);
    }
    let custom_rgb = parse_hex_color(&s.accent);
    set_active_fonts(&s.primary_font, &s.secondary_font, cx);
    apply_theme_to_app(theme_id, custom_rgb, w.is_window_active(), s.reduce, cx);
    cx.set_reduce_motion(s.reduce);
    if cx.has_global::<AppController>() {
        cx.global_mut::<AppController>().prefs = s.clone();
    }
}

fn dispatch_tray_download(mode: InspectMode, cx: &mut App) {
    if mode == InspectMode::Manual {
        download_window::open_unified_window(download_window::DownloadMode::Custom, None, true, cx);
        return;
    }
    let existing = {
        let c = cx.global::<AppController>();
        (c.window, c.screen.clone())
    };
    if let (Some(handle), Some(screen)) = existing
        && handle
            .update(cx, |_, w, cx| {
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
                w.activate_window();
                let _ = screen.update(cx, |s, cx| {
                    s.launch_from_clipboard(mode, w, cx);
                });
            })
            .is_ok()
    {
        return;
    }
    cx.global_mut::<AppController>().pending_tray_download = Some(mode);
    show_or_open_window(cx);
}

fn dispatch_url_download(mode: InspectMode, url: String, cx: &mut App) {
    let Some(clean) = clipx_core::native_ipc::validate_http_url(&url) else {
        tracing::warn!(%url, "Rejected invalid URL received from native IPC");
        return;
    };
    if mode == InspectMode::Manual {
        download_window::open_unified_inspect(clean, download_window::DownloadMode::Custom, cx);
        return;
    }
    let existing = {
        let c = cx.global::<AppController>();
        (c.window, c.screen.clone())
    };
    if let (Some(handle), Some(screen)) = existing
        && handle
            .update(cx, |_, w, cx| {
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
                w.activate_window();
                let _ = screen.update(cx, |s, cx| {
                    s.page(Page::Downloads, w, cx);
                    s.start_inspect_url(clean.clone(), mode, w, cx);
                });
            })
            .is_ok()
    {
        return;
    }
    cx.global_mut::<AppController>().pending_url_download = Some((mode, clean));
    show_or_open_window(cx);
}

fn dispatch_app_event(event: Event, cx: &mut App) {
    match event {
        Event::Tray(TrayEvent::Show) => {
            show_or_open_window(cx);
        }
        Event::Tray(TrayEvent::SmartDownload) => {
            dispatch_tray_download(InspectMode::Smart, cx);
        }
        Event::Tray(TrayEvent::CustomDownload) => {
            dispatch_tray_download(InspectMode::Manual, cx);
        }
        Event::Tray(TrayEvent::SmartDownloadUrl(url)) => {
            dispatch_url_download(InspectMode::Smart, url, cx);
        }
        Event::Tray(TrayEvent::CustomDownloadUrl(url)) => {
            dispatch_url_download(InspectMode::Manual, url, cx);
        }
        Event::Tray(TrayEvent::Settings) => {
            settings_window::open_settings_window(cx);
        }
        Event::Tray(TrayEvent::Quit) => {
            request_quit(cx);
        }
        // Route secondary-window events before leasing the main window or `Screen`
        // so cross-window flows can never trigger reentrant `Entity::update` panics.
        Event::Media(m) => {
            match download_window::handle_single_media(*m.clone(), cx) {
                download_window::SingleMediaOutcome::Handled => return,
                download_window::SingleMediaOutcome::StartSmart { media, profile } => {
                    download_window::close_download_window(cx);
                    let (win_handle, screen_weak) = {
                        let c = cx.global::<AppController>();
                        (c.window, c.screen.clone())
                    };
                    if let (Some(handle), Some(screen)) = (win_handle, screen_weak) {
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, w, cx| {
                                let _ = screen.update(cx, |s, cx| {
                                    s.start_smart_from_media_with_profile(
                                        *media,
                                        Some(*profile),
                                        w,
                                        cx,
                                    );
                                });
                            });
                        });
                    }
                    return;
                }
                download_window::SingleMediaOutcome::NotHandled => {}
            }
            let (win_handle, screen_weak) = {
                let c = cx.global::<AppController>();
                (c.window, c.screen.clone())
            };
            if let (Some(handle), Some(screen)) = (win_handle, screen_weak) {
                let _ = handle.update(cx, |_, w, cx| {
                    let _ = screen.update(cx, |s, cx| s.receive(Event::Media(m), w, cx));
                });
            }
        }
        Event::Error(e) => {
            if download_window::handle_single_error(e.clone(), cx) {
                return;
            }
            let (win_handle, screen_weak) = {
                let c = cx.global::<AppController>();
                (c.window, c.screen.clone())
            };
            if let (Some(handle), Some(screen)) = (win_handle, screen_weak) {
                let _ = handle.update(cx, |_, w, cx| {
                    let _ = screen.update(cx, |s, cx| s.receive(Event::Error(e), w, cx));
                });
            }
        }
        Event::EntryImage { url, index, path } => {
            download_window::update_entry_thumbnail(&url, index, &path, cx);
            batch_window::on_batch_entry_thumb(&url, index, &path, cx);
        }
        Event::BatchMedia {
            batch_id,
            url,
            media,
        } => {
            batch_window::on_batch_media(&batch_id, &url, *media, cx);
        }
        Event::BatchError {
            batch_id,
            url,
            error,
        } => {
            batch_window::on_batch_error(&batch_id, &url, error, cx);
        }
        Event::BatchImage {
            batch_id,
            url,
            path,
        } => {
            batch_window::on_batch_image(&batch_id, &url, path, cx);
        }
        Event::BatchInspectDone { batch_id } => {
            batch_window::on_batch_inspect_done(&batch_id, cx);
        }
        other => {
            match &other {
                Event::Image(url, path) => {
                    download_window::update_thumbnail(url, path, cx);
                }
                Event::Terminal(chunk) => {
                    download_window::handle_single_stage(&chunk.line, cx);
                }
                _ => {}
            }
            let (win_handle, screen_weak) = {
                let c = cx.global_mut::<AppController>();
                match &other {
                    Event::Job(j) => {
                        if let Some(old) = c.jobs.iter_mut().find(|x| x.id == j.id) {
                            *old = (**j).clone();
                        } else {
                            c.jobs.insert(0, (**j).clone());
                        }
                    }
                    Event::Removed(id) => {
                        c.jobs.retain(|x| x.id != *id);
                        c.seen_history.remove(id);
                    }
                    Event::Reordered(order) => {
                        let mut by_id: HashMap<i64, Job> =
                            c.jobs.drain(..).map(|j| (j.id, j)).collect();
                        for id in order {
                            if let Some(j) = by_id.remove(id) {
                                c.jobs.push(j);
                            }
                        }
                        c.jobs.extend(by_id.into_values());
                    }
                    Event::Versions(v) => {
                        c.versions = v.clone();
                    }
                    Event::Tools(t) => {
                        c.tools = t.clone();
                    }
                    _ => {}
                }
                (c.window, c.screen.clone())
            };
            if let (Some(handle), Some(screen)) = (win_handle, screen_weak) {
                let _ = handle.update(cx, |_, w, cx| {
                    let _ = screen.update(cx, |s, cx| s.receive(other, w, cx));
                });
            }
        }
    }
}

/// Opens a native file or folder picker using `ashpd 0.14` on Linux so that
/// `org.freedesktop.portal.Request` uses `CacheProperties::No` (fixing the
/// upstream `ashpd 0.13` / `gpui_platform_linux` `zbus::proxy` `GetAll` warning
/// without silencing `zbus` logs globally). Falls back to GPUI's built-in
/// prompt on Windows and macOS.
pub(crate) fn prompt_for_paths_native(
    w: &Window,
    options: PathPromptOptions,
    cx: &App,
) -> async_channel::Receiver<anyhow::Result<Option<Vec<PathBuf>>>> {
    let (tx, rx) = async_channel::bounded(1);
    #[cfg(target_os = "linux")]
    {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        let win_handle = HasWindowHandle::window_handle(w).ok().map(|h| h.as_raw());
        let disp_handle = HasDisplayHandle::display_handle(w).ok().map(|h| h.as_raw());
        cx.foreground_executor()
            .spawn(async move {
                let identifier = match win_handle {
                    Some(wh) => {
                        ashpd::WindowIdentifier::from_raw_handle(&wh, disp_handle.as_ref()).await
                    }
                    None => None,
                };
                let title = if options.directories {
                    "Open Folder"
                } else {
                    "Open File"
                };
                let request = match ashpd::desktop::file_chooser::OpenFileRequest::default()
                    .identifier(identifier)
                    .modal(true)
                    .title(title)
                    .accept_label(options.prompt.as_ref().map(|s| s.as_str()))
                    .multiple(options.multiple)
                    .directory(options.directories)
                    .send()
                    .await
                {
                    Ok(req) => req,
                    Err(e) => {
                        let _ = tx.send(Err(anyhow::Error::from(e))).await;
                        return;
                    }
                };
                let result = match request.response() {
                    Ok(resp) => Ok(Some(
                        resp.uris()
                            .iter()
                            .filter_map(|u| url::Url::parse(u.as_str()).ok())
                            .filter_map(|u| u.to_file_path().ok())
                            .collect::<Vec<_>>(),
                    )),
                    Err(ashpd::Error::Response(_)) => Ok(None),
                    Err(e) => Err(anyhow::Error::from(e)),
                };
                let _ = tx.send(result).await;
            })
            .detach();
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = w;
        let picker = cx.prompt_for_paths(options);
        cx.foreground_executor()
            .spawn(async move {
                let res = match picker.await {
                    Ok(Ok(paths)) => Ok(paths),
                    Ok(Err(e)) => Err(e),
                    Err(e) => Err(anyhow::Error::from(e)),
                };
                let _ = tx.send(res).await;
            })
            .detach();
    }
    rx
}

fn finish_converter_event(cx: &mut App, ev: clipx_converter::ConverterEvent) {
    let (win_handle, screen_weak) = {
        let c = cx.global::<AppController>();
        (c.window, c.screen.clone())
    };
    if let (Some(handle), Some(screen)) = (win_handle, screen_weak) {
        let _ = handle.update(cx, |_, w, cx| {
            let _ = screen.update(cx, |s, cx| s.receive_converter(ev, w, cx));
        });
    }
}

fn finish_compressor_event(cx: &mut App, ev: clipx_compressor::CompressorEvent) {
    let (win_handle, screen_weak) = {
        let c = cx.global::<AppController>();
        (c.window, c.screen.clone())
    };
    if let (Some(handle), Some(screen)) = (win_handle, screen_weak) {
        let _ = handle.update(cx, |_, w, cx| {
            let _ = screen.update(cx, |s, cx| s.receive_compressor(ev, w, cx));
        });
    }
}

fn finish_tool_monitor_event(
    cx: &mut App,
    target: clipx_downloader::monitor::Target,
    status: clipx_downloader::monitor::Status,
) {
    let (win_handle, screen_weak) = {
        let c = cx.global::<AppController>();
        (c.window, c.screen.clone())
    };
    if let (Some(handle), Some(screen)) = (win_handle, screen_weak) {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = screen.update(cx, |s, cx| {
                // Positive IDs belong to Converter; negative IDs belong to Compressor.
                if target.id > 0 {
                    s.converter.send(ConverterRequest::SetAvailability(
                        target.id,
                        status.availability,
                    ));
                } else if target.id < 0 {
                    s.compressor.send(CompressorRequest::SetAvailability(
                        -target.id,
                        status.availability,
                    ));
                }
                cx.notify();
            });
        });
    }
}

pub fn run(
    client: Client,
    converter: ConverterClient,
    compressor: CompressorClient,
    updater: UpdaterClient,
    tool_watch_tx: clipx_downloader::monitor::WatchSender<Vec<clipx_downloader::monitor::Target>>,
    tool_watch_rx: async_channel::Receiver<(
        clipx_downloader::monitor::Target,
        clipx_downloader::monitor::Status,
    )>,
) {
    gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            load_fonts(cx);
            // Seed bundled UI/mono fonts before gpui_component::init so its default
            // mono_font probe never requests missing "DejaVu Sans Mono" or its
            // sentinel "gpui-kit-font-that-is-not-installed" family.
            let mut initial_theme = Theme::default();
            initial_theme.font_family = UI_FONT.into();
            initial_theme.mono_font_family = META_FONT.into();
            cx.set_global(initial_theme);
            gpui_component::init(cx);
            {
                let reg = gpui_component::ThemeRegistry::global(cx);
                let light = reg.default_light_theme().clone();
                let dark = reg.default_dark_theme().clone();
                let t = Theme::global_mut(cx);
                t.light_theme = light;
                t.dark_theme = dark;
            }
            cx.bind_keys([
                KeyBinding::new("ctrl-n", NewDownload, Some("ClipX")),
                KeyBinding::new("ctrl-b", ToggleSidebar, Some("ClipX")),
                KeyBinding::new("ctrl-f", Find, Some("ClipX")),
                KeyBinding::new("ctrl-,", Preferences, Some("ClipX")),
                KeyBinding::new("escape", Dismiss, Some("ClipX")),
                KeyBinding::new("escape", Dismiss, Some("ClipXInspectModal")),
                KeyBinding::new("escape", Dismiss, Some("ClipXUpdateModal")),
                KeyBinding::new("escape", Dismiss, Some("ClipXSettingsWindow")),
                KeyBinding::new("escape", Dismiss, Some("ClipXProfilesWindow")),
                KeyBinding::new("escape", Dismiss, Some("ClipXDownloadWindow")),
                KeyBinding::new("f2", Rename, Some("ClipX")),
                KeyBinding::new("delete", Remove, Some("ClipX")),
                KeyBinding::new("ctrl-c", CopyUrl, Some("ClipX")),
                KeyBinding::new("ctrl-a", SelectAllJobs, Some("ClipX")),
                KeyBinding::new("ctrl-tab", NextPage, Some("ClipX")),
                KeyBinding::new("ctrl-shift-tab", PreviousPage, Some("ClipX")),
                KeyBinding::new("down", NextJob, Some("ClipX")),
                KeyBinding::new("up", PreviousJob, Some("ClipX")),
                KeyBinding::new("enter", OpenSelected, Some("ClipX")),
                KeyBinding::new("alt-enter", ShowProperties, Some("ClipX")),
                KeyBinding::new("alt-space", ShowWindowMenu, Some("ClipX")),
            ]);
            let seen_history = client
                .jobs
                .iter()
                .filter(|j| matches!(j.state, State::Completed | State::Failed | State::Cancelled))
                .map(|j| j.id)
                .collect();
            let locale = i18n::set_language_pref(&client.settings.language);
            gpui_component::set_locale(locale.code());
            let rx = client.rx;
            let conv_rx = converter.rx;
            let cmp_rx = compressor.rx;
            let upd_rx = updater.rx.clone();
            let init_theme_id = ThemePreference::parse(&client.settings.theme).resolve(true);
            let init_accent = parse_hex_color(&client.settings.accent);
            clipx_platform::set_live_theme_snapshot(
                clipx_core::native_ipc::ThemeSnapshot::from_theme_id(
                    init_theme_id,
                    init_accent,
                    client.settings.reduce,
                ),
            );
            cx.set_global(ActiveTheme(init_theme_id));
            cx.set_global(AccentOverride(init_accent));
            cx.set_global(AppController {
                tx: client.tx,
                converter_tx: converter.tx,
                compressor_tx: compressor.tx,
                updater,
                update_state: UpdateState::Idle,
                last_update_meta: None,
                update_dialog_open: false,
                tool_watch_tx,
                prefs: client.settings,
                jobs: client.jobs,
                versions: i18n::t("tool-checking"),
                tools: ToolDiagnostics::default(),
                seen_history,
                window: None,
                settings_window: None,
                settings_ui: settings_window::SettingsUiState::default(),
                profiles_window: None,
                download_window: None,
                download_view: None,
                notified_batches: HashSet::new(),
                #[cfg(debug_assertions)]
                update_preview_open: false,
                screen: None,
                opening: false,
                pending_quit_confirm: false,
                pending_tray_download: None,
                pending_url_download: None,
                dest_status_cache: HashMap::new(),
                dest_status_pending: HashSet::new(),
            });
            show_or_open_window(cx);
            cx.spawn(async move |cx| {
                while let Ok(event) = rx.recv().await {
                    cx.update(|cx| dispatch_app_event(event, cx));
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                while let Ok(ev) = conv_rx.recv().await {
                    cx.update(|cx| finish_converter_event(cx, ev));
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                while let Ok(ev) = cmp_rx.recv().await {
                    cx.update(|cx| finish_compressor_event(cx, ev));
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                while let Ok((target, status)) = tool_watch_rx.recv().await {
                    cx.update(|cx| finish_tool_monitor_event(cx, target, status));
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                while let Ok(ev) = upd_rx.recv().await {
                    cx.update(|cx| updater_ui::dispatch_updater_event(ev, cx));
                }
            })
            .detach();
        });
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Page {
    Downloads,
    Completed,
    History,
    Converter,
    Compressor,
    Terminal,
    Settings,
}
impl Page {
    pub const ALL: [Self; 7] = [
        Self::Downloads,
        Self::Completed,
        Self::History,
        Self::Converter,
        Self::Compressor,
        Self::Terminal,
        Self::Settings,
    ];
    pub const LIBRARY: [Self; 3] = [Self::Downloads, Self::Completed, Self::History];
    pub const TOOLS: [Self; 3] = [Self::Converter, Self::Compressor, Self::Terminal];
    /// Resolves any stored page identifier safely, falling back to `Downloads`
    /// for removed TYPES tabs (`video`, `audio`, `playlists`, `other`) or unknown values.
    #[allow(dead_code)]
    pub fn from_stored_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "completed" => Self::Completed,
            "history" => Self::History,
            "converter" => Self::Converter,
            "compressor" => Self::Compressor,
            "terminal" => Self::Terminal,
            "settings" => Self::Settings,
            _ => Self::Downloads,
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::Downloads => i18n::t("nav-downloads"),
            Self::Completed => i18n::t("nav-completed"),
            Self::History => i18n::t("nav-history"),
            Self::Converter => i18n::t("nav-converter"),
            Self::Compressor => i18n::t("nav-compressor"),
            Self::Terminal => i18n::t("nav-terminal"),
            Self::Settings => i18n::t("nav-settings"),
        }
    }
    pub fn search_placeholder_key(self) -> &'static str {
        match self {
            Self::Downloads | Self::Settings => "search-downloads",
            Self::Completed => "search-completed",
            Self::History => "search-history",
            Self::Converter => "search-converter",
            Self::Compressor => "search-compressor",
            Self::Terminal => "search-terminal",
        }
    }
    pub fn search_placeholder(self) -> String {
        i18n::t(self.search_placeholder_key())
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Downloads => "download",
            Self::Completed => "circle-check",
            Self::History => "rotate-ccw-clock",
            Self::Converter => "arrow-left-right",
            Self::Compressor => "minimize-2",
            Self::Terminal => "terminal",
            Self::Settings => "settings",
        }
    }
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }
    #[allow(dead_code)]
    pub fn next_visible(self, _terminal_enabled: bool) -> Self {
        self.next_visible_tools(false, true)
    }
    pub fn next_visible_tools(self, converter_enabled: bool, _terminal_enabled: bool) -> Self {
        let mut idx = self.index();
        for _ in 0..Self::ALL.len() {
            idx = (idx + 1) % Self::ALL.len();
            let p = Self::ALL[idx];
            if p == Self::Converter && !converter_enabled {
                continue;
            }
            return p;
        }
        Self::Downloads
    }
    #[allow(dead_code)]
    pub fn prev_visible(self, _terminal_enabled: bool) -> Self {
        self.prev_visible_tools(false, true)
    }
    pub fn prev_visible_tools(self, converter_enabled: bool, _terminal_enabled: bool) -> Self {
        let mut idx = self.index();
        for _ in 0..Self::ALL.len() {
            idx = (idx + Self::ALL.len() - 1) % Self::ALL.len();
            let p = Self::ALL[idx];
            if p == Self::Converter && !converter_enabled {
                continue;
            }
            return p;
        }
        Self::Downloads
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum InspectMode {
    #[default]
    Unified,
    Manual,
    Smart,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum PlaylistMode {
    Single,
    #[default]
    All,
    Selected,
}

fn format_badge(count: usize) -> Option<String> {
    match count {
        0 => None,
        1..=99 => Some(count.to_string()),
        _ => Some("99+".into()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum SortKey {
    #[default]
    Added,
    Name,
    Size,
    Duration,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum HistoryPeriod {
    #[default]
    All,
    Today,
    Yesterday,
    Last7Days,
    Last30Days,
    Earlier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaTypeFilter {
    Video,
    Audio,
    Playlist,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FilterState {
    pub kind: Option<MediaTypeFilter>,
    pub format: Option<String>,
    pub state: Option<State>,
    pub platform: Option<String>,
    pub resolution: Option<u32>,
    pub period: HistoryPeriod,
    pub sort: SortKey,
    pub ascending: bool,
}

impl Default for FilterState {
    fn default() -> Self {
        Self {
            kind: None,
            format: None,
            state: None,
            platform: None,
            resolution: None,
            period: HistoryPeriod::All,
            sort: SortKey::Added,
            ascending: false,
        }
    }
}

impl FilterState {
    pub fn active_count(&self) -> usize {
        usize::from(self.kind.is_some())
            + usize::from(self.format.is_some())
            + usize::from(self.state.is_some())
            + usize::from(self.platform.is_some())
            + usize::from(self.resolution.is_some())
            + usize::from(self.period != HistoryPeriod::All)
    }
    pub fn is_default(&self) -> bool {
        self.active_count() == 0 && self.sort == SortKey::Added && !self.ascending
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

const FILTER_POPOVER_W: f32 = 236.;
const FILTER_POPOVER_MAX_H: f32 = 360.;
const FILTER_POPOVER_FOOTER_H: f32 = 37.;

pub(crate) fn filter_popover_max_height(viewport_h: f32) -> f32 {
    (viewport_h - 84.).clamp(180., FILTER_POPOVER_MAX_H)
}

#[derive(Clone)]
enum FilterAction {
    Kind(Option<MediaTypeFilter>),
    Format(Option<String>),
    State(Option<State>),
    Platform(Option<String>),
    Resolution(Option<u32>),
    Period(HistoryPeriod),
    Sort(SortKey),
    Ascending(bool),
    Reset,
}

enum FilterEntry {
    Heading {
        key: &'static str,
        first: bool,
    },
    Separator,
    Option {
        label: String,
        glyph: &'static str,
        checked: bool,
        action: FilterAction,
    },
}

fn filter_states_for_page(page: Page) -> &'static [State] {
    match page {
        Page::Completed => &[],
        Page::History => &[State::Completed, State::Failed, State::Cancelled],
        _ => &[
            State::Queued,
            State::Downloading,
            State::Processing,
            State::Paused,
            State::Completed,
            State::Failed,
            State::Cancelled,
        ],
    }
}

fn filter_state_icon(state: State) -> &'static str {
    match state {
        State::Queued => "clock",
        State::Downloading => "arrow-down",
        State::Processing => "loader",
        State::Paused => "pause",
        State::Completed => "circle-check",
        State::Failed | State::Interrupted => "circle-alert",
        State::Cancelled => "circle-x",
    }
}

fn count_badge_for_jobs(
    jobs: &[Job],
    recent_completed: usize,
    seen_history: &HashSet<i64>,
    page: Page,
) -> usize {
    match page {
        Page::Downloads => jobs.iter().filter(|j| j.state.running()).count(),
        Page::Completed => recent_completed,
        Page::History => jobs
            .iter()
            .filter(|j| {
                !j.history_hidden
                    && matches!(j.state, State::Completed | State::Failed | State::Cancelled)
                    && !seen_history.contains(&j.id)
            })
            .count(),
        Page::Converter | Page::Compressor | Page::Terminal | Page::Settings => 0,
    }
}

type Field = Entity<InputState>;
struct Screen {
    tx: async_channel::Sender<Request>,
    prefs: Settings,
    jobs: Vec<Job>,
    meters: HashMap<i64, Entity<library::Meter>>,
    total: Entity<library::Speed>,
    scroll: UniformListScrollHandle,
    terminal_scroll: UniformListScrollHandle,
    terminal: TerminalBuffer,
    terminal_session: Option<i64>,
    terminal_source: TerminalSourceFilter,
    terminal_selected: HashSet<u64>,
    terminal_auto_paused: bool,
    terminal_unread: bool,
    converter: converter::ConverterUi,
    compressor: compressor::CompressorUi,
    focus: FocusHandle,
    inspect_focus: FocusHandle,
    search: Field,
    playlist_popover_search: Field,
    name: Field,
    rename: Field,
    accent_input: Field,
    speed_limit_input: Field,
    proxy_input: Field,
    profile_filename_input: Field,
    profile_sub_lang_input: Field,
    editing: Option<i64>,
    selected: HashSet<i64>,
    selection_anchor: Option<i64>,
    page: Page,
    collapsed: bool,
    auto_collapsed: bool,
    hovered_nav: Option<Page>,
    hovered_section: Option<usize>,
    hovered_new_main: bool,
    pressed_new_main: bool,
    hovered_new_chevron: bool,
    pressed_new_chevron: bool,
    new_menu_open: bool,
    open_playlist_popover: Option<i64>,
    open_more_menu: Option<i64>,
    open_filter_menu: bool,
    filter_focus: FocusHandle,
    filter_scroll: ScrollHandle,
    filter_cursor: Option<usize>,

    recent_completed: usize,
    completed_badge_visible: bool,
    completed_badge_timer: Option<Task<()>>,
    seen_history: HashSet<i64>,
    storage_snapshot: Option<storage_settings::StorageSnapshot>,
    storage_loading: bool,
    storage_refresh_spin_active: bool,
    storage_spin_token: u64,
    storage_spin_started_at: Option<std::time::Instant>,
    storage_generation: u64,
    storage_dirty: bool,
    last_storage_key: String,

    searching: bool,
    filter: FilterState,
    loading: bool,
    inspect_mode: InspectMode,
    inspect_url: String,
    inspect_stage: usize,
    smart_url: Option<String>,
    notice: Option<String>,
    notice_seq: u64,
    maintenance_msg: Option<(bool, String)>,
    status_dock_seq: u64,
    error: String,
    versions: String,
    tools: ToolDiagnostics,
    media: Option<Media>,
    exiting_media: Option<Media>,
    thumb: PathBuf,
    folder: PathBuf,
}
fn set(field: &Field, value: String, w: &mut Window, cx: &mut App) {
    field.update(cx, |s, cx| s.set_value(value, w, cx))
}
fn focus(field: &Field, w: &mut Window, cx: &mut App) {
    field.update(cx, |s, cx| s.focus(w, cx))
}
impl Screen {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, converter_tx, compressor_tx, prefs, jobs, versions, tools, seen_history) = {
            let c = cx.global::<AppController>();
            (
                c.tx.clone(),
                c.converter_tx.clone(),
                c.compressor_tx.clone(),
                c.prefs.clone(),
                c.jobs.clone(),
                c.versions.clone(),
                c.tools.clone(),
                c.seen_history.clone(),
            )
        };
        let converter = converter::ConverterUi::new(converter_tx, &prefs);
        let compressor = compressor::CompressorUi::new(compressor_tx);
        let mut field = |s: String| cx.new(|cx| InputState::new(w, cx).placeholder(s));
        let search = field(Page::Downloads.search_placeholder());
        let playlist_popover_search = field(i18n::t("playlist-popover-search"));
        let name = field(i18n::t("placeholder-filename"));
        let rename = field(i18n::t("placeholder-filename"));
        let cur_theme_id = active_theme_id(cx);
        let initial_accent = if prefs.accent.is_empty() {
            default_accent_hex(cur_theme_id).to_string()
        } else {
            prefs.accent.clone()
        };
        let accent_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(default_accent_hex(cur_theme_id))
                .default_value(initial_accent)
        });
        let speed_init = prefs.speed_limit.to_string();
        let speed_limit_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("0")
                .default_value(speed_init)
        });
        let proxy_init = prefs.proxy.clone();
        let proxy_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(i18n::t("pref-proxy-placeholder"))
                .default_value(proxy_init)
        });
        let active_prof = prefs.active_profile().clone();
        let profile_filename_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("{title}")
                .default_value(active_prof.filename_template.clone())
        });
        let profile_sub_lang_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("en, pt-BR")
                .default_value(active_prof.subtitle_lang.clone())
        });
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        cx.subscribe(&playlist_popover_search, |_, _, _: &InputEvent, cx| {
            cx.notify()
        })
        .detach();
        cx.subscribe_in(&rename, w, |s, field, ev: &InputEvent, w, cx| match ev {
            InputEvent::PressEnter { .. } => {
                if let Some(id) = s.editing.take() {
                    s.send(Request::Rename(id, field.read(cx).value().to_string()));
                    w.focus(&s.focus, cx);
                    cx.notify()
                }
            }
            InputEvent::Blur => {
                s.editing = None;
                cx.notify()
            }
            _ => {}
        })
        .detach();
        cx.subscribe_in(&accent_input, w, |s, field, ev: &InputEvent, w, cx| {
            if matches!(ev, InputEvent::Change) {
                let raw = field.read(cx).value().to_string();
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    if !s.prefs.accent.is_empty() {
                        s.prefs.accent.clear();
                        theme(&s.prefs, w, cx);
                        s.save(cx);
                    } else {
                        cx.notify();
                    }
                } else if let Some(rgb) = parse_hex_color(trimmed) {
                    let formatted = format_hex_color(rgb);
                    let default_hex = default_accent_hex(active_theme_id(cx));
                    let next = if formatted.eq_ignore_ascii_case(default_hex) {
                        String::new()
                    } else {
                        formatted
                    };
                    if s.prefs.accent != next {
                        s.prefs.accent = next;
                        theme(&s.prefs, w, cx);
                        s.save(cx);
                    } else {
                        cx.notify();
                    }
                } else {
                    cx.notify();
                }
            }
        })
        .detach();
        cx.subscribe_in(&speed_limit_input, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                let raw = field.read(cx).value().to_string();
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    if s.prefs.speed_limit != 0 {
                        s.prefs.speed_limit = 0;
                        s.save(cx);
                    }
                } else if let Ok(v) = trimmed.parse::<u32>() {
                    if s.prefs.speed_limit != v {
                        s.prefs.speed_limit = v;
                        s.save(cx);
                    }
                } else {
                    cx.notify();
                }
            }
        })
        .detach();
        cx.subscribe_in(&proxy_input, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                let raw = field.read(cx).value().to_string();
                let trimmed = raw.trim().to_string();
                if valid_proxy(&trimmed) {
                    if s.prefs.proxy != trimmed {
                        s.prefs.proxy = trimmed;
                        s.save(cx);
                    } else {
                        cx.notify();
                    }
                } else {
                    cx.notify();
                }
            }
        })
        .detach();
        cx.subscribe_in(
            &profile_filename_input,
            w,
            |s, field, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    let val = field.read(cx).value().to_string();
                    let active = s.prefs.active_profile_mut();
                    if active.filename_template != val {
                        active.filename_template = val;
                        s.save(cx);
                    }
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &profile_sub_lang_input,
            w,
            |s, field, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    let val = field.read(cx).value().to_string();
                    let active = s.prefs.active_profile_mut();
                    if active.subtitle_lang != val {
                        active.subtitle_lang = val;
                        s.save(cx);
                    }
                }
            },
        )
        .detach();
        let handle = cx.focus_handle();
        w.focus(&handle, cx);
        let weak = cx.weak_entity();
        w.observe_window_appearance(move |w, cx| {
            let _ = weak.update(cx, |s, cx| {
                if ThemePreference::parse(&s.prefs.theme) == ThemePreference::System {
                    theme(&s.prefs, w, cx);
                    if s.prefs.accent.is_empty() {
                        let def_hex = default_accent_hex(active_theme_id(cx));
                        s.accent_input.update(cx, |input, cx| {
                            input.set_placeholder(def_hex, w, cx);
                            input.set_value(def_hex, w, cx);
                        });
                    }
                    cx.notify()
                }
            });
        })
        .detach();
        cx.observe_window_activation(w, |s, w, cx| {
            theme(&s.prefs, w, cx);
            cx.notify();
        })
        .detach();
        let meters = jobs
            .iter()
            .map(|j| {
                let model = Self::meter_model(j, Progress::default(), &prefs);
                (j.id, cx.new(|_| library::Meter { model }))
            })
            .collect();
        let collapsed = prefs.sidebar_collapsed;
        let last_storage_key = storage_settings::destinations_cache_key(&prefs);
        Self {
            tx,
            prefs,
            jobs,
            meters,
            total: cx.new(|_| library::Speed::default()),
            scroll: UniformListScrollHandle::new(),
            terminal_scroll: UniformListScrollHandle::new(),
            terminal: TerminalBuffer::default(),
            terminal_session: None,
            terminal_source: TerminalSourceFilter::All,
            terminal_selected: HashSet::new(),
            terminal_auto_paused: false,
            terminal_unread: false,
            converter,
            compressor,
            focus: handle,
            inspect_focus: cx.focus_handle(),
            search,
            playlist_popover_search,
            name,
            rename,
            accent_input,
            speed_limit_input,
            proxy_input,
            profile_filename_input,
            profile_sub_lang_input,
            editing: None,
            selected: HashSet::new(),
            selection_anchor: None,
            page: Page::Downloads,
            collapsed,
            auto_collapsed: false,
            hovered_nav: None,
            hovered_section: None,
            hovered_new_main: false,
            pressed_new_main: false,
            hovered_new_chevron: false,
            pressed_new_chevron: false,
            new_menu_open: false,
            open_playlist_popover: None,
            open_more_menu: None,
            open_filter_menu: false,
            filter_focus: cx.focus_handle(),
            filter_scroll: ScrollHandle::new(),
            filter_cursor: None,

            recent_completed: 0,
            completed_badge_visible: false,
            completed_badge_timer: None,
            seen_history,
            storage_snapshot: None,
            storage_loading: false,
            storage_refresh_spin_active: false,
            storage_spin_token: 0,
            storage_spin_started_at: None,
            storage_generation: 0,
            storage_dirty: true,
            last_storage_key,

            searching: false,
            filter: FilterState::default(),
            loading: false,
            inspect_mode: InspectMode::Manual,
            inspect_url: String::new(),
            inspect_stage: 0,
            smart_url: None,
            notice: None,
            notice_seq: 0,
            maintenance_msg: None,
            status_dock_seq: 0,
            error: String::new(),
            versions,
            tools,
            media: None,
            exiting_media: None,
            thumb: PathBuf::new(),
            folder: PathBuf::new(),
        }
    }
    fn send(&self, r: Request) {
        let _ = self.tx.try_send(r);
    }
    fn show_notice(&mut self, msg: impl Into<String>, w: &mut Window, cx: &mut Context<Self>) {
        self.notice_seq = self.notice_seq.wrapping_add(1);
        let seq = self.notice_seq;
        self.notice = Some(msg.into());
        cx.spawn_in(w, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            let _ = this.update(cx, |s, cx| {
                if s.notice_seq == seq {
                    s.notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn mark_seen(&mut self, cx: &mut App) {
        if self.page == Page::History {
            for j in &self.jobs {
                if matches!(j.state, State::Completed | State::Failed | State::Cancelled) {
                    self.seen_history.insert(j.id);
                    if cx.has_global::<AppController>() {
                        cx.global_mut::<AppController>().seen_history.insert(j.id);
                    }
                }
            }
        }
    }
    fn record_recent_completion(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.recent_completed += 1;
        self.completed_badge_visible = true;
        let reduce = self.prefs.reduce;
        // Replacing the stored Task cancels any in-flight 5-second timer automatically.
        self.completed_badge_timer = Some(cx.spawn_in(w, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |s, cx| {
                s.completed_badge_visible = false;
                if reduce {
                    s.recent_completed = 0;
                }
                cx.notify();
            });
            if !reduce {
                cx.background_executor()
                    .timer(Duration::from_millis(240))
                    .await;
                let _ = this.update(cx, |s, cx| {
                    if !s.completed_badge_visible {
                        s.recent_completed = 0;
                        cx.notify();
                    }
                });
            }
        }));
    }
    pub(crate) fn open_media_path(
        &mut self,
        path: &std::path::Path,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if path.as_os_str().is_empty() || !path.exists() {
            self.show_notice(i18n::t("playlist-file-missing"), w, cx);
            cx.notify();
            return;
        }
        clipx_platform::play_media(path.to_path_buf());
    }
    pub(crate) fn open_completed_job(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else {
            return;
        };
        if job.state != State::Completed || job.missing() {
            return;
        }
        if job.playlist {
            if !job.folder.as_os_str().is_empty() && job.folder.exists() {
                clipx_platform::open(job.folder.clone());
            } else {
                self.show_notice(i18n::t("playlist-no-playable-files"), w, cx);
                cx.notify();
            }
            return;
        }
        let path = job.file.clone();
        self.open_media_path(&path, w, cx);
    }
    fn badge_count(&self, page: Page) -> usize {
        count_badge_for_jobs(&self.jobs, self.recent_completed, &self.seen_history, page)
    }
    fn toggle_sidebar(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if w.has_active_dialog(cx)
            || self.new_menu_open
            || w.viewport_size().width < px(SIDEBAR_AUTO_COLLAPSE_PX)
        {
            return;
        }
        self.collapsed = !self.collapsed;
        self.prefs.sidebar_collapsed = self.collapsed;
        self.save(cx);
    }
    fn toggle_section(&mut self, section: usize, cx: &mut Context<Self>) {
        match section {
            0 => self.prefs.library_expanded = !self.prefs.library_expanded,
            _ => self.prefs.tools_expanded = !self.prefs.tools_expanded,
        }
        self.save(cx);
    }
    fn apply_filter_action(&mut self, action: FilterAction, cx: &mut Context<Self>) {
        match action {
            FilterAction::Kind(v) => {
                self.filter.kind = v;
                self.selected.clear();
            }
            FilterAction::Format(v) => {
                self.filter.format = v;
                self.selected.clear();
            }
            FilterAction::State(v) => {
                self.filter.state = v;
                self.selected.clear();
            }
            FilterAction::Platform(v) => {
                self.filter.platform = v;
                self.selected.clear();
            }
            FilterAction::Resolution(v) => {
                self.filter.resolution = v;
                self.selected.clear();
            }
            FilterAction::Period(v) => {
                self.filter.period = v;
                self.selected.clear();
            }
            FilterAction::Sort(v) => {
                self.filter.sort = v;
            }
            FilterAction::Ascending(v) => {
                self.filter.ascending = v;
            }
            FilterAction::Reset => {
                self.filter.reset();
                self.selected.clear();
            }
        }
        self.filter_cursor = None;
        self.open_filter_menu = false;
        cx.notify();
    }
    pub(crate) fn sync_profile_inputs(
        &self,
        prof: &profiles::DownloadProfile,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tpl = prof.filename_template.clone();
        let lang = prof.subtitle_lang.clone();
        self.profile_filename_input.update(cx, |inp, cx| {
            if inp.value().as_ref() != tpl {
                inp.set_value(tpl, w, cx);
            }
        });
        self.profile_sub_lang_input.update(cx, |inp, cx| {
            if inp.value().as_ref() != lang {
                inp.set_value(lang, w, cx);
            }
        });
    }
    pub(crate) fn sync_profile_inputs_if_unfocused(
        &self,
        prof: &profiles::DownloadProfile,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tpl = prof.filename_template.clone();
        let lang = prof.subtitle_lang.clone();
        if !self
            .profile_filename_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(w)
        {
            self.profile_filename_input.update(cx, |inp, cx| {
                if inp.value().as_ref() != tpl {
                    inp.set_value(tpl, w, cx);
                }
            });
        }
        if !self
            .profile_sub_lang_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(w)
        {
            self.profile_sub_lang_input.update(cx, |inp, cx| {
                if inp.value().as_ref() != lang {
                    inp.set_value(lang, w, cx);
                }
            });
        }
    }
    pub(crate) fn pick_active_profile_folder(&self, w: &mut Window, cx: &mut Context<Self>) {
        let picker = prompt_for_paths_native(
            w,
            PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(i18n::t("tip-choose-folder").into()),
            },
            cx,
        );
        cx.spawn(async move |this, cx| {
            let result = picker.recv().await;
            let _ = this.update(cx, |s, cx| {
                if let Ok(Ok(Some(mut paths))) = result
                    && let Some(path) = paths.pop()
                {
                    s.prefs.active_profile_mut().custom_folder = path.clone();
                    s.save(cx);
                    storage_settings::recheck_destination(path, cx);
                }
            });
        })
        .detach();
    }
    pub(crate) fn start_smart_from_media(
        &mut self,
        m: Media,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_smart_from_media_with_profile(m, None, w, cx);
    }
}

#[derive(Debug)]
enum SmartJobFailure {
    Ambiguous { notice: String, media: Box<Media> },
    DestinationError(String),
    Cancelled(&'static str),
}

/// Resolves a Smart Download `Job` from an explicit `DownloadProfile` snapshot
/// without touching GPUI window/entity state, keeping job creation atomic,
/// immutable, and safe to execute outside nested UI updates.
fn build_smart_job(
    m: Media,
    profile: profiles::DownloadProfile,
    prefs: &Settings,
    default_root: &std::path::Path,
    thumbnail: PathBuf,
) -> Result<Job, SmartJobFailure> {
    match clipx_downloader::media::smart_plan_with_profile(&m, &profile) {
        SmartPlan::Ready {
            format_index,
            output,
            name,
        } => {
            let Some(format) = m.formats.get(format_index).cloned() else {
                return Err(SmartJobFailure::Ambiguous {
                    notice: "No compatible format available".into(),
                    media: Box::new(m),
                });
            };
            let meta = job_meta_from_media(&m, &format);
            let temp_job = Job {
                format: format.clone(),
                output: output.clone(),
                playlist: m.playlist,
                ..Default::default()
            };
            let (_, folder) = profiles::resolve_download_destination(
                prefs,
                default_root,
                Some(&profile),
                None,
                None,
                temp_job.media_kind(),
                m.playlist.then_some(name.as_str()),
            )
            .map_err(|err| match err {
                profiles::DestinationError::EmptyCustomFolder => {
                    SmartJobFailure::DestinationError(i18n::t("dl-dest-error-empty-custom"))
                }
                profiles::DestinationError::EmptyDefaultFolder => {
                    SmartJobFailure::DestinationError(i18n::t_args(
                        "dl-dest-error-unavailable",
                        &[("path", "".into())],
                    ))
                }
            })?;
            let playlist_total = m.entries.len();
            let sub = if profile.download_subtitles && !format.audio {
                profile.subtitle_lang.trim().to_string()
            } else {
                String::new()
            };
            Ok(Job {
                url: m.url,
                name,
                folder,
                thumbnail,
                format,
                output,
                sub,
                priority: profile.priority,
                playlist: m.playlist,
                playlist_total,
                playlist_selected_count: playlist_total,
                meta,
                profile_snapshot: Some(profile),
                ..Default::default()
            })
        }
        SmartPlan::Ambiguous(reason) => {
            let notice = if m.playlist {
                i18n::t("dl-smart-playlist-fallback")
            } else {
                reason.to_string()
            };
            Err(SmartJobFailure::Ambiguous {
                notice,
                media: Box::new(m),
            })
        }
        SmartPlan::Cancelled(reason) => Err(SmartJobFailure::Cancelled(reason)),
    }
}

impl Screen {
    pub(crate) fn start_smart_from_media_with_profile(
        &mut self,
        m: Media,
        explicit_profile: Option<profiles::DownloadProfile>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !m.playlist && is_duplicate_active(&self.jobs, &m.url) {
            self.show_notice(i18n::t("notice-already-active"), w, cx);
            cx.notify();
            return;
        }
        let profile = explicit_profile.unwrap_or_else(|| self.prefs.active_profile().clone());
        let default_root = if self.prefs.folder.as_os_str().is_empty() {
            clipx_platform::directories().1
        } else {
            self.prefs.folder.clone()
        };
        match build_smart_job(m, profile, &self.prefs, &default_root, self.thumb.clone()) {
            Ok(job) => {
                let target_folder = job.folder.clone();
                let name = job.name.clone();
                let bg = cx.background_executor().clone();
                // Validate and create the resolved folder off the UI thread; never silently
                // substitute the global folder when a custom destination is unavailable.
                cx.spawn_in(w, async move |this, cx| {
                    let check_path = target_folder.clone();
                    let res =
                        bg.spawn(async move {
                            clipx_platform::storage::ensure_writable_dir(&check_path)
                        })
                        .await;
                    let _ = this.update_in(cx, |s, w, cx| match res {
                        Ok(()) => {
                            s.send(Request::Add(Box::new(job)));
                            s.media = None;
                            s.exiting_media = None;
                            s.error.clear();
                            s.invalidate_storage();
                            s.show_notice(
                                i18n::t_args("download-added-msg", &[("title", name.into())]),
                                w,
                                cx,
                            );
                            s.page(Page::Downloads, w, cx);
                        }
                        Err(_) => {
                            s.show_notice(
                                i18n::t_args(
                                    "dl-dest-error-unavailable",
                                    &[("path", target_folder.display().to_string().into())],
                                ),
                                w,
                                cx,
                            );
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            Err(SmartJobFailure::DestinationError(msg)) => {
                self.show_notice(msg, w, cx);
                cx.notify();
            }
            Err(SmartJobFailure::Ambiguous { notice, media }) => {
                self.show_notice(notice, w, cx);
                let thumb = self.thumb.clone();
                let media = *media;
                cx.defer(move |cx| {
                    download_window::open_download_window(
                        media,
                        thumb,
                        download_window::WizardStep::Configure,
                        cx,
                    );
                });
            }
            Err(SmartJobFailure::Cancelled(reason)) => {
                self.media = None;
                self.exiting_media = None;
                self.show_notice(reason, w, cx);
                cx.notify();
            }
        }
    }
    fn receive(&mut self, e: Event, w: &mut Window, cx: &mut Context<Self>) {
        match e {
            Event::Job(j) => {
                if j.missing() && self.editing == Some(j.id) {
                    self.editing = None;
                }
                let newly_completed = j.state == State::Completed
                    && !self
                        .jobs
                        .iter()
                        .any(|old| old.id == j.id && old.state == State::Completed);
                if matches!(j.state, State::Failed | State::Completed | State::Cancelled)
                    && !self
                        .jobs
                        .iter()
                        .any(|old| old.id == j.id && old.state == j.state)
                {
                    if let Some(ref bid) = j.batch_id {
                        let bid = bid.clone();
                        let id = j.id;
                        let new_state = j.state;
                        let mut finished = true;
                        let (mut completed, mut failed, mut cancelled) = (0usize, 0usize, 0usize);
                        for existing in &self.jobs {
                            if existing.batch_id.as_deref() == Some(&bid) {
                                let st = if existing.id == id {
                                    new_state
                                } else {
                                    existing.state
                                };
                                match st {
                                    State::Completed => completed += 1,
                                    State::Failed => failed += 1,
                                    State::Cancelled => cancelled += 1,
                                    _ => finished = false,
                                }
                            }
                        }
                        if finished
                            && cx
                                .global_mut::<AppController>()
                                .notified_batches
                                .insert(bid)
                        {
                            let is_error = failed > 0 && completed == 0;
                            dispatch_native_notification(
                                &self.prefs,
                                w.is_window_active(),
                                is_error,
                                "download",
                                i18n::t("notif-batch-summary-title"),
                                i18n::t_args(
                                    "notif-batch-summary-body",
                                    &[
                                        ("completed", completed.into()),
                                        ("failed", failed.into()),
                                        ("cancelled", cancelled.into()),
                                    ],
                                ),
                                None,
                                None,
                            );
                        }
                    } else if matches!(j.state, State::Failed | State::Completed) {
                        dispatch_native_for_job(&j, &self.prefs, w.is_window_active());
                    }
                }
                let id = j.id;
                if let Some(old) = self.jobs.iter_mut().find(|x| x.id == id) {
                    let reset_progress = j.state == State::Queued && old.state != State::Queued;
                    if let Some(m) = self.meters.get(&id) {
                        m.update(cx, |m, cx| {
                            let prev = if reset_progress {
                                Progress::default()
                            } else {
                                m.model.progress
                            };
                            m.model = Self::meter_model(&j, prev, &self.prefs);
                            cx.notify();
                        });
                    } else {
                        let model = Self::meter_model(&j, Progress::default(), &self.prefs);
                        self.meters.insert(id, cx.new(|_| library::Meter { model }));
                    }
                    *old = *j
                } else {
                    self.jobs.insert(0, *j);
                    self.scroll.scroll_to_item(0, ScrollStrategy::Top);
                    let model = Self::meter_model(&self.jobs[0], Progress::default(), &self.prefs);
                    self.meters.insert(id, cx.new(|_| library::Meter { model }));
                }
                if newly_completed {
                    self.invalidate_storage();
                    self.record_recent_completion(w, cx);
                }
                self.mark_seen(cx);
                self.total.update(cx, |t, cx| {
                    t.0.remove(&id);
                    cx.notify()
                });
            }
            Event::Removed(id) => {
                self.jobs.retain(|x| x.id != id);
                self.selected.remove(&id);
                self.seen_history.remove(&id);
                self.meters.remove(&id);
                self.invalidate_storage();
                self.total.update(cx, |t, cx| {
                    t.0.remove(&id);
                    cx.notify()
                });
            }
            Event::Reordered(order) => {
                let mut by_id: HashMap<i64, Job> = self.jobs.drain(..).map(|j| (j.id, j)).collect();
                for id in order {
                    if let Some(j) = by_id.remove(&id) {
                        self.jobs.push(j);
                    }
                }
                self.jobs.extend(by_id.into_values());
            }
            // The worker publishes phase changes exclusively through Event::Job.
            Event::Processing(_) => return,
            Event::Progress(id, p) => {
                if !self
                    .jobs
                    .iter()
                    .any(|j| j.id == id && j.state == State::Downloading)
                {
                    return;
                }
                if let Some(m) = self.meters.get(&id) {
                    m.update(cx, |m, cx| {
                        m.model.progress = p;
                        cx.notify()
                    });
                }
                self.total.update(cx, |t, cx| {
                    t.0.insert(id, p.speed);
                    cx.notify()
                });
                return;
            }
            Event::Media(m) => {
                if !self.loading {
                    return;
                }
                self.loading = false;
                w.focus(&self.focus, cx);
                let mode = std::mem::replace(&mut self.inspect_mode, InspectMode::Unified);
                self.smart_url = None;
                let effective = match mode {
                    InspectMode::Smart => NewDownloadBehavior::Smart,
                    InspectMode::Manual => NewDownloadBehavior::Custom,
                    InspectMode::Unified => self.prefs.new_download_behavior,
                };
                match effective {
                    NewDownloadBehavior::Smart => {
                        self.start_smart_from_media(*m, w, cx);
                    }
                    _ => {
                        let media = *m;
                        cx.defer(move |cx| {
                            download_window::open_download_window(
                                media,
                                PathBuf::new(),
                                download_window::WizardStep::Configure,
                                cx,
                            );
                        });
                    }
                }
            }
            Event::PlaylistItem { .. }
            | Event::PlaylistFileDone { .. }
            | Event::PlaylistItemMoved { .. }
            | Event::PlaylistItemFailed(_)
            | Event::EntryImage { .. }
            | Event::BatchMedia { .. }
            | Event::BatchError { .. }
            | Event::BatchImage { .. }
            | Event::BatchInspectDone { .. } => {}
            Event::Image(url, path) => {
                if !path.as_os_str().is_empty() {
                    self.send(Request::SetThumbnail(url, path));
                }
            }
            Event::Error(e) => {
                let was_loading = self.loading;
                self.loading = false;
                self.inspect_mode = InspectMode::Manual;
                self.smart_url = None;
                self.notice = None;
                self.error = e;
                if was_loading {
                    w.focus(&self.focus, cx);
                }
            }
            Event::Versions(v) => self.versions = v,
            Event::Tools(t) => self.tools = t,
            Event::Maintenance { ok, message } => {
                self.maintenance_msg = Some((ok, message));
            }
            Event::Terminal(chunk) => {
                if self.loading {
                    let lower = chunk.line.to_ascii_lowercase();
                    let next_stage = if lower.contains("format") || lower.contains("info") {
                        2
                    } else if lower.contains("playlist") {
                        3
                    } else if lower.contains("downloading webpage")
                        || lower.contains("extracting")
                        || lower.contains("api json")
                    {
                        1
                    } else {
                        self.inspect_stage
                    };
                    if next_stage > self.inspect_stage {
                        self.inspect_stage = next_stage;
                    }
                }
                self.terminal
                    .push(chunk, self.prefs.terminal.scrollback_limit);
                if self.page == Page::Terminal {
                    if self.prefs.terminal.auto_scroll && !self.terminal_auto_paused {
                        let count = self.terminal.lines.len();
                        if count > 0 {
                            self.terminal_scroll
                                .scroll_to_item(count - 1, ScrollStrategy::Bottom);
                        }
                    } else {
                        self.terminal_unread = true;
                    }
                }
            }
            Event::Tray(TrayEvent::Show) => {
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
                w.activate_window()
            }
            Event::Tray(TrayEvent::SmartDownload) => {
                self.launch_from_clipboard(InspectMode::Smart, w, cx);
            }
            Event::Tray(TrayEvent::CustomDownload) => {
                self.launch_from_clipboard(InspectMode::Manual, w, cx);
            }
            Event::Tray(TrayEvent::SmartDownloadUrl(url)) => {
                self.page(Page::Downloads, w, cx);
                self.start_inspect_url(url, InspectMode::Smart, w, cx);
            }
            Event::Tray(TrayEvent::CustomDownloadUrl(url)) => {
                self.page(Page::Downloads, w, cx);
                self.start_inspect_url(url, InspectMode::Manual, w, cx);
            }
            Event::Tray(TrayEvent::Settings) => {
                settings_window::open_settings_window(cx);
            }
            Event::Tray(TrayEvent::Quit) => cx.quit(),
        }
        cx.notify()
    }
    fn start_inspect_url(
        &mut self,
        text: String,
        mode: InspectMode,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let norm = normalize_url(&text);
        // Prevent duplicate in-flight metadata lookups for the same normalized URL.
        if self.loading && normalize_url(&self.inspect_url) == norm {
            return;
        }
        if mode == InspectMode::Smart
            && (self.smart_url.as_deref() == Some(norm.as_str())
                || is_duplicate_active(&self.jobs, &text))
        {
            self.show_notice(i18n::t("notice-already-active"), w, cx);
            cx.notify();
            return;
        }
        self.error.clear();
        self.inspect_mode = mode;
        self.smart_url = (mode == InspectMode::Smart).then_some(norm);
        if let Some(media) = self.media.take() {
            self.exiting_media = Some(media);
        }
        self.loading = true;
        self.inspect_stage = 0;
        self.inspect_url = text.clone();
        if mode == InspectMode::Smart {
            self.notice = Some(format!(
                "{} · {}…",
                i18n::t("action-smart-download"),
                i18n::t("status-extracting")
            ));
        } else {
            self.notice = None;
        }
        self.send(Request::Inspect(text));
        w.focus(&self.inspect_focus, cx);
        cx.notify();
    }
    fn launch_from_clipboard(&mut self, mode: InspectMode, w: &mut Window, cx: &mut Context<Self>) {
        let Some(read) = clipboard::read(cx, false) else {
            return;
        };
        cx.spawn_in(w, async move |this, cx| {
            let Some(text) = read.await else { return };
            let text = text.trim().to_owned();
            let _ = this.update_in(cx, |s, w, cx| {
                if !text.is_empty() && clipx_downloader::valid(&text) {
                    s.start_inspect_url(text, mode, w, cx);
                    return;
                }
                let target_mode = match mode {
                    InspectMode::Manual => download_window::DownloadMode::Custom,
                    InspectMode::Smart | InspectMode::Unified => {
                        download_window::DownloadMode::Smart
                    }
                };
                download_window::open_unified_window(target_mode, None, false, cx);
            });
        })
        .detach();
    }
    fn paste_url_to_unified(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(read) = clipboard::read(cx, false) else {
            return;
        };
        cx.spawn_in(w, async move |this, cx| {
            let text = read
                .await
                .map(|t| t.trim().to_owned())
                .filter(|t| !t.is_empty());
            let _ = this.update(cx, |_, cx| {
                download_window::open_unified_window(
                    download_window::DownloadMode::Smart,
                    text,
                    false,
                    cx,
                );
            });
        })
        .detach();
    }
    fn smart_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.launch_from_clipboard(InspectMode::Smart, w, cx);
    }
    fn dismiss(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.editing.take().is_none() {
            if !self.error.is_empty() {
                self.error.clear()
            } else if self.notice.take().is_some() {
                // dismissed notice
            } else if self.loading || self.media.is_some() {
                self.loading = false;
                self.inspect_mode = InspectMode::Manual;
                self.smart_url = None;
                if let Some(media) = self.media.take() {
                    self.exiting_media = Some(media);
                }
                self.send(Request::Dismiss)
            } else if self.searching {
                self.searching = false
            } else {
                self.selected.clear();
                self.selection_anchor = None;
            }
        }
        w.focus(&self.focus, cx);
        cx.notify()
    }
    pub(crate) fn sync_placeholders(&self, w: &mut Window, cx: &mut Context<Self>) {
        let search_ph = self.page.search_placeholder();
        self.search
            .update(cx, |s, cx| s.set_placeholder(search_ph, w, cx));
        self.playlist_popover_search.update(cx, |s, cx| {
            s.set_placeholder(i18n::t("playlist-popover-search"), w, cx)
        });
        let file_ph = i18n::t("placeholder-filename");
        self.name
            .update(cx, |s, cx| s.set_placeholder(file_ph.clone(), w, cx));
        self.rename
            .update(cx, |s, cx| s.set_placeholder(file_ph, w, cx));
        self.proxy_input.update(cx, |s, cx| {
            s.set_placeholder(i18n::t("pref-proxy-placeholder"), w, cx)
        });
    }
    fn page(&mut self, p: Page, w: &mut Window, cx: &mut Context<Self>) {
        if p == Page::Settings {
            settings_window::open_settings_window(cx);
            return;
        }
        self.page = p;
        self.selected.clear();
        self.selection_anchor = None;
        self.searching = false;
        self.filter.reset();
        self.editing = None;
        self.sync_placeholders(w, cx);
        self.mark_seen(cx);
        w.focus(&self.focus, cx);
        cx.notify()
    }
    fn new_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        match self.prefs.new_download_behavior {
            NewDownloadBehavior::Ask => {
                download_window::open_unified_window(
                    download_window::DownloadMode::Smart,
                    None,
                    false,
                    cx,
                );
            }
            NewDownloadBehavior::Smart => {
                self.smart_download(w, cx);
            }
            NewDownloadBehavior::Custom => {
                download_window::open_unified_window(
                    download_window::DownloadMode::Custom,
                    None,
                    true,
                    cx,
                );
            }
            NewDownloadBehavior::Batch => {
                download_window::open_unified_window(
                    download_window::DownloadMode::Batch,
                    None,
                    true,
                    cx,
                );
            }
        }
    }
    fn search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Settings {
            self.page = Page::Downloads
        }
        self.selected.clear();
        self.searching = true;
        focus(&self.search, w, cx);
        cx.notify()
    }
}

impl Screen {
    pub(crate) fn sync_tool_monitor(&self, cx: &App) {
        if !cx.has_global::<AppController>() {
            return;
        }
        let mut targets =
            Vec::with_capacity(self.converter.jobs.len() + self.compressor.jobs.len());
        for j in &self.converter.jobs {
            targets.push(clipx_downloader::monitor::Target::for_path(
                j.id,
                j.source.path.clone(),
            ));
        }
        for j in &self.compressor.jobs {
            targets.push(clipx_downloader::monitor::Target::for_path(
                -j.id,
                j.source.path.clone(),
            ));
        }
        cx.global::<AppController>()
            .tool_watch_tx
            .send_replace(targets);
    }

    fn split_button(&self, small: bool, p: Palette, cx: &Context<Self>) -> AnyElement {
        let reduce = self.prefs.reduce;
        let weak_menu = cx.weak_entity();
        let weak_open = cx.weak_entity();
        let menu_open = self.new_menu_open;
        let build_menu =
            move |menu: gpui_component::menu::PopupMenu,
                  _: &mut Window,
                  _: &mut Context<gpui_component::menu::PopupMenu>| {
                let w_smart = weak_menu.clone();
                let batch_label = i18n::t("action-batch-download");
                menu.min_w(px(210.))
                    .item(
                        PopupMenuItem::new(i18n::t("action-smart-download"))
                            .icon(icon("zap").small())
                            .on_click(move |_, w, cx| {
                                let _ = w_smart.update(cx, |s, cx| s.smart_download(w, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(i18n::t("action-custom-download"))
                            .icon(icon("sliders-horizontal").small())
                            .on_click(move |_, _, cx| {
                                download_window::open_unified_window(
                                    download_window::DownloadMode::Custom,
                                    None,
                                    false,
                                    cx,
                                );
                            }),
                    )
                    .item(
                        PopupMenuItem::new(batch_label.clone())
                            .icon(icon("layers").small())
                            .on_click(move |_, _, cx| {
                                download_window::open_unified_window(
                                    download_window::DownloadMode::Batch,
                                    None,
                                    false,
                                    cx,
                                );
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(i18n::t("profile-window-title"))
                            .icon(icon("bookmark").small())
                            .on_click(|_, _, cx| {
                                profiles_window::open_profiles_window(cx);
                            }),
                    )
            };
        if small {
            let compact_main = div()
                .id("new-main-compact")
                .size(px(36.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(if self.pressed_new_main {
                    p.accent_pressed
                } else if self.hovered_new_main {
                    p.accent_hover
                } else {
                    p.accent
                })
                .text_color(p.ink)
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus(|d| d.border_1().border_color(p.text))
                .tooltip(|w, cx| {
                    crate::widgets::ClipxTooltip::with_action(
                        i18n::t("dl-new-download-tip"),
                        std::rc::Rc::new(Box::new(NewDownload)),
                        Some("ClipX".into()),
                    )
                    .build(w, cx)
                })
                .on_hover(cx.listener(|s, hovered: &bool, _, cx| {
                    s.hovered_new_main = *hovered;
                    cx.notify()
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_main = true;
                        cx.notify()
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_main = false;
                        cx.notify()
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_main = false;
                        cx.notify()
                    }),
                )
                .on_click(cx.listener(|s, _, w, cx| s.new_download(w, cx)))
                .on_key_down(cx.listener(|s, ev: &KeyDownEvent, w, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        s.new_download(w, cx);
                    }
                }))
                .child(icon("plus").small());

            let compact_chevron = MenuTrigger::new(
                div()
                    .id("new-chevron-compact")
                    .w(px(36.))
                    .h(px(22.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .focus(|d| d.border_1().border_color(p.accent))
                    .text_color(if menu_open || self.hovered_new_chevron {
                        p.text
                    } else {
                        p.dim
                    })
                    .bg(if menu_open || self.pressed_new_chevron {
                        p.selected
                    } else if self.hovered_new_chevron {
                        p.hover
                    } else {
                        gpui::transparent_black()
                    })
                    .when(!menu_open, |d| {
                        d.tooltip(|w, cx| {
                            crate::widgets::ClipxTooltip::new(i18n::t("action-new-download"))
                                .build(w, cx)
                        })
                    })
                    .on_hover(cx.listener(|s, hovered: &bool, _, cx| {
                        s.hovered_new_chevron = *hovered;
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_chevron = true;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_chevron = false;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_chevron = false;
                            cx.notify();
                        }),
                    )
                    .child(icon("chevron-down").xsmall().with_spring(
                        "new-chevron-compact-rot",
                        section_spring(if menu_open { std::f32::consts::PI } else { 0. }, reduce),
                        |i, rad| i.rotate(Radians(rad)),
                    )),
            )
            .dropdown_menu_with_anchor(Anchor::TopLeft, build_menu)
            .on_open_change(move |open, _, cx| {
                let _ = weak_open.update(cx, |s, cx| {
                    s.new_menu_open = *open;
                    s.pressed_new_chevron = false;
                    cx.notify();
                });
            });

            return col()
                .w_full()
                .items_center()
                .gap(px(4.))
                .child(compact_main)
                .child(compact_chevron)
                .into_any_element();
        }

        let chevron = MenuTrigger::new(
            div()
                .id("new-chevron")
                .w(px(36.))
                .h(px(36.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded_r(px(18.))
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus(|d| d.border_1().border_color(p.text))
                .bg(if menu_open || self.pressed_new_chevron {
                    p.accent_pressed
                } else if self.hovered_new_chevron {
                    p.accent_hover
                } else {
                    gpui::transparent_black()
                })
                .when(!menu_open, |d| {
                    d.tooltip(|w, cx| {
                        crate::widgets::ClipxTooltip::new(i18n::t("action-new-download"))
                            .build(w, cx)
                    })
                })
                .on_hover(cx.listener(|s, hovered: &bool, _, cx| {
                    s.hovered_new_chevron = *hovered;
                    cx.notify();
                }))
                // Do not stop propagation here: BasePopover wraps MenuTrigger and handles
                // toggle_open + stop_propagation on its own on_mouse_down handler.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_chevron = true;
                        cx.notify();
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_chevron = false;
                        cx.notify();
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_chevron = false;
                        cx.notify();
                    }),
                )
                .child(icon("chevron-down").xsmall().with_spring(
                    "new-chevron-rot",
                    section_spring(if menu_open { std::f32::consts::PI } else { 0. }, reduce),
                    |i, rad| i.rotate(Radians(rad)),
                )),
        )
        .dropdown_menu_with_anchor(Anchor::TopLeft, build_menu)
        .on_open_change(move |open, _, cx| {
            let _ = weak_open.update(cx, |s, cx| {
                s.new_menu_open = *open;
                s.pressed_new_chevron = false;
                cx.notify();
            });
        });

        row()
            .w_full()
            .h(px(36.))
            .gap_0()
            .rounded(px(18.))
            .overflow_hidden()
            .bg(p.accent)
            .text_color(p.ink)
            .child(
                row()
                    .id("new-main")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pl_3()
                    .pr_2()
                    .gap(px(8.))
                    .justify_center()
                    .rounded_l(px(18.))
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .focus(|d| d.border_1().border_color(p.text))
                    .bg(if self.pressed_new_main {
                        p.accent_pressed
                    } else if self.hovered_new_main {
                        p.accent_hover
                    } else {
                        gpui::transparent_black()
                    })
                    .tooltip(|w, cx| {
                        crate::widgets::ClipxTooltip::with_action(
                            i18n::t("dl-new-download-tip"),
                            std::rc::Rc::new(Box::new(NewDownload)),
                            Some("ClipX".into()),
                        )
                        .build(w, cx)
                    })
                    .on_hover(cx.listener(|s, hovered: &bool, _, cx| {
                        s.hovered_new_main = *hovered;
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_main = true;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_main = false;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_main = false;
                            cx.notify();
                        }),
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.new_download(w, cx)))
                    .on_key_down(cx.listener(|s, ev: &KeyDownEvent, w, cx| {
                        if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                            s.new_download(w, cx);
                        }
                    }))
                    .child(icon("plus").small().flex_shrink_0())
                    .child(
                        div()
                            .truncate()
                            .whitespace_nowrap()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(i18n::t("action-new-download")),
                    ),
            )
            .child(
                div()
                    .w(px(1.))
                    .h(px(20.))
                    .flex_shrink_0()
                    .bg(p.ink.opacity(0.22)),
            )
            .child(chevron)
            .into_any_element()
    }
    fn nav_item(
        &self,
        target: Page,
        small: bool,
        interactive: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let label = target.label();
        let glyph = target.icon();
        let selected = target == self.page;
        let count = self.badge_count(target);
        let badge_text = format_badge(count);
        let reduce = self.prefs.reduce;

        let item = row()
            .id(("nav-item", target.index()))
            .h(px(40.))
            .w_full()
            .relative()
            .when(interactive, |d| {
                d.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .focus(|d| d.border_1().border_color(p.accent))
            })
            .px(px(if small { 0. } else { 10. }))
            .gap(px(if small { 0. } else { 10. }))
            .rounded(px(5.))
            .text_color(if selected || self.hovered_nav == Some(target) {
                p.text
            } else {
                p.dim
            })
            .when(interactive, |d| {
                d.on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                    if *hovered {
                        s.hovered_nav = Some(target)
                    } else if s.hovered_nav == Some(target) {
                        s.hovered_nav = None
                    }
                    cx.notify()
                }))
                .active(|d| d.bg(p.selected))
                .on_click(cx.listener(move |s, _, w, cx| s.page(target, w, cx)))
                .on_key_down(cx.listener(move |s, ev: &KeyDownEvent, w, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        s.page(target, w, cx);
                    }
                }))
            })
            .child(icon(glyph).flex_shrink_0())
            .when(selected, |d| d.child(selection_indicator(p)))
            .when_else(
                small,
                |d| {
                    d.justify_center()
                        .tooltip(crate::widgets::tooltip(label.clone()))
                        .when_some(badge_text.clone(), |d, text| {
                            let is_completed = target == Page::Completed;
                            let single = text.len() == 1 && !is_completed;
                            let target_vis = if is_completed {
                                if self.completed_badge_visible {
                                    1.0
                                } else {
                                    0.0
                                }
                            } else {
                                1.0
                            };
                            d.child(
                                row()
                                    .gap(px(2.))
                                    .absolute()
                                    .top(px(2.))
                                    .right(px(2.))
                                    .h(px(16.))
                                    .min_w(px(16.))
                                    .px(px(if single { 0. } else { 4. }))
                                    .rounded_full()
                                    .justify_center()
                                    .bg(p.badge_bg)
                                    .border_1()
                                    .border_color(p.rail)
                                    .font_family(mono_font(cx))
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.badge_text)
                                    .child(text)
                                    .when(is_completed, |b| b.child(icon("check").size(px(9.))))
                                    .with_spring(
                                        ("badge-compact-vis", target.index()),
                                        section_spring(target_vis, reduce),
                                        |b, t| b.opacity(t.clamp(0., 1.)),
                                    ),
                            )
                        })
                },
                |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .whitespace_nowrap()
                            .child(label.clone()),
                    )
                    .when_some(badge_text.clone(), |d, text| {
                        let is_completed = target == Page::Completed;
                        let single = text.len() == 1 && !is_completed;
                        let target_vis = if is_completed {
                            if self.completed_badge_visible {
                                1.0
                            } else {
                                0.0
                            }
                        } else {
                            1.0
                        };
                        let max_w = if is_completed { 52. } else { 40. };
                        d.child(
                            div()
                                .flex_shrink_0()
                                .overflow_hidden()
                                .child(
                                    row()
                                        .gap(px(3.))
                                        .h(px(20.))
                                        .min_w(px(20.))
                                        .px(px(if single { 0. } else { 6. }))
                                        .rounded_full()
                                        .justify_center()
                                        .bg(p.badge_bg)
                                        .font_family(mono_font(cx))
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.badge_text)
                                        .child(text)
                                        .when(is_completed, |b| {
                                            b.child(icon("check").size(px(11.)).flex_shrink_0())
                                        }),
                                )
                                .with_spring(
                                    ("badge-in", target.index()),
                                    section_spring(target_vis, reduce),
                                    move |b, t| {
                                        let t = t.clamp(0., 1.);
                                        b.opacity(t).max_w(px(max_w * t))
                                    },
                                ),
                        )
                    })
                },
            )
            .with_spring(
                ("nav-hover", target.index()),
                spring(
                    if selected || self.hovered_nav == Some(target) {
                        1.
                    } else {
                        0.
                    },
                    reduce,
                ),
                move |d, t| {
                    d.bg(if selected {
                        p.selected
                    } else {
                        p.hover.opacity(t.clamp(0., 1.))
                    })
                },
            );
        item.into_any_element()
    }
    fn nav_section(
        &self,
        id: usize,
        title: impl Into<SharedString>,
        pages: &[Page],
        expanded: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let title: SharedString = title.into();
        let reduce = self.prefs.reduce;
        let hovered = self.hovered_section == Some(id);
        let full_height = pages.len() as f32 * 40. + pages.len().saturating_sub(1) as f32 * 3.;

        let header = row()
            .id(("section-header", id))
            .w_full()
            .flex_shrink_0()
            .h(px(28.))
            .px(px(10.))
            .mb(px(2.))
            .rounded(px(5.))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .focus(|d| d.border_1().border_color(p.accent))
            .bg(if hovered {
                p.hover
            } else {
                gpui::transparent_black()
            })
            .text_color(if hovered { p.text } else { p.dim })
            .on_hover(cx.listener(move |s, is_hovered: &bool, _, cx| {
                if *is_hovered {
                    s.hovered_section = Some(id);
                } else if s.hovered_section == Some(id) {
                    s.hovered_section = None;
                }
                cx.notify();
            }))
            .on_click(cx.listener(move |s, _, _, cx| s.toggle_section(id, cx)))
            .on_key_down(cx.listener(move |s, ev: &KeyDownEvent, _, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    s.toggle_section(id, cx);
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .truncate()
                    .whitespace_nowrap()
                    .font_family(secondary_font(cx))
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(icon("chevron-down").xsmall().flex_shrink_0().with_spring(
                ("section-chevron", id),
                section_spring(
                    if expanded {
                        0.
                    } else {
                        -std::f32::consts::FRAC_PI_2
                    },
                    reduce,
                ),
                |i, rad| i.rotate(Radians(rad)),
            ));

        let items: Vec<AnyElement> = pages
            .iter()
            .map(|&pg| self.nav_item(pg, false, expanded, p, cx))
            .collect();

        let body = div()
            .w_full()
            .flex_shrink_0()
            .overflow_hidden()
            .relative()
            .child(col().gap(px(3.)).children(items))
            .when(!expanded, |d| {
                d.child(div().absolute().size_full().block_mouse_except_scroll())
            })
            .with_spring(
                ("section-body", id),
                section_spring(if expanded { 1. } else { 0. }, reduce),
                move |d, t| {
                    let t = t.clamp(0., 1.);
                    d.h(px(full_height * t)).opacity(t).mt(px(-5. * (1. - t)))
                },
            );

        col()
            .w_full()
            .flex_shrink_0()
            .pt_3()
            .child(header)
            .child(body)
            .into_any_element()
    }
    fn sidebar(&self, small: bool, p: Palette, radii: Corners<Pixels>, cx: &Context<Self>) -> Div {
        let tools_pages: Vec<Page> = Page::TOOLS
            .iter()
            .copied()
            .filter(|&pg| match pg {
                Page::Converter => self.prefs.converter.enabled,
                _ => true,
            })
            .collect();
        let has_tools = !tools_pages.is_empty();
        let scroll_content = if small {
            col()
                .w_full()
                .px(px(10.))
                .pb_2()
                .gap(px(3.))
                .children(
                    Page::LIBRARY
                        .iter()
                        .map(|&pg| self.nav_item(pg, true, true, p, cx)),
                )
                .when(has_tools, |d| {
                    d.child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.line))
                        .children(
                            tools_pages
                                .iter()
                                .map(|&pg| self.nav_item(pg, true, true, p, cx)),
                        )
                })
        } else {
            col()
                .w_full()
                .px(px(10.))
                .pb_2()
                .child(self.nav_section(
                    0,
                    i18n::t("nav-section-library").to_uppercase(),
                    &Page::LIBRARY,
                    self.prefs.library_expanded,
                    p,
                    cx,
                ))
                .when(has_tools, |d| {
                    d.child(self.nav_section(
                        1,
                        i18n::t("nav-section-tools").to_uppercase(),
                        &tools_pages,
                        self.prefs.tools_expanded,
                        p,
                        cx,
                    ))
                })
        };

        col()
            .flex_shrink_0()
            .h_full()
            .w(px(if small { RAIL_SMALL } else { RAIL_W }))
            .bg(p.rail)
            .when(!self.prefs.status_bar.show_bar, |d| {
                d.rounded_bl(radii.bottom_left)
            })
            .border_r_1()
            .border_color(p.line)
            // Fixed top region: New download Split Button
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(10.))
                    .pt_4()
                    .pb_2()
                    .child(self.split_button(small, p, cx)),
            )
            // Scrollable center region: LIBRARY & optional TOOLS
            .child(
                scroll_content
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .pb_3()
                    .overflow_y_scrollbar()
                    .id("sidebar-nav-scroll"),
            )
    }
    fn main_area(&self, main_w: f32, p: Palette, cx: &Context<Self>) -> Div {
        let weak = cx.weak_entity();
        let active_filter = self.filter.clone();
        let active_count = active_filter.active_count();
        let current_page = self.page;
        let is_listing_page = !matches!(
            current_page,
            Page::Settings | Page::Terminal | Page::Converter | Page::Compressor
        );
        let header_leading: Option<AnyElement> = None;
        let mut header_actions: Vec<AnyElement> = Vec::new();
        if self.page != Page::Settings {
            if self.searching {
                header_actions.push(
                    div()
                        .w(px(190.))
                        .flex_shrink_0()
                        .child(clipboard::input(
                            &self.search,
                            Input::new(&self.search).small(),
                        ))
                        .into_any_element(),
                );
                header_actions.push(
                    crate::widgets::with_tooltip(
                        "tip-dismiss-search",
                        i18n::t("tip-close-search"),
                        tool_plain("dismiss", "x")
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    )
                    .into_any_element(),
                );
            } else {
                header_actions.push(
                    crate::widgets::with_action_tooltip(
                        "tip-find",
                        i18n::t("tip-search"),
                        &Find,
                        Some("ClipX"),
                        tool_plain("find", "search")
                            .on_click(cx.listener(|s, _, w, cx| s.search(w, cx))),
                    )
                    .into_any_element(),
                );
            }
            if is_listing_page {
                // Collect context-relevant facets from the current page's jobs
                let page_jobs: Vec<&Job> = self
                    .jobs
                    .iter()
                    .filter(|j| self.matches_page(j, current_page))
                    .collect();
                let mut formats: Vec<String> = page_jobs
                    .iter()
                    .filter_map(|j| j.effective_extension())
                    .map(|e| e.to_uppercase())
                    .collect();
                formats.sort();
                formats.dedup();
                let mut platforms: Vec<String> =
                    page_jobs.iter().filter_map(|j| j.platform_name()).collect();
                platforms.sort();
                platforms.dedup();
                let mut resolutions: Vec<u32> = page_jobs
                    .iter()
                    .filter(|j| j.media_kind() != MediaKind::Audio)
                    .filter_map(|j| {
                        j.meta
                            .height
                            .or_else(|| (j.format.height > 0).then_some(j.format.height))
                    })
                    .collect();
                resolutions.sort_unstable_by(|a, b| b.cmp(a));
                resolutions.dedup();

                let filter_open = self.open_filter_menu;
                let filters_active = !active_filter.is_default();
                let filter_cursor = self.filter_cursor;
                let filter_focus = self.filter_focus.clone();
                let filter_scroll = self.filter_scroll.clone();
                let weak_filter_open = cx.weak_entity();
                let weak_filter_content = weak.clone();
                let filter_variant = if filters_active {
                    gpui_component::button::ButtonCustomVariant::new(cx)
                        .color(p.accent.opacity(0.14))
                        .foreground(p.accent)
                        .hover(p.accent.opacity(0.22))
                        .hover_foreground(p.accent)
                        .active(p.accent.opacity(0.28))
                } else {
                    gpui_component::button::ButtonCustomVariant::new(cx)
                        .color(gpui::transparent_black())
                        .foreground(p.text)
                        .hover(p.hover)
                        .hover_foreground(p.text)
                        .active(p.selected)
                };
                let filter_trigger = Button::new("filter")
                    .custom(filter_variant)
                    .small()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if filters_active {
                        p.accent.opacity(0.28)
                    } else {
                        gpui::transparent_black()
                    })
                    .icon(icon(if active_count == 0 {
                        "list-filter"
                    } else {
                        "funnel"
                    }));
                let filter_popover = gpui_component::popover::Popover::new("filter-popover")
                    .appearance(false)
                    .anchor(Anchor::TopRight)
                    .offset(px(4.))
                    .overlay_closable(true)
                    .open(filter_open)
                    .track_focus(&filter_focus)
                    .on_open_change(move |open, w, cx| {
                        let _ = weak_filter_open.update(cx, |s, cx| {
                            s.open_filter_menu = *open;
                            s.filter_cursor = None;
                            if *open {
                                w.focus(&s.filter_focus, cx);
                            }
                            cx.notify();
                        });
                    })
                    .trigger(filter_trigger)
                    .content(move |pop_state, window, cx| {
                        let f = active_filter.clone();
                        let ft = FloatingTokens::from_palette(p);
                        let primary = primary_font(cx);
                        let secondary = secondary_font(cx);
                        let max_h =
                            filter_popover_max_height(f32::from(window.viewport_size().height));
                        let body_max_h = (max_h - FILTER_POPOVER_FOOTER_H).max(120.);
                        let can_reset = !f.is_default();

                        let mut entries: Vec<FilterEntry> = Vec::new();
                        // 1. Media type
                        entries.push(FilterEntry::Heading {
                            key: "filter-group-type",
                            first: true,
                        });
                        for (val, label, glyph) in [
                            (None, i18n::t("filter-all-types"), "layers"),
                            (Some(MediaTypeFilter::Video), i18n::t("nav-video"), "film"),
                            (Some(MediaTypeFilter::Audio), i18n::t("nav-audio"), "music"),
                            (
                                Some(MediaTypeFilter::Playlist),
                                i18n::t("nav-playlists"),
                                "list-video",
                            ),
                            (Some(MediaTypeFilter::Other), i18n::t("nav-other"), "file"),
                        ] {
                            entries.push(FilterEntry::Option {
                                label,
                                glyph,
                                checked: f.kind == val,
                                action: FilterAction::Kind(val),
                            });
                        }

                        // 2. File format (when multiple formats exist or filter active)
                        if formats.len() > 1 || f.format.is_some() {
                            entries.push(FilterEntry::Separator);
                            entries.push(FilterEntry::Heading {
                                key: "filter-group-format",
                                first: false,
                            });
                            entries.push(FilterEntry::Option {
                                label: i18n::t("filter-all-formats"),
                                glyph: "file",
                                checked: f.format.is_none(),
                                action: FilterAction::Format(None),
                            });
                            for fmt in &formats {
                                let val = fmt.to_ascii_lowercase();
                                let checked = f.format.as_deref() == Some(val.as_str());
                                entries.push(FilterEntry::Option {
                                    label: fmt.clone(),
                                    glyph: "file",
                                    checked,
                                    action: FilterAction::Format(Some(val)),
                                });
                            }
                        }

                        // 3. Download state (relevant subset per tab)
                        let states = filter_states_for_page(current_page);
                        if !states.is_empty() {
                            entries.push(FilterEntry::Separator);
                            entries.push(FilterEntry::Heading {
                                key: "filter-group-state",
                                first: false,
                            });
                            entries.push(FilterEntry::Option {
                                label: i18n::t("filter-all-states"),
                                glyph: "list-filter",
                                checked: f.state.is_none(),
                                action: FilterAction::State(None),
                            });
                            for &st in states {
                                entries.push(FilterEntry::Option {
                                    label: state_label(st),
                                    glyph: filter_state_icon(st),
                                    checked: f.state == Some(st),
                                    action: FilterAction::State(Some(st)),
                                });
                            }
                        }

                        // 4. Source platform (dynamic)
                        if platforms.len() > 1 || f.platform.is_some() {
                            entries.push(FilterEntry::Separator);
                            entries.push(FilterEntry::Heading {
                                key: "filter-group-platform",
                                first: false,
                            });
                            entries.push(FilterEntry::Option {
                                label: i18n::t("filter-all-platforms"),
                                glyph: "globe",
                                checked: f.platform.is_none(),
                                action: FilterAction::Platform(None),
                            });
                            for plat in &platforms {
                                let checked = f.platform.as_deref() == Some(plat.as_str());
                                entries.push(FilterEntry::Option {
                                    label: plat.clone(),
                                    glyph: "globe",
                                    checked,
                                    action: FilterAction::Platform(Some(plat.clone())),
                                });
                            }
                        }

                        // 5. Resolution (hidden when filtered to Audio unless set)
                        if f.kind != Some(MediaTypeFilter::Audio)
                            && (resolutions.len() > 1 || f.resolution.is_some())
                        {
                            entries.push(FilterEntry::Separator);
                            entries.push(FilterEntry::Heading {
                                key: "filter-group-resolution",
                                first: false,
                            });
                            entries.push(FilterEntry::Option {
                                label: i18n::t("filter-all-resolutions"),
                                glyph: "film",
                                checked: f.resolution.is_none(),
                                action: FilterAction::Resolution(None),
                            });
                            for &h in &resolutions {
                                entries.push(FilterEntry::Option {
                                    label: format!("{h}p"),
                                    glyph: "film",
                                    checked: f.resolution == Some(h),
                                    action: FilterAction::Resolution(Some(h)),
                                });
                            }
                        }

                        // 6. History period filter (History page only)
                        if current_page == Page::History {
                            entries.push(FilterEntry::Separator);
                            entries.push(FilterEntry::Heading {
                                key: "filter-group-period",
                                first: false,
                            });
                            for (val, label) in [
                                (HistoryPeriod::All, i18n::t("history-period-all")),
                                (HistoryPeriod::Today, i18n::t("history-period-today")),
                                (
                                    HistoryPeriod::Yesterday,
                                    i18n::t("history-period-yesterday"),
                                ),
                                (HistoryPeriod::Last7Days, i18n::t("history-period-7d")),
                                (HistoryPeriod::Last30Days, i18n::t("history-period-30d")),
                                (HistoryPeriod::Earlier, i18n::t("history-period-earlier")),
                            ] {
                                entries.push(FilterEntry::Option {
                                    label,
                                    glyph: "rotate-ccw-clock",
                                    checked: f.period == val,
                                    action: FilterAction::Period(val),
                                });
                            }
                        }

                        // 7. Sort by & Direction
                        entries.push(FilterEntry::Separator);
                        entries.push(FilterEntry::Heading {
                            key: "filter-group-sort",
                            first: false,
                        });
                        for (key, label, glyph) in [
                            (
                                SortKey::Added,
                                i18n::t("filter-sort-added"),
                                "rotate-ccw-clock",
                            ),
                            (SortKey::Name, i18n::t("filter-sort-name"), "list-filter"),
                            (SortKey::Size, i18n::t("filter-sort-size"), "file"),
                            (SortKey::Duration, i18n::t("filter-sort-duration"), "clock"),
                        ] {
                            entries.push(FilterEntry::Option {
                                label,
                                glyph,
                                checked: f.sort == key,
                                action: FilterAction::Sort(key),
                            });
                        }
                        entries.push(FilterEntry::Separator);
                        for (asc, label, glyph) in [
                            (true, i18n::t("filter-order-asc"), "arrow-up"),
                            (false, i18n::t("filter-order-desc"), "arrow-down"),
                        ] {
                            entries.push(FilterEntry::Option {
                                label,
                                glyph,
                                checked: f.ascending == asc,
                                action: FilterAction::Ascending(asc),
                            });
                        }

                        let pop_entity = cx.entity();
                        let mut scroll_children: Vec<AnyElement> =
                            Vec::with_capacity(entries.len());
                        let mut opt_child_indices: Vec<usize> = Vec::new();
                        let mut scroll_actions: Vec<FilterAction> = Vec::new();

                        for entry in entries {
                            match entry {
                                FilterEntry::Heading { key, first } => {
                                    scroll_children.push(
                                        div()
                                            .w_full()
                                            .flex_shrink_0()
                                            .px(px(8.))
                                            .pt(px(if first { 2. } else { 5. }))
                                            .pb(px(1.))
                                            .font_family(secondary.clone())
                                            .text_size(px(10.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.dim)
                                            .child(i18n::t(key).to_uppercase())
                                            .into_any_element(),
                                    );
                                }
                                FilterEntry::Separator => {
                                    scroll_children.push(
                                        div()
                                            .w_full()
                                            .flex_shrink_0()
                                            .h(px(1.))
                                            .my(px(3.))
                                            .bg(ft.separator_color)
                                            .into_any_element(),
                                    );
                                }
                                FilterEntry::Option {
                                    label,
                                    glyph,
                                    checked,
                                    action,
                                } => {
                                    let opt_idx = scroll_actions.len();
                                    let child_idx = scroll_children.len();
                                    opt_child_indices.push(child_idx);
                                    scroll_actions.push(action.clone());
                                    let kb_active = filter_cursor == Some(opt_idx);
                                    let w_act = weak_filter_content.clone();
                                    let pop_close = pop_entity.clone();
                                    scroll_children.push(
                                        row()
                                            .id(("flt-opt", opt_idx))
                                            .w_full()
                                            .flex_shrink_0()
                                            .h(px(26.))
                                            .px(px(8.))
                                            .gap(px(8.))
                                            .items_center()
                                            .rounded(ft.item_radius)
                                            .cursor_pointer()
                                            .when(kb_active, |d| d.bg(ft.item_hover_bg))
                                            .hover(|d| d.bg(ft.item_hover_bg))
                                            .on_click(move |_, w, cx| {
                                                let act = action.clone();
                                                let _ = w_act.update(cx, |s, cx| {
                                                    s.apply_filter_action(act, cx);
                                                });
                                                pop_close.update(cx, |st, cx| st.dismiss(w, cx));
                                            })
                                            .child(
                                                icon(glyph)
                                                    .size(px(13.5))
                                                    .flex_shrink_0()
                                                    .text_color(if checked {
                                                        p.accent
                                                    } else {
                                                        p.dim
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .font_family(primary.clone())
                                                    .text_size(px(12.))
                                                    .font_weight(if checked {
                                                        FontWeight::MEDIUM
                                                    } else {
                                                        FontWeight::NORMAL
                                                    })
                                                    .text_color(if checked {
                                                        p.accent
                                                    } else {
                                                        p.text
                                                    })
                                                    .child(label),
                                            )
                                            .child(
                                                div()
                                                    .w(px(13.))
                                                    .h(px(13.))
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .when(checked, |d| {
                                                        d.child(
                                                            icon("check")
                                                                .size(px(13.))
                                                                .text_color(p.accent),
                                                        )
                                                    }),
                                            )
                                            .into_any_element(),
                                    );
                                }
                            }
                        }

                        let reset_opt_idx = scroll_actions.len();
                        let reset_kb_active = can_reset && filter_cursor == Some(reset_opt_idx);
                        let w_reset = weak_filter_content.clone();
                        let pop_reset = pop_entity.clone();
                        let reset_row = row()
                            .id("flt-reset")
                            .w_full()
                            .h(px(26.))
                            .px(px(8.))
                            .gap(px(8.))
                            .items_center()
                            .rounded(ft.item_radius)
                            .when(can_reset, |d| {
                                d.cursor_pointer()
                                    .when(reset_kb_active, |d| d.bg(ft.item_hover_bg))
                                    .hover(|d| d.bg(ft.item_hover_bg))
                                    .on_click(move |_, w, cx| {
                                        let _ = w_reset.update(cx, |s, cx| {
                                            s.apply_filter_action(FilterAction::Reset, cx);
                                        });
                                        pop_reset.update(cx, |st, cx| st.dismiss(w, cx));
                                    })
                            })
                            .child(
                                icon("rotate-ccw")
                                    .size(px(13.5))
                                    .flex_shrink_0()
                                    .text_color(if can_reset { p.dim } else { p.text_disabled }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(primary.clone())
                                    .text_size(px(12.))
                                    .text_color(if can_reset { p.text } else { p.text_disabled })
                                    .child(i18n::t("filter-reset")),
                            );

                        let total_kb = scroll_actions.len() + usize::from(can_reset);
                        let scroll_for_key = filter_scroll.clone();
                        let w_key = weak_filter_content.clone();
                        let pop_key = pop_entity.clone();
                        let focus_for_pop = filter_focus.clone();
                        let _ = pop_state;

                        col()
                            .id("filter-popover-surface")
                            .w(px(FILTER_POPOVER_W))
                            .max_h(px(max_h))
                            .rounded(ft.popup_radius)
                            .bg(ft.popup_bg)
                            .border_1()
                            .border_color(ft.popup_border)
                            .shadow(ft.popup_shadow)
                            .track_focus(&focus_for_pop)
                            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                                let key = ev.keystroke.key.as_str();
                                match key {
                                    "escape" => {
                                        cx.stop_propagation();
                                        pop_key.update(cx, |st, cx| st.dismiss(w, cx));
                                    }
                                    "down" if total_kb > 0 => {
                                        cx.stop_propagation();
                                        let next =
                                            filter_cursor.map(|c| (c + 1) % total_kb).unwrap_or(0);
                                        if let Some(&child_ix) = opt_child_indices.get(next) {
                                            scroll_for_key.scroll_to_item(child_ix);
                                        }
                                        let _ = w_key.update(cx, |s, cx| {
                                            s.filter_cursor = Some(next);
                                            cx.notify();
                                        });
                                    }
                                    "up" if total_kb > 0 => {
                                        cx.stop_propagation();
                                        let next = filter_cursor
                                            .map(|c| (c + total_kb - 1) % total_kb)
                                            .unwrap_or(total_kb - 1);
                                        if let Some(&child_ix) = opt_child_indices.get(next) {
                                            scroll_for_key.scroll_to_item(child_ix);
                                        }
                                        let _ = w_key.update(cx, |s, cx| {
                                            s.filter_cursor = Some(next);
                                            cx.notify();
                                        });
                                    }
                                    "home" if total_kb > 0 => {
                                        cx.stop_propagation();
                                        if let Some(&child_ix) = opt_child_indices.first() {
                                            scroll_for_key.scroll_to_item(child_ix);
                                        }
                                        let _ = w_key.update(cx, |s, cx| {
                                            s.filter_cursor = Some(0);
                                            cx.notify();
                                        });
                                    }
                                    "end" if total_kb > 0 => {
                                        cx.stop_propagation();
                                        let last = total_kb - 1;
                                        if let Some(&child_ix) = opt_child_indices.get(last) {
                                            scroll_for_key.scroll_to_item(child_ix);
                                        }
                                        let _ = w_key.update(cx, |s, cx| {
                                            s.filter_cursor = Some(last);
                                            cx.notify();
                                        });
                                    }
                                    "enter" | "space" => {
                                        if let Some(cur) = filter_cursor {
                                            let act =
                                                scroll_actions.get(cur).cloned().or_else(|| {
                                                    (can_reset && cur == reset_opt_idx)
                                                        .then_some(FilterAction::Reset)
                                                });
                                            if let Some(act) = act {
                                                cx.stop_propagation();
                                                let _ = w_key.update(cx, |s, cx| {
                                                    s.apply_filter_action(act, cx);
                                                });
                                                pop_key.update(cx, |st, cx| st.dismiss(w, cx));
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            })
                            .child(
                                // Scrollable area with completely invisible scrollbar (wheel, touchpad, keyboard).
                                col()
                                    .id("filter-popover-scroll")
                                    .w_full()
                                    .min_h_0()
                                    .max_h(px(body_max_h))
                                    .p(px(4.))
                                    .rounded_tl(ft.popup_radius)
                                    .rounded_tr(ft.popup_radius)
                                    .overflow_y_scroll()
                                    .track_scroll(&filter_scroll)
                                    .children(scroll_children),
                            )
                            .child(
                                // Pinned Reset filters footer stays visible regardless of scroll position.
                                div()
                                    .w_full()
                                    .flex_shrink_0()
                                    .p(px(4.))
                                    .rounded_bl(ft.popup_radius)
                                    .rounded_br(ft.popup_radius)
                                    .border_t_1()
                                    .border_color(ft.separator_color)
                                    .child(reset_row),
                            )
                    });

                let filter_btn = div()
                    .id("tip-filter")
                    .relative()
                    .flex_shrink_0()
                    .when(!filter_open, |d| {
                        d.tooltip(crate::widgets::tooltip(i18n::t("action-filter")))
                    })
                    .child(filter_popover)
                    .when(active_count > 0, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(2.))
                                .right(px(2.))
                                .size(px(7.))
                                .rounded_full()
                                .bg(p.accent),
                        )
                    });
                header_actions.push(filter_btn.into_any_element());
                if current_page == Page::History {
                    let has_history = !page_jobs.is_empty();
                    header_actions.push(
                        Button::new("clear-history")
                            .ghost()
                            .small()
                            .disabled(!has_history)
                            .icon(icon("eraser").small())
                            .label(i18n::t("history-clear-button"))
                            .on_click(cx.listener(|s, _, w, cx| s.clear_history_confirm(w, cx)))
                            .into_any_element(),
                    );
                }
            }
        }
        let header = page_header_with_leading(self.page.label(), header_leading, p, header_actions);
        let mut area = col().flex_1().min_h_0().w_full().overflow_hidden();
        if !self.error.is_empty() {
            area = area.child(
                row()
                    .px_5()
                    .pt_3()
                    .pb_2()
                    .flex_shrink_0()
                    .text_color(p.bad)
                    .child(div().flex_1().min_w_0().child(self.error.clone()))
                    .child(crate::widgets::with_tooltip(
                        "tip-error",
                        i18n::t("tip-dismiss"),
                        tool_plain("error", "x")
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    )),
            )
        }
        let wrap_page = |body: Div| {
            col()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .child(header)
                .child(body)
        };
        if self.page == Page::Settings {
            return wrap_page(area.child(self.settings(p, cx)));
        }
        if self.page == Page::Converter {
            return wrap_page(area.child(self.converter_view(main_w, p, cx)));
        }
        if self.page == Page::Compressor {
            return wrap_page(area.child(self.compressor_view(main_w, p, cx)));
        }
        if self.page == Page::Terminal {
            return wrap_page(area.child(self.terminal_view(p, cx)));
        }
        wrap_page(area.child(self.list(p, cx)))
    }
    fn dock_status_item(&mut self, slot: usize, dock: StatusDock, cx: &mut Context<Self>) {
        let target = match slot {
            0 => &mut self.prefs.status_bar.sidebar,
            1 => &mut self.prefs.status_bar.status,
            2 => &mut self.prefs.status_bar.speed,
            _ => &mut self.prefs.status_bar.settings,
        };
        if *target != dock {
            *target = dock;
            self.status_dock_seq = self.status_dock_seq.wrapping_add(1);
            self.save(cx);
        }
    }
    fn hide_status_item(&mut self, slot: usize, cx: &mut Context<Self>) {
        let visible = match slot {
            0 => &mut self.prefs.status_bar.show_sidebar,
            1 => &mut self.prefs.status_bar.show_status,
            2 => &mut self.prefs.status_bar.show_speed,
            _ => &mut self.prefs.status_bar.show_settings,
        };
        if *visible {
            *visible = false;
            self.status_dock_seq = self.status_dock_seq.wrapping_add(1);
            self.save(cx);
        }
    }
    fn metadata_overlay(
        &self,
        p: Palette,
        radii: Corners<Pixels>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let url = &self.inspect_url;
        let domain = clipx_downloader::url_host(url)
            .map(|h| h.trim_start_matches("www.").to_string())
            .unwrap_or_default();
        let platform_info = detect_platform(url);
        let platform_name = match platform_info {
            Some(info) => info.name.to_string(),
            None if !domain.is_empty() => domain.split('.').next().unwrap_or(&domain).to_string(),
            None => i18n::t("meta-media-fallback"),
        };
        let is_pl = is_playlist_url(url);
        let reduce = self.prefs.reduce;
        let current_stage = self.inspect_stage;

        let mut stages: Vec<&'static str> = vec![
            "meta-stage-platform",
            "meta-stage-metadata",
            "meta-stage-formats",
        ];
        if is_pl {
            stages.push("meta-stage-playlist");
        }
        stages.push("meta-stage-prepare");

        let progress_track = div()
            .w_full()
            .h(px(3.))
            .rounded_full()
            .overflow_hidden()
            .bg(p.line.opacity(0.6))
            .child(if !reduce {
                div()
                    .h_full()
                    .w(px(120.))
                    .rounded_full()
                    .bg(p.accent)
                    .with_animation(
                        "meta-indeterminate-bar",
                        Animation::new(Duration::from_millis(1400)).repeat(),
                        |el, t| el.ml(px(-120. + 480. * t)),
                    )
                    .into_any_element()
            } else {
                div()
                    .h_full()
                    .w_1_2()
                    .rounded_full()
                    .bg(p.accent)
                    .into_any_element()
            });

        let card = col()
            .w(px(380.))
            .max_w(px(420.))
            .p_5()
            .gap_4()
            .rounded(px(12.))
            .bg(p.rail)
            .border_1()
            .border_color(p.line)
            .shadow_lg()
            // Header: independent title + close button
            .child(
                row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(i18n::t("meta-dialog-title")),
                    )
                    .child(crate::widgets::with_tooltip(
                        "tip-close-inspect",
                        i18n::t("action-close"),
                        tool_plain("close-inspect", "x")
                            .xsmall()
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    )),
            )
            // Platform row: unboxed logo to the left of platform name, domain below
            .child(
                col()
                    .w_full()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        row()
                            .gap(px(8.))
                            .items_center()
                            .child(platform_logo_badge(
                                platform_info.map(|i| i.icon_path),
                                36.,
                                20.,
                                p,
                            ))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .truncate()
                                    .child(platform_name),
                            ),
                    )
                    .when(!domain.is_empty(), |d| {
                        d.child(caption(domain, p).text_size(px(11.5)))
                    }),
            )
            // Subtle horizontal divider (no outer container around stages)
            .child(div().w_full().h(px(1.)).bg(p.line.opacity(0.65)))
            // Stages list with dynamic icons
            .child(
                col()
                    .gap(px(8.))
                    .children(stages.into_iter().enumerate().map(|(ix, key)| {
                        let done = ix < current_stage;
                        let active = ix == current_stage;
                        let stage_icon: AnyElement = if done {
                            icon("check")
                                .size(px(13.))
                                .text_color(p.ok)
                                .into_any_element()
                        } else if active {
                            let ic = icon("loader-circle").size(px(13.)).text_color(p.accent);
                            if !reduce {
                                ic.with_animation(
                                    ("meta-stage-spin", ix),
                                    Animation::new(Duration::from_millis(900)).repeat(),
                                    |i, t| i.rotate(Radians(t * std::f32::consts::TAU)),
                                )
                                .into_any_element()
                            } else {
                                ic.into_any_element()
                            }
                        } else {
                            icon("circle")
                                .size(px(10.))
                                .text_color(p.dim.opacity(0.45))
                                .into_any_element()
                        };
                        row()
                            .gap(px(10.))
                            .items_center()
                            .child(
                                div()
                                    .size(px(14.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .child(stage_icon),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(if active {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if done || active {
                                        p.text
                                    } else {
                                        p.dim.opacity(0.7)
                                    })
                                    .child(i18n::t(key)),
                            )
                    })),
            )
            // Indeterminate progress bar
            .child(progress_track)
            // Cancel action with generous hitbox
            .child(
                row().justify_end().pt_1().child(
                    Button::new("cancel-inspect")
                        .outline()
                        .min_w(px(96.))
                        .h(px(32.))
                        .label(i18n::t("action-cancel"))
                        .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                ),
            );

        let card = if !reduce {
            card.with_animation(
                "meta-overlay-enter",
                Animation::new(Duration::from_millis(160)).with_easing(gpui::ease_out_quint()),
                |el, t| el.opacity(t).mt(px(8. * (1.0 - t))),
            )
            .into_any_element()
        } else {
            card.into_any_element()
        };

        div()
            .id("meta-modal-backdrop")
            .absolute()
            .inset_0()
            .size_full()
            .occlude()
            .track_focus(&self.inspect_focus)
            .key_context("ClipXInspectModal")
            .on_action(cx.listener(|s, _: &Dismiss, w, cx| s.dismiss(w, cx)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_move(|_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .bg(p.scrim)
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(card)
            .into_any_element()
    }
    fn status(&self, p: Palette, radii: Corners<Pixels>, cx: &Context<Self>) -> AnyElement {
        let status_label = if self.loading {
            if self.inspect_mode == InspectMode::Smart {
                "Smart download · Fetching metadata"
            } else {
                "Fetching metadata"
            }
        } else if self.jobs.iter().any(|j| j.state == State::Downloading) {
            "Downloading"
        } else if self.jobs.iter().any(|j| j.state == State::Processing) {
            "Processing"
        } else if !self.error.is_empty() || self.jobs.iter().any(|j| j.state == State::Failed) {
            let error = self.error.to_lowercase();
            if [
                "network is unreachable",
                "no route to host",
                "temporary failure in name resolution",
            ]
            .iter()
            .any(|msg| error.contains(msg))
            {
                "Offline"
            } else {
                "Error"
            }
        } else if self
            .jobs
            .iter()
            .any(|j| j.state == State::Paused || j.state == State::Interrupted)
        {
            "Paused"
        } else if self.versions.contains("Unavailable") {
            "Check tools in Settings"
        } else {
            "Ready"
        };
        let weak = cx.weak_entity();
        let wrap_dock = |slot: usize, current: StatusDock, content: AnyElement| -> AnyElement {
            let w1 = weak.clone();
            let w2 = weak.clone();
            let w3 = weak.clone();
            row()
                .id(("status-slot", slot))
                .gap(px(5.))
                .flex_shrink_0()
                .child(content)
                .context_menu(move |menu, _, _| {
                    let w1 = w1.clone();
                    let w2 = w2.clone();
                    let w3 = w3.clone();
                    menu.item(
                        PopupMenuItem::new(i18n::t("statusbar-dock-left"))
                            .checked(current == StatusDock::Left)
                            .on_click(move |_, _, cx| {
                                let _ = w1.update(cx, |s, cx| {
                                    s.dock_status_item(slot, StatusDock::Left, cx)
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(i18n::t("statusbar-dock-right"))
                            .checked(current == StatusDock::Right)
                            .on_click(move |_, _, cx| {
                                let _ = w2.update(cx, |s, cx| {
                                    s.dock_status_item(slot, StatusDock::Right, cx)
                                });
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(i18n::t("statusbar-hide")).on_click(move |_, _, cx| {
                            let _ = w3.update(cx, |s, cx| s.hide_status_item(slot, cx));
                        }),
                    )
                })
                .into_any_element()
        };

        let sidebar_el = wrap_dock(
            0,
            self.prefs.status_bar.sidebar,
            crate::widgets::with_action_tooltip(
                "tip-sb-sidebar",
                i18n::t(if self.collapsed {
                    "statusbar-expand-sidebar-tooltip"
                } else {
                    "statusbar-collapse-sidebar-tooltip"
                }),
                &ToggleSidebar,
                Some("ClipX"),
                Button::new("sidebar")
                    .ghost()
                    .size(px(24.))
                    .rounded(px(5.))
                    .icon(
                        icon(if self.collapsed {
                            "panel-left-open"
                        } else {
                            "panel-left-close"
                        })
                        .size(px(15.)),
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.toggle_sidebar(w, cx))),
            )
            .into_any_element(),
        );
        let status_icon = if self.loading && !self.prefs.reduce {
            icon("loader-circle")
                .size(px(15.))
                .with_animation(
                    "metadata-spin",
                    Animation::new(Duration::from_millis(900)).repeat(),
                    |i, t| i.rotate(Radians(t * std::f32::consts::TAU)),
                )
                .into_any_element()
        } else {
            icon(match status_label {
                "Fetching metadata" | "Smart download · Fetching metadata" => "loader-circle",
                "Downloading" => "download",
                "Processing" => "cog",
                "Paused" => "pause",
                "Offline" => "wifi-off",
                "Ready" => "circle-check",
                _ => "circle-alert",
            })
            .size(px(15.))
            .text_color(if status_label == "Error" {
                p.bad
            } else {
                p.dim
            })
            .into_any_element()
        };
        let status_text = match status_label {
            "Fetching metadata" | "Smart download · Fetching metadata" => {
                i18n::t("status-extracting")
            }
            "Downloading" => i18n::t("status-downloading"),
            "Processing" => i18n::t("status-processing"),
            "Paused" => i18n::t("status-paused"),
            "Ready" => i18n::t("status-ready"),
            other => other.to_string(),
        };
        let is_smart_active = status_label == "Smart download · Fetching metadata";
        let status_el = wrap_dock(
            1,
            self.prefs.status_bar.status,
            if is_smart_active {
                row()
                    .gap(px(6.))
                    .child(icon("zap").xsmall().text_color(p.accent))
                    .child(
                        div()
                            .text_size(px(SECONDARY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child(i18n::t("action-smart-download")),
                    )
                    .child(caption("·", p))
                    .child(caption(format!("{}…", i18n::t("status-extracting")), p))
                    .into_any_element()
            } else {
                row()
                    .gap(px(6.))
                    .child(status_icon)
                    .child(status_text)
                    .into_any_element()
            },
        );
        let speed_el = wrap_dock(
            2,
            self.prefs.status_bar.speed,
            row()
                .h(px(24.))
                .px(px(4.))
                .gap(px(5.))
                .items_center()
                .child(icon("arrow-down").size(px(14.)))
                .child(self.total.clone())
                .into_any_element(),
        );
        let layout = &self.prefs.status_bar;
        let mut left_items: Vec<AnyElement> = Vec::new();
        let mut right_items: Vec<AnyElement> = Vec::new();
        for (visible, dock, el) in [
            (
                layout.show_sidebar && !self.auto_collapsed,
                layout.sidebar,
                sidebar_el,
            ),
            (layout.show_status, layout.status, status_el),
            (layout.show_speed, layout.speed, speed_el),
        ] {
            if !visible {
                continue;
            }
            match dock {
                StatusDock::Left => left_items.push(el),
                StatusDock::Right => right_items.push(el),
            }
        }

        let w_hide_bar = weak.clone();
        let bar = row()
            .id("status-bar-root")
            .h(px(30.))
            .px_2()
            .gap_2()
            .items_center()
            .border_t_1()
            .border_color(p.line)
            .bg(p.rail)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .font_family(primary_font(cx))
            .text_size(px(SECONDARY))
            .text_color(p.dim)
            .flex_shrink_0()
            .overflow_hidden()
            .child(row().gap_2().min_w_0().children(left_items))
            .child(div().flex_1().min_w(px(8.)))
            .child(row().gap_2().flex_shrink_0().children(right_items))
            .context_menu(move |menu, _, _| {
                let w = w_hide_bar.clone();
                menu.item(
                    PopupMenuItem::new(i18n::t("statusbar-hide-bar"))
                        .icon(icon("eye-off").small())
                        .on_click(move |_, _, cx| {
                            let _ = w.update(cx, |s, cx| {
                                s.prefs.status_bar.show_bar = false;
                                s.save(cx);
                            });
                        }),
                )
            });

        if self.prefs.reduce || self.status_dock_seq == 0 {
            bar.into_any_element()
        } else {
            bar.with_animation(
                ("status-dock", self.status_dock_seq),
                Animation::new(Duration::from_millis(160)).with_easing(gpui::ease_in_out),
                |d, t| d.opacity(0.7 + t * 0.3),
            )
            .into_any_element()
        }
    }
}
impl Render for Screen {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let radii = window_frame_radii(w, cx);
        let auto_collapsed = w.viewport_size().width < px(SIDEBAR_AUTO_COLLAPSE_PX);
        self.auto_collapsed = auto_collapsed;
        let small = self.collapsed || auto_collapsed;
        let editing = [
            &self.name,
            &self.rename,
            &self.search,
            &self.accent_input,
            &self.speed_limit_input,
            &self.proxy_input,
        ]
        .iter()
        .any(|f| f.read(cx).focus_handle(cx).is_focused(w));
        let list_focused = self.focus.is_focused(w);
        let update_modal_open = cx.try_global::<AppController>().is_some_and(|c| {
            #[cfg(debug_assertions)]
            {
                c.update_dialog_open || c.update_preview_open
            }
            #[cfg(not(debug_assertions))]
            {
                c.update_dialog_open
            }
        });
        let modal_open = self.loading || update_modal_open;
        let can_open_with_enter = list_focused
            && !editing
            && !modal_open
            && self.editing.is_none()
            && !self.new_menu_open
            && !w.has_active_dialog(cx)
            && self.page != Page::Settings
            && self.prefs.open_on_enter;
        let can_show_props = !editing
            && !modal_open
            && self.editing.is_none()
            && !w.has_active_dialog(cx)
            && self.page != Page::Settings;
        let rail = self.sidebar(small, p, radii, cx);
        let rail = rail
            .with_spring(
                "rail-width",
                spring(if small { RAIL_SMALL } else { RAIL_W }, self.prefs.reduce),
                |d, width| d.w(px(width.clamp(RAIL_SMALL, RAIL_W))).overflow_hidden(),
            )
            .into_any_element();
        let rail_w = if small { RAIL_SMALL } else { RAIL_W };
        let main_w = (f32::from(w.viewport_size().width) - rail_w).max(280.);
        let main = self.main_area(main_w, p, cx);
        let main = if self.prefs.reduce {
            main.into_any_element()
        } else {
            main.with_animation(
                ("page", self.page.index()),
                Animation::new(Duration::from_millis(185)).with_easing(gpui::ease_in_out),
                |d, t| d.opacity(0.65 + t * 0.35),
            )
            .into_any_element()
        };
        with_windows_window_frame(col(), w, p)
            .size_full()
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .overflow_hidden()
            .font_family(primary_font(cx))
            .text_size(px(BODY))
            .bg(p.bg)
            .text_color(p.text)
            .track_focus(&self.focus)
            .key_context("ClipX")
            .on_action(cx.listener(|s, _: &Dismiss, w, cx| s.dismiss(w, cx)))
            .when(!modal_open, |d| {
                d.on_action(cx.listener(|s, _: &NewDownload, w, cx| s.new_download(w, cx)))
                    .on_action(cx.listener(|s, _: &ToggleSidebar, w, cx| s.toggle_sidebar(w, cx)))
                    .on_action(cx.listener(|s, _: &Find, w, cx| s.search(w, cx)))
                    .on_action(cx.listener(|_, _: &Preferences, _, cx| {
                        settings_window::open_settings_window(cx)
                    }))
                    .on_action(cx.listener(|s, _: &NextPage, w, cx| {
                        let next = s.page.next_visible_tools(
                            s.prefs.converter.enabled,
                            s.prefs.terminal.enabled,
                        );
                        s.page(next, w, cx)
                    }))
                    .on_action(cx.listener(|s, _: &PreviousPage, w, cx| {
                        let prev = s.page.prev_visible_tools(
                            s.prefs.converter.enabled,
                            s.prefs.terminal.enabled,
                        );
                        s.page(prev, w, cx)
                    }))
            })
            .when(!editing && !modal_open, |d| {
                d.on_action(cx.listener(|s, _: &Rename, w, cx| s.edit(w, cx)))
                    .on_action(cx.listener(|s, _: &Remove, w, cx| s.remove(w, cx)))
                    .on_action(cx.listener(|s, _: &CopyUrl, w, cx| {
                        if s.page == Page::Terminal {
                            s.copy_terminal_output(w, cx);
                        } else {
                            s.copy(cx);
                        }
                    }))
                    .on_action(cx.listener(|s, _: &SelectAllJobs, _, cx| {
                        if s.page == Page::Terminal {
                            s.select_all_terminal(cx);
                        } else {
                            let vis = s.visible(cx);
                            s.selection_anchor = vis.first().map(|&i| s.jobs[i].id);
                            s.selected = vis.iter().map(|&i| s.jobs[i].id).collect();
                            cx.notify()
                        }
                    }))
                    .on_action(cx.listener(|s, _: &NextJob, _, cx| s.navigate(true, cx)))
                    .on_action(cx.listener(|s, _: &PreviousJob, _, cx| s.navigate(false, cx)))
            })
            .when(can_open_with_enter, |d| {
                d.on_action(cx.listener(|s, _: &OpenSelected, w, cx| {
                    if s.selected.len() == 1
                        && let Some(&id) = s.selected.iter().next()
                    {
                        s.open_completed_job(id, w, cx);
                    }
                }))
            })
            .when(can_show_props, |d| {
                d.on_action(cx.listener(|s, _: &ShowProperties, w, cx| {
                    if s.selected.len() == 1
                        && let Some(&id) = s.selected.iter().next()
                    {
                        s.show_properties(id, w, cx);
                    }
                }))
                .on_action(cx.listener(|_, _: &ShowWindowMenu, _, _| {
                    clipx_platform::show_native_window_menu_at_cursor();
                }))
            })
            .when(
                !cfg!(target_os = "linux")
                    || matches!(w.window_decorations(), Decorations::Client { .. }),
                |d| {
                    d.child(title_with_actions(w, p, radii, |_, cx| {
                        settings_window::open_settings_window(cx)
                    }))
                },
            )
            .relative()
            .child(div().flex().flex_1().min_h_0().child(rail).child(main))
            .when(self.prefs.status_bar.show_bar, |d| {
                d.child(self.status(p, radii, cx))
            })
            .when(self.loading, |d| {
                d.child(self.metadata_overlay(p, radii, cx))
            })
            .when(update_modal_open, |d| {
                d.child(self.update_dialog_overlay(p, radii, cx))
            })
            .when_some(
                theme_reveal::overlay(
                    theme_reveal::RevealWindowKind::Main {
                        sidebar_w: if small { RAIL_SMALL } else { RAIL_W },
                    },
                    cx,
                ),
                |d, el| d.child(el),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn badge_formatting_handles_zero_and_overflow() {
        assert_eq!(format_badge(0), None);
        assert_eq!(format_badge(1), Some("1".into()));
        assert_eq!(format_badge(9), Some("9".into()));
        assert_eq!(format_badge(99), Some("99".into()));
        assert_eq!(format_badge(100), Some("99+".into()));
        assert_eq!(format_badge(420), Some("99+".into()));
    }

    #[::core::prelude::v1::test]
    fn badge_counts_reflect_real_job_states_and_seen_sets() {
        let jobs = vec![
            Job {
                id: 1,
                state: State::Downloading,
                output: "mp4".into(),
                format: Format {
                    ext: "mp4".into(),
                    height: 1080,
                    ..Default::default()
                },
                ..Default::default()
            },
            Job {
                id: 2,
                state: State::Processing,
                playlist: true,
                output: "mp3".into(),
                format: Format {
                    ext: "m4a".into(),
                    audio: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            Job {
                id: 3,
                state: State::Queued,
                output: "mp4".into(),
                ..Default::default()
            },
            Job {
                id: 4,
                state: State::Completed,
                output: "mp4".into(),
                ..Default::default()
            },
            Job {
                id: 5,
                state: State::Failed,
                output: "zip".into(),
                ..Default::default()
            },
            Job {
                id: 6,
                state: State::Cancelled,
                output: "mp4".into(),
                ..Default::default()
            },
        ];

        let mut seen_history = HashSet::new();

        // Downloads counts active (Downloading + Processing)
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::Downloads),
            2
        );
        // Completed reflects only recent temporary completions, not historical total
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::Completed),
            0
        );
        assert_eq!(
            count_badge_for_jobs(&jobs, 2, &seen_history, Page::Completed),
            2
        );
        // History counts unseen Completed + Failed + Cancelled
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::History),
            3
        );

        // Marking History as seen clears its badge
        seen_history.extend([4, 5, 6]);
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::History),
            0
        );
    }

    #[::core::prelude::v1::test]
    fn removed_type_pages_fall_back_to_downloads() {
        assert_eq!(Page::from_stored_or_default("Video"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("audio"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("Playlists"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("other"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("unknown"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("completed"), Page::Completed);
        assert_eq!(Page::from_stored_or_default("History"), Page::History);
        assert_eq!(Page::from_stored_or_default("terminal"), Page::Terminal);
    }

    #[::core::prelude::v1::test]
    fn filter_states_and_reset_respect_page_relevance() {
        assert!(filter_states_for_page(Page::Completed).is_empty());
        assert_eq!(
            filter_states_for_page(Page::History),
            &[State::Completed, State::Failed, State::Cancelled]
        );
        assert_eq!(filter_states_for_page(Page::Downloads).len(), 7);

        let mut f = FilterState::default();
        assert!(f.is_default());
        assert_eq!(f.active_count(), 0);
        f.kind = Some(MediaTypeFilter::Video);
        f.state = Some(State::Downloading);
        f.sort = SortKey::Size;
        f.ascending = true;
        assert!(!f.is_default());
        assert_eq!(f.active_count(), 2);
        f.reset();
        assert!(f.is_default());
        assert_eq!(f.active_count(), 0);
        assert_eq!(f.sort, SortKey::Added);
        assert!(!f.ascending);

        // Max height caps near 360px and adapts cleanly to shorter windows.
        assert_eq!(filter_popover_max_height(690.), 360.);
        assert_eq!(filter_popover_max_height(900.), 360.);
        assert_eq!(filter_popover_max_height(400.), 316.);
        assert_eq!(filter_popover_max_height(200.), 180.);
    }

    #[::core::prelude::v1::test]
    fn accent_contrast_selects_dark_or_light_ink() {
        let dark_ink: Hsla = rgb(0x111622).into();
        let light_ink: Hsla = rgb(0xffffff).into();
        assert_eq!(contrasting_ink(0xAAC4FF), dark_ink);
        assert_eq!(contrasting_ink(0xFFE066), dark_ink);
        assert_eq!(contrasting_ink(0x355ECE), light_ink);
        assert_eq!(contrasting_ink(0x1E293B), light_ink);
    }

    #[::core::prelude::v1::test]
    fn page_navigation_cycles_through_all_sections() {
        assert_eq!(Page::Downloads.prev_visible(false), Page::Settings);
        assert_eq!(Page::Settings.next_visible(false), Page::Downloads);
        assert_eq!(Page::History.next_visible(false), Page::Compressor);
        assert_eq!(Page::Compressor.next_visible(false), Page::Terminal);
        assert_eq!(Page::Terminal.next_visible(false), Page::Settings);
        assert_eq!(Page::History.next_visible(true), Page::Compressor);
        assert_eq!(
            Page::History.next_visible_tools(true, true),
            Page::Converter
        );
        assert_eq!(
            Page::Converter.next_visible_tools(true, true),
            Page::Compressor
        );
        assert_eq!(
            Page::Compressor.next_visible_tools(true, true),
            Page::Terminal
        );
        assert_eq!(
            Page::Converter.next_visible_tools(true, false),
            Page::Compressor
        );
        assert_eq!(
            Page::Compressor.next_visible_tools(true, false),
            Page::Terminal
        );
    }

    #[::core::prelude::v1::test]
    fn official_full_logo_asset_is_embedded_and_intact() {
        let bytes = Assets
            .load("full.svg")
            .expect("Assets::load should not error")
            .expect("full.svg must be embedded in Assets");
        let svg_text = std::str::from_utf8(&bytes).expect("full.svg must be valid UTF-8");
        assert!(svg_text.starts_with("<svg "));
        assert!(svg_text.contains("#37b8ef"));
        assert!(svg_text.contains("#7864df"));
        assert!(svg_text.contains("#f3a63b"));
        assert!(svg_text.contains("#35c49a"));
        assert!(svg_text.contains("#ffffff"));
    }

    #[::core::prelude::v1::test]
    fn contextual_search_placeholders_cover_all_pages_in_both_locales() {
        i18n::set_locale(i18n::Locale::EnUs);
        assert_eq!(Page::Downloads.search_placeholder(), "Search downloads");
        assert_eq!(
            Page::Completed.search_placeholder(),
            "Search completed downloads"
        );
        assert_eq!(Page::History.search_placeholder(), "Search history");
        assert_eq!(Page::Terminal.search_placeholder(), "Search terminal");
        assert_eq!(Page::Converter.search_placeholder(), "Search conversions");
        assert_eq!(Page::Compressor.search_placeholder(), "Search compressions");

        i18n::set_locale(i18n::Locale::PtBr);
        assert_eq!(Page::Downloads.search_placeholder(), "Pesquisar downloads");
        assert_eq!(Page::Completed.search_placeholder(), "Pesquisar concluídos");
        assert_eq!(Page::History.search_placeholder(), "Pesquisar no histórico");
        assert_eq!(Page::Terminal.search_placeholder(), "Pesquisar no terminal");
        assert_eq!(Page::Converter.search_placeholder(), "Pesquisar conversões");
        assert_eq!(
            Page::Compressor.search_placeholder(),
            "Pesquisar compressões"
        );
    }

    #[::core::prelude::v1::test]
    fn build_smart_job_supports_all_builtin_and_custom_profiles_safely() {
        use clipx_core::profiles::{
            DownloadProfile, PROFILE_ID_BALANCED, PROFILE_ID_BEST, PROFILE_ID_DATA_SAVER,
            PROFILE_ID_HIGH, PROFILE_ID_LOSSLESS, PROFILE_ID_MUSIC, PlaylistBehavior,
            ProfileMediaType, builtin_profiles, find_builtin_default,
        };

        let sample_media = || Media {
            url: "https://example.com/watch?v=123".into(),
            title: "Sample Track".into(),
            author: "Artist".into(),
            formats: vec![
                Format {
                    selector: "313".into(),
                    ext: "webm".into(),
                    height: 2160,
                    quality: "2160p".into(),
                    ..Default::default()
                },
                Format {
                    selector: "137".into(),
                    ext: "mp4".into(),
                    height: 1080,
                    quality: "1080p".into(),
                    ..Default::default()
                },
                Format {
                    selector: "135".into(),
                    ext: "mp4".into(),
                    height: 480,
                    quality: "480p".into(),
                    ..Default::default()
                },
                Format {
                    selector: "140".into(),
                    ext: "m4a".into(),
                    audio: true,
                    acodec: "mp4a.40.2".into(),
                    bitrate_kbps: Some(128),
                    quality: "128 kbps".into(),
                    ..Default::default()
                },
                Format {
                    selector: "251".into(),
                    ext: "webm".into(),
                    audio: true,
                    acodec: "opus".into(),
                    bitrate_kbps: Some(160),
                    quality: "160 kbps".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let mut prefs = Settings {
            folder: PathBuf::from("/tmp/clipx-dl"),
            ..Default::default()
        };
        prefs.ensure_valid_profiles();
        let original_active = prefs.active_profile_id.clone();

        // All 6 built-in presets produce valid jobs with immutable snapshots
        for profile in builtin_profiles() {
            let pid = profile.id.clone();
            let job = build_smart_job(
                sample_media(),
                profile,
                &prefs,
                &prefs.folder,
                PathBuf::new(),
            )
            .unwrap_or_else(|_| panic!("preset {pid} must build a smart job"));
            assert_eq!(job.profile_snapshot.as_ref().unwrap().id, pid);
            match pid.as_str() {
                PROFILE_ID_BEST => {
                    assert_eq!(job.format.height, 2160);
                    assert!(!job.format.audio);
                }
                PROFILE_ID_HIGH => {
                    assert_eq!(job.output, "mp4");
                    assert!(job.format.height <= 2160);
                }
                PROFILE_ID_BALANCED => {
                    assert_eq!(job.output, "mp4");
                    assert_eq!(job.format.height, 1080);
                }
                PROFILE_ID_DATA_SAVER => {
                    assert_eq!(job.output, "mp4");
                    assert_eq!(job.format.height, 480);
                }
                PROFILE_ID_MUSIC => {
                    assert!(job.format.audio);
                    assert_eq!(job.output, "mp3");
                    assert_eq!(job.folder, PathBuf::from("/tmp/clipx-dl/Audio"));
                    assert!(job.sub.is_empty());
                    let args = clipx_media::ytdlp_advanced_args(&job, &prefs);
                    assert!(args.iter().any(|a| a == "--embed-metadata"));
                    assert!(args.iter().any(|a| a == "--embed-thumbnail"));
                    assert!(args.windows(2).any(|w| w == ["--audio-quality", "320K"]));
                }
                PROFILE_ID_LOSSLESS => {
                    assert!(job.format.audio);
                    assert_eq!(job.output, "flac");
                    assert_eq!(job.folder, PathBuf::from("/tmp/clipx-dl/Audio"));
                    let args = clipx_media::ytdlp_advanced_args(&job, &prefs);
                    assert!(args.iter().any(|a| a == "--embed-metadata"));
                    assert!(!args.iter().any(|a| a == "--audio-quality"));
                }
                other => panic!("unexpected builtin id {other}"),
            }
        }

        // Temporary profile selection must not mutate the global active profile ID
        assert_eq!(prefs.active_profile_id, original_active);

        // Custom profile respects custom destination, template, priority, and subtitles
        let custom = DownloadProfile {
            id: "custom-test".into(),
            name: "Lecture".into(),
            media_type: ProfileMediaType::Video,
            output_format: "mkv".into(),
            max_resolution: 1080,
            use_default_folder: false,
            custom_folder: PathBuf::from("/tmp/clipx-custom"),
            organize_by_type: false,
            organize_mode: Some(profiles::OrganizeMode::Disabled),
            filename_template: "{uploader} - {title}".into(),
            priority: DownloadPriority::High,
            download_subtitles: true,
            embed_subtitles: true,
            subtitle_lang: "en".into(),
            ..Default::default()
        };
        let custom_job = build_smart_job(
            sample_media(),
            custom,
            &prefs,
            &prefs.folder,
            PathBuf::new(),
        )
        .unwrap();
        assert_eq!(custom_job.name, "Artist - Sample Track");
        assert_eq!(custom_job.folder, PathBuf::from("/tmp/clipx-custom"));
        assert_eq!(custom_job.priority, DownloadPriority::High);
        assert_eq!(custom_job.sub, "en");
        let custom_args = clipx_media::ytdlp_advanced_args(&custom_job, &prefs);
        assert!(custom_args.iter().any(|a| a == "--embed-subs"));

        // Simultaneous consecutive Music + Balanced jobs retain independent snapshots
        let music = find_builtin_default(PROFILE_ID_MUSIC).unwrap();
        let balanced = find_builtin_default(PROFILE_ID_BALANCED).unwrap();
        let job1 =
            build_smart_job(sample_media(), music, &prefs, &prefs.folder, PathBuf::new()).unwrap();
        let job2 = build_smart_job(
            sample_media(),
            balanced,
            &prefs,
            &prefs.folder,
            PathBuf::new(),
        )
        .unwrap();
        assert_eq!(job1.output, "mp3");
        assert_eq!(job2.output, "mp4");

        // Playlist cancel vs route-to-custom
        let mut pl = sample_media();
        pl.playlist = true;
        let cancel_pl = DownloadProfile {
            playlist_behavior: PlaylistBehavior::Cancel,
            ..Default::default()
        };
        assert!(matches!(
            build_smart_job(pl.clone(), cancel_pl, &prefs, &prefs.folder, PathBuf::new()),
            Err(SmartJobFailure::Cancelled(_))
        ));
        let custom_pl = DownloadProfile {
            playlist_behavior: PlaylistBehavior::OpenCustom,
            ..Default::default()
        };
        assert!(matches!(
            build_smart_job(pl, custom_pl, &prefs, &prefs.folder, PathBuf::new()),
            Err(SmartJobFailure::Ambiguous { .. })
        ));
    }

    #[::core::prelude::v1::test]
    fn smart_download_flow_prevents_reentrant_screen_updates() {
        // Guard against reintroducing nested `Screen::update` calls inside
        // `Screen::receive` or `NewDownloadView::handle_media_arrived`.
        let lib_src = include_str!("lib.rs");
        let receive_start = lib_src
            .find("fn receive(&mut self, e: Event")
            .expect("Screen::receive must exist");
        let receive_body = &lib_src[receive_start..lib_src.len().min(receive_start + 9_500)];
        for forbidden in [
            "download_window::handle_single_media(",
            "download_window::handle_single_error(",
            "download_window::handle_single_stage(",
            "download_window::update_thumbnail(",
            "download_window::update_entry_thumbnail(",
            "batch_window::on_batch_",
        ] {
            assert!(
                !receive_body.contains(forbidden),
                "Screen::receive must not invoke `{forbidden}` while Screen is leased"
            );
        }

        let dl_src = include_str!("download_window.rs");
        let arrived_start = dl_src
            .find("fn handle_media_arrived(")
            .expect("handle_media_arrived must exist");
        let arrived_end = dl_src[arrived_start..]
            .find("impl Render for NewDownloadView")
            .expect("Render impl must follow handle_media_arrived");
        let arrived_body = &dl_src[arrived_start..arrived_start + arrived_end];
        assert!(
            !arrived_body.contains("screen.update("),
            "handle_media_arrived must return SingleMediaOutcome instead of updating Screen reentrantly"
        );
    }
}
