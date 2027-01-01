mod api_settings;
mod assistant;
mod assistant_window;
mod batch_window;
mod brand;
mod chrome;
mod clipboard;
mod clippy_settings;
mod compressor;
mod converter;
mod design;
mod download_window;
mod library;
mod media_picker;
mod media_slot;
mod motion;
mod panel;
mod profiles_window;
mod settings;
mod settings_registry;
mod settings_window;
mod storage_settings;
mod terminal;
mod theme_transition;
mod tool_layout;
mod trimmer;
mod updater_ui;
mod widgets;
use clipx_compressor::{CompressorClient, CompressorRequest};
use clipx_converter::{ConverterClient, ConverterRequest};
use clipx_core::media_ops::{MediaOperations, OperationDelivery, OperationKind};
use clipx_core::*;
use clipx_downloader::PlanError;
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
    slider::{SliderEvent, SliderState, SliderValue},
};
use std::sync::Arc;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::Duration,
};
use terminal::{TerminalBuffer, TerminalSourceFilter};

const SIDEBAR_AUTO_COLLAPSE_PX: f32 = 820.;
const SEARCH_PILL_H: f32 = HEADER_ACTION_SIZE;
const SEARCH_PILL_COLLAPSED_W: f32 = HEADER_ACTION_SIZE;
const SEARCH_PILL_EXPANDED_W: f32 = 224.;

fn search_pill_expanded_width(main_w: f32) -> f32 {
    SEARCH_PILL_EXPANDED_W.min((main_w - 180.).max(150.))
}

fn search_pill_width_at(t: f32, main_w: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    let expanded = search_pill_expanded_width(main_w);
    SEARCH_PILL_COLLAPSED_W + (expanded - SEARCH_PILL_COLLAPSED_W) * clamped
}

actions!(
    clipx,
    [
        NewDownload,
        SmartDownload,
        CustomDownload,
        BatchDownload,
        ToggleSidebar,
        ToggleAssistant,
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
        ShowWindowMenu,
        OpenMenuBar,
        MenuPrevious,
        MenuNext
    ]
);
struct AppController {
    tx: async_channel::Sender<Request>,
    converter_tx: async_channel::Sender<ConverterRequest>,
    compressor_tx: async_channel::Sender<CompressorRequest>,
    /// Created on first use and kept while the app runs, so exports outlive the window.
    trimmer: Option<Entity<trimmer::TrimmerView>>,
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
    /// Tool page to open once the window the tray asked for exists.
    pending_page: Option<Page>,
    api: clipx_api::ApiController,
    media: Arc<dyn MediaOperations>,
    /// What Clippy's tools act through.
    clippy_services: assistant::Services,
    /// The one panel, kept while the windows that show it come and go.
    assistant: Option<Entity<assistant::AssistantPanel>>,
    assistant_window: Option<WindowHandle<Root>>,
    assistant_popping: bool,
    /// Waiting for the main window to open.
    pending_main: Vec<assistant_window::MainAction>,
    dest_status_cache: HashMap<PathBuf, clipx_platform::storage::DestinationPathStatus>,
    dest_status_pending: HashSet<PathBuf>,
}
impl Global for AppController {}

pub(crate) use clipx_downloader::job_meta_from_media;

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
                    updater_ui::sync_exit_update_policy(cx, false);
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
                                    updater_ui::sync_exit_update_policy(cx, false);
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
        hide_window(w, cx);
    } else {
        request_quit(cx);
    }
}

/// Removes the main window while the app keeps running in the tray.
fn hide_window(w: &mut Window, cx: &mut App) {
    if let Some(trimmer) = cx.global::<AppController>().trimmer.clone() {
        trimmer.update(cx, |t, cx| t.suspend(cx));
    }
    let controller = cx.global_mut::<AppController>();
    controller.window = None;
    controller.screen = None;
    controller.opening = false;
    w.remove_window();
}

/// Hides a window that is on screen; otherwise brings it back.
fn toggle_window(cx: &mut App) {
    if let Some(handle) = cx.global::<AppController>().window
        && handle
            .update(cx, |_, w, cx| {
                let visible = w.is_visible();
                if visible {
                    hide_window(w, cx);
                }
                visible
            })
            .unwrap_or(false)
    {
        return;
    }
    show_or_open_window(cx);
}

fn show_tool_page(page: Page, cx: &mut App) {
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
                let _ = screen.update(cx, |s, cx| s.page(page, w, cx));
            })
            .is_ok()
    {
        return;
    }
    cx.global_mut::<AppController>().pending_page = Some(page);
    show_or_open_window(cx);
}

fn open_downloads_folder(cx: &mut App) {
    let folder = cx.global::<AppController>().prefs.folder.clone();
    let folder = if folder.as_os_str().is_empty() {
        clipx_platform::default_downloads_dir()
    } else {
        folder
    };
    cx.background_executor()
        .spawn(async move {
            // It is only created by the first download.
            if let Err(error) = std::fs::create_dir_all(&folder) {
                tracing::warn!(%error, "Could not create the downloads folder");
            }
            clipx_platform::open(folder);
        })
        .detach();
}

pub(crate) fn request_quit(cx: &mut App) {
    let active = cx
        .global::<AppController>()
        .jobs
        .iter()
        .any(|j| j.state.running());
    if !active {
        updater_ui::sync_exit_update_policy(cx, true);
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
        icon: app_window_icon(),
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
                    clipx_platform::diagnostics::set_stage("running (main window open)");
                    controller.window = Some(handle);
                    let confirm_quit = std::mem::take(&mut controller.pending_quit_confirm);
                    let pending_dl = controller.pending_tray_download.take();
                    let pending_url = controller.pending_url_download.take();
                    let pending_page = controller.pending_page.take();
                    let screen_weak = controller.screen.clone();
                    let waiting = std::mem::take(&mut controller.pending_main);
                    if let Some(screen) = screen_weak.clone() {
                        let _ = handle.update(cx, |_, w, cx| {
                            for action in waiting {
                                let _ = screen.update(cx, |s, cx| action(s, w, cx));
                            }
                        });
                    }
                    #[cfg(not(target_os = "linux"))]
                    cx.activate(true);
                    if let (Some(page), Some(screen)) = (pending_page, screen_weak.clone()) {
                        let _ = handle.update(cx, |_, w, cx| {
                            let _ = screen.update(cx, |s, cx| s.page(page, w, cx));
                        });
                    }
                    if confirm_quit {
                        open_quit_dialog(handle, cx);
                    } else if let (Some((mode, url)), Some(_screen)) =
                        (pending_url, screen_weak.clone())
                    {
                        let dl_mode = if mode == InspectMode::Manual {
                            download_window::DownloadMode::Custom
                        } else {
                            download_window::DownloadMode::Smart
                        };
                        download_window::open_unified_inspect(url, dl_mode, cx);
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
                    controller.pending_page = None;
                    controller.pending_main.clear();
                    clipx_platform::diagnostics::note(&format!(
                        "could not open the main window: {e:#}"
                    ));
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
        t.font_size = px(ui_font_size());
        t.mono_font_size = px(SECONDARY * ui_scale());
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
        && (prev_p.id != target_p.id || prev_p.accent != target_p.accent)
    {
        theme_transition::begin_theme_transition(prev_p, target_p, reduce, cx);
    } else if reduce
        && cx
            .try_global::<theme_transition::ActiveThemeTransition>()
            .is_some()
    {
        cx.set_global(theme_transition::ActiveThemeTransition(None));
    }
    cx.set_global(ActiveTheme(theme_id));
    cx.set_global(AccentOverride(custom_rgb));
    clipx_platform::set_live_theme_snapshot(clipx_core::native_ipc::ThemeSnapshot::from_theme_id(
        theme_id, custom_rgb, reduce,
    ));
    // Start at the interpolated palette when animating so frame 0 preserves the previous theme.
    let initial_p = theme_transition::current_interpolated_palette(cx).unwrap_or(target_p);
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
    set_ui_font_size(s.ui_font_size, cx);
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
    let dl_mode = if mode == InspectMode::Manual {
        download_window::DownloadMode::Custom
    } else {
        download_window::DownloadMode::Smart
    };
    download_window::open_unified_inspect(clean, dl_mode, cx);
}

fn dispatch_app_event(event: Event, cx: &mut App) {
    match event {
        Event::Tray(TrayEvent::Show) => {
            show_or_open_window(cx);
        }
        Event::Tray(TrayEvent::ToggleWindow) => toggle_window(cx),
        Event::Tray(TrayEvent::BatchDownload) => {
            download_window::open_unified_window(
                download_window::DownloadMode::Batch,
                None,
                true,
                cx,
            );
        }
        Event::Tray(TrayEvent::Converter) => show_tool_page(Page::Converter, cx),
        Event::Tray(TrayEvent::Compressor) => show_tool_page(Page::Compressor, cx),
        Event::Tray(TrayEvent::Trimmer) => show_tool_page(Page::Trimmer, cx),
        Event::Tray(TrayEvent::OpenDownloads) => open_downloads_folder(cx),
        Event::Tray(TrayEvent::CheckUpdates) => updater_ui::check_for_updates_manually(cx),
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
    prompt_for_paths_native_impl(w, options, false, cx)
}

/// Native multi/single file picker restricted to supported local video and audio files.
/// On Linux the XDG portal receives a "Video and audio" filter built from the central
/// `clipx_media` allowlist; on every platform callers must still validate the result with
/// `clipx_media::partition_media_inputs`, since pickers can be bypassed or lack filters.
pub(crate) fn prompt_for_media_files_native(
    w: &Window,
    multiple: bool,
    prompt: Option<SharedString>,
    cx: &App,
) -> async_channel::Receiver<anyhow::Result<Option<Vec<PathBuf>>>> {
    prompt_for_paths_native_impl(
        w,
        PathPromptOptions {
            files: true,
            directories: false,
            multiple,
            prompt,
        },
        true,
        cx,
    )
}

#[cfg(target_os = "linux")]
fn media_file_filter() -> ashpd::desktop::file_chooser::FileFilter {
    let mut filter = ashpd::desktop::file_chooser::FileFilter::new(&i18n::t("media-picker-filter"))
        .mimetype("video/*")
        .mimetype("audio/*");
    for ext in clipx_media::SUPPORTED_VIDEO_INPUT_EXTENSIONS
        .iter()
        .chain(clipx_media::SUPPORTED_AUDIO_INPUT_EXTENSIONS)
    {
        filter = filter
            .glob(&format!("*.{ext}"))
            .glob(&format!("*.{}", ext.to_ascii_uppercase()));
    }
    filter
}

fn prompt_for_paths_native_impl(
    w: &Window,
    options: PathPromptOptions,
    media_only: bool,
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
                let mut builder = ashpd::desktop::file_chooser::OpenFileRequest::default()
                    .identifier(identifier)
                    .modal(true)
                    .title(title)
                    .accept_label(options.prompt.as_ref().map(|s| s.as_str()))
                    .multiple(options.multiple)
                    .directory(options.directories);
                if media_only && !options.directories {
                    let filter = media_file_filter();
                    builder = builder.filter(filter.clone()).current_filter(filter);
                }
                let request = match builder.send().await {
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
        let _ = (w, media_only);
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

/// Redraws the Trimmer for trims requested through the API. Conversions and
/// compressions already reach their pages through the engines' own events.
fn finish_media_event(cx: &mut App, delivery: OperationDelivery) {
    let trim = match delivery {
        OperationDelivery::Event(event) => event.operation.kind == OperationKind::Trim,
        OperationDelivery::Missed(_) => true,
    };
    if trim && let Some(view) = cx.global::<AppController>().trimmer.clone() {
        view.update(cx, |_, cx| cx.notify());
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

#[allow(clippy::too_many_arguments)]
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
    api: clipx_api::ApiController,
    media: Arc<dyn MediaOperations>,
    downloads: Arc<dyn clipx_core::downloads::Downloads>,
    runtime: tokio::runtime::Handle,
) {
    let (editor, profile_changes) = assistant::profile_editor();
    let clippy_services = assistant::Services::new(downloads, media.clone(), runtime, editor);
    gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            use clipx_platform::diagnostics::set_stage;
            set_stage("bundled fonts");
            load_fonts(cx);
            set_stage("UI components and theme");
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
                KeyBinding::new("ctrl-shift-z", SmartDownload, Some("ClipX")),
                KeyBinding::new("ctrl-shift-x", CustomDownload, Some("ClipX")),
                KeyBinding::new("ctrl-shift-c", BatchDownload, Some("ClipX")),
                KeyBinding::new("ctrl-b", ToggleSidebar, Some("ClipX")),
                KeyBinding::new("ctrl-b", ToggleSidebar, Some("ClipXAssistantWindow")),
                KeyBinding::new("ctrl-shift-a", ToggleAssistant, Some("ClipX")),
                KeyBinding::new("ctrl-f", Find, Some("ClipX")),
                KeyBinding::new("ctrl-,", Preferences, Some("ClipX")),
                KeyBinding::new("escape", Dismiss, Some("ClipX")),
                KeyBinding::new("escape", Dismiss, Some("ClipXUpdateModal")),
                KeyBinding::new("escape", Dismiss, Some("ClipXSettingsWindow")),
                KeyBinding::new("escape", Dismiss, Some("ClipXProfilesWindow")),
                KeyBinding::new("escape", Dismiss, Some("ClipXDownloadWindow")),
                KeyBinding::new("escape", Dismiss, Some("ClipXAssistantWindow")),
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
                KeyBinding::new("f10", OpenMenuBar, Some("ClipX")),
                KeyBinding::new("left", MenuPrevious, Some("ClipXMenuBar")),
                KeyBinding::new("right", MenuNext, Some("ClipXMenuBar")),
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
            let mut api_status = api.subscribe();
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
                trimmer: None,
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
                pending_page: None,
                api,
                media: media.clone(),
                clippy_services,
                assistant: None,
                assistant_window: None,
                assistant_popping: false,
                pending_main: Vec::new(),
                dest_status_cache: HashMap::new(),
                dest_status_pending: HashSet::new(),
            });
            // Clippy's profile changes are made here, where every window hears of them.
            cx.spawn(async move |cx| {
                while let Ok((change, reply)) = profile_changes.recv().await {
                    cx.update(|cx| {
                        let mut prefs = cx.global::<AppController>().prefs.clone();
                        let changed = prefs.change_profile(&change);
                        if changed.is_ok() {
                            profiles_window::persist_prefs(prefs, cx);
                            cx.defer(profiles_window::resync_profiles_window);
                        }
                        let _ = reply.try_send(changed);
                    });
                }
            })
            .detach();
            set_stage("main window creation");
            show_or_open_window(cx);
            cx.spawn(async move |cx| {
                while let Ok(event) = rx.recv().await {
                    cx.update(|cx| dispatch_app_event(event, cx));
                }
            })
            .detach();
            let mut media_events = media.subscribe();
            cx.spawn(async move |cx| {
                while let Some(delivery) = media_events.next().await {
                    cx.update(|cx| finish_media_event(cx, delivery));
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
            // Repaints whichever window shows the API status.
            cx.spawn(async move |cx| {
                while api_status.changed().await.is_ok() {
                    cx.update(|cx| cx.refresh_windows());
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
    Favorites,
    History,
    Converter,
    Compressor,
    Trimmer,
    Terminal,
    Settings,
}
impl Page {
    pub const ALL: [Self; 8] = [
        Self::Downloads,
        Self::Favorites,
        Self::History,
        Self::Converter,
        Self::Compressor,
        Self::Trimmer,
        Self::Terminal,
        Self::Settings,
    ];
    pub const LIBRARY: [Self; 3] = [Self::Downloads, Self::Favorites, Self::History];
    pub const TOOLS: [Self; 4] = [
        Self::Converter,
        Self::Compressor,
        Self::Trimmer,
        Self::Terminal,
    ];
    /// Resolves any stored page identifier safely, falling back to `Downloads`
    /// for removed pages (`completed`, `video`, `audio`, `playlists`, `other`) or unknown values.
    #[allow(dead_code)]
    pub fn from_stored_or_default(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "favorites" => Self::Favorites,
            "history" => Self::History,
            "converter" => Self::Converter,
            "compressor" => Self::Compressor,
            "trimmer" => Self::Trimmer,
            "terminal" => Self::Terminal,
            "settings" => Self::Settings,
            _ => Self::Downloads,
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::Downloads => i18n::t("nav-downloads"),
            Self::Favorites => i18n::t("nav-favorites"),
            Self::History => i18n::t("nav-history"),
            Self::Converter => i18n::t("nav-converter"),
            Self::Compressor => i18n::t("nav-compressor"),
            Self::Trimmer => i18n::t("nav-trimmer"),
            Self::Terminal => i18n::t("nav-terminal"),
            Self::Settings => i18n::t("nav-settings"),
        }
    }
    pub fn search_placeholder_key(self) -> &'static str {
        match self {
            // The media tools have no search field.
            Self::Downloads
            | Self::Settings
            | Self::Converter
            | Self::Compressor
            | Self::Trimmer => "search-downloads",
            Self::Favorites => "search-favorites",
            Self::History => "search-history",
            Self::Terminal => "search-terminal",
        }
    }
    pub fn search_placeholder(self) -> String {
        i18n::t(self.search_placeholder_key())
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Downloads => "download",
            Self::Favorites => "star",
            Self::History => "rotate-ccw-clock",
            Self::Converter => "arrow-left-right",
            Self::Compressor => "minimize-2",
            Self::Trimmer => "scissors",
            Self::Terminal => "terminal",
            Self::Settings => "settings",
        }
    }
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }
    #[allow(dead_code)]
    pub fn next_visible(self, _terminal_enabled: bool) -> Self {
        self.next_visible_tools(false, true, false, true)
    }
    pub fn next_visible_tools(
        self,
        converter_enabled: bool,
        compressor_enabled: bool,
        trimmer_enabled: bool,
        terminal_enabled: bool,
    ) -> Self {
        let mut idx = self.index();
        for _ in 0..Self::ALL.len() {
            idx = (idx + 1) % Self::ALL.len();
            let p = Self::ALL[idx];
            if (p == Self::Converter && !converter_enabled)
                || (p == Self::Compressor && !compressor_enabled)
                || (p == Self::Trimmer && !trimmer_enabled)
                || (p == Self::Terminal && !terminal_enabled)
            {
                continue;
            }
            return p;
        }
        Self::Downloads
    }
    #[allow(dead_code)]
    pub fn prev_visible(self, _terminal_enabled: bool) -> Self {
        self.prev_visible_tools(false, true, false, true)
    }
    pub fn prev_visible_tools(
        self,
        converter_enabled: bool,
        compressor_enabled: bool,
        trimmer_enabled: bool,
        terminal_enabled: bool,
    ) -> Self {
        let mut idx = self.index();
        for _ in 0..Self::ALL.len() {
            idx = (idx + Self::ALL.len() - 1) % Self::ALL.len();
            let p = Self::ALL[idx];
            if (p == Self::Converter && !converter_enabled)
                || (p == Self::Compressor && !compressor_enabled)
                || (p == Self::Trimmer && !trimmer_enabled)
                || (p == Self::Terminal && !terminal_enabled)
            {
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

pub(crate) use clipx_core::library::{FilterState, HistoryPeriod, MediaTypeFilter, SortKey};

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
        Page::Favorites => &[],
        Page::History => &[State::Completed, State::Failed, State::Cancelled],
        _ => &[
            State::Downloading,
            State::Processing,
            State::Queued,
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

fn count_badge_for_jobs(jobs: &[Job], seen_history: &HashSet<i64>, page: Page) -> usize {
    match page {
        Page::Downloads => jobs.iter().filter(|j| j.state.running()).count(),
        Page::Favorites => 0,
        Page::History => jobs
            .iter()
            .filter(|j| j.in_history() && !seen_history.contains(&j.id))
            .count(),
        Page::Converter | Page::Compressor | Page::Trimmer | Page::Terminal | Page::Settings => 0,
    }
}

type Field = Entity<InputState>;
struct Screen {
    clippy: clippy_settings::ClippyForm,
    /// Created the first time Clippy is opened.
    assistant: Option<Entity<assistant::AssistantPanel>>,
    assistant_open: bool,
    /// Keeps the panel drawn while it slides shut.
    assistant_closing: Option<Task<()>>,
    /// The width the user dragged the panel to.
    assistant_width: f32,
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
    search: Field,
    playlist_popover_search: Field,
    name: Field,
    rename: Field,
    accent_input: Field,
    speed_limit_input: Field,
    ui_font_slider: Entity<SliderState>,
    proxy_input: Field,
    api_port_input: Field,
    profile_filename_input: Field,
    profile_sub_lang_input: Field,
    editing: Option<i64>,
    selected: HashSet<i64>,
    selection_anchor: Option<i64>,
    page: Page,
    collapsed: bool,
    auto_collapsed: bool,
    hovered_nav: Option<Page>,
    menubar: chrome::MenuBarState,
    hovered_section: Option<usize>,
    hovered_media_slot: Option<(&'static str, i64)>,
    opening_media_slots: HashSet<(&'static str, i64)>,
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
    search_focused: bool,
    search_ever_opened: bool,
    filter: FilterState,
    notice: Option<String>,
    notice_seq: u64,
    maintenance_msg: Option<(bool, String)>,
    status_dock_seq: u64,
    error: String,
    versions: String,
    tools: ToolDiagnostics,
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
        // A panel that outlived the last main window needs the settings read again.
        if cx.global::<AppController>().assistant.is_some() {
            cx.defer_in(w, |s, _, cx| {
                s.ensure_clippy_loaded(cx);
                s.sync_assistant(cx);
            });
        }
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
        let compressor = compressor::CompressorUi::new(compressor_tx, &prefs);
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
        let ui_font_slider = cx.new(|_| {
            SliderState::new()
                .min(clipx_core::MIN_UI_FONT_SIZE as f32)
                .max(clipx_core::MAX_UI_FONT_SIZE as f32)
                .step(1.)
                .default_value(clipx_core::normalize_ui_font_size(prefs.ui_font_size) as f32)
        });
        cx.subscribe_in(&ui_font_slider, w, |s, _, ev: &SliderEvent, w, cx| {
            // `Change` previews live while dragging; the preference is written on release.
            let (value, released) = match ev {
                SliderEvent::Change(v) => (v, false),
                SliderEvent::Release(v) => (v, true),
            };
            let SliderValue::Single(value) = *value else {
                return;
            };
            let size = clipx_core::normalize_ui_font_size(value.round() as u32);
            let changed = s.prefs.ui_font_size != size;
            s.prefs.ui_font_size = size;
            if changed {
                theme(&s.prefs, w, cx);
            }
            if released {
                s.save(cx);
            } else if changed {
                cx.notify();
            }
        })
        .detach();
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
        let clippy = clippy_settings::ClippyForm::new(&prefs, w, cx);
        let port_init = prefs.api.port.to_string();
        let api_port_input = cx.new(|cx| InputState::new(w, cx).default_value(port_init));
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
        cx.subscribe_in(&search, w, |s, _, ev: &InputEvent, _, cx| {
            match ev {
                InputEvent::Focus => s.search_focused = true,
                InputEvent::Blur => s.search_focused = false,
                _ => {}
            }
            cx.notify();
        })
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
        // Applied on Enter or when leaving the field, so typing does not restart the server.
        cx.subscribe_in(&api_port_input, w, |s, field, ev: &InputEvent, _, cx| {
            match ev {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    if let Some(port) = api_settings::parse_port(&field.read(cx).value())
                        && s.prefs.api.port != port
                    {
                        s.prefs.api.port = port;
                        s.apply_api_prefs(cx);
                    }
                }
                _ => {}
            }
            cx.notify()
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
            search,
            playlist_popover_search,
            name,
            rename,
            accent_input,
            speed_limit_input,
            ui_font_slider,
            proxy_input,
            api_port_input,
            profile_filename_input,
            profile_sub_lang_input,
            editing: None,
            selected: HashSet::new(),
            selection_anchor: None,
            page: Page::Downloads,
            collapsed,
            auto_collapsed: false,
            hovered_nav: None,
            menubar: Default::default(),
            hovered_section: None,
            hovered_media_slot: None,
            opening_media_slots: HashSet::new(),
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
            search_focused: false,
            search_ever_opened: false,
            filter: FilterState::default(),
            notice: None,
            notice_seq: 0,
            maintenance_msg: None,
            status_dock_seq: 0,
            error: String::new(),
            clippy,
            // A panel in its own window outlives the main one.
            assistant: cx.global::<AppController>().assistant.clone(),
            assistant_open: false,
            assistant_closing: None,
            assistant_width: assistant::DEFAULT_WIDTH,
            versions,
            tools,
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
    pub(crate) fn set_favorite(&mut self, id: i64, favorite: bool, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            let next = favorite && job.can_favorite();
            if favorite && !next {
                return;
            }
            if job.favorite == next {
                return;
            }
            job.favorite = next;
            if !next && self.page == Page::Favorites {
                self.selected.remove(&id);
                if self.selection_anchor == Some(id) {
                    self.selection_anchor = None;
                }
            }
            self.send(Request::SetFavorite(id, next));
            cx.notify();
        }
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
    pub(crate) fn launch_media_with_spinner(
        &mut self,
        slot_key: (&'static str, i64),
        path: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.opening_media_slots.insert(slot_key) {
            return;
        }
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { clipx_platform::play_media_blocking(path) });
        cx.spawn_in(w, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.opening_media_slots.remove(&slot_key);
                if let Err(err) = result {
                    tracing::warn!(?slot_key, %err, "Failed to open media file");
                    let msg = if err == "File not found" {
                        i18n::t("playlist-file-missing")
                    } else {
                        err
                    };
                    s.show_notice(msg, w, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn open_completed_job_with_spinner(
        &mut self,
        slot_key: (&'static str, i64),
        id: i64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else {
            return;
        };
        if job.state != State::Completed || job.missing() {
            return;
        }
        if job.playlist {
            self.open_completed_job(id, w, cx);
            return;
        }
        let path = job.file.clone();
        self.launch_media_with_spinner(slot_key, path, w, cx);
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
        count_badge_for_jobs(&self.jobs, &self.seen_history, page)
    }
    /// Gives the panel what the settings and the provider currently say.
    pub(crate) fn sync_assistant(&self, cx: &mut Context<Self>) {
        let Some(panel) = &self.assistant else { return };
        let config = self.assistant_config();
        panel.update(cx, |panel, cx| panel.configure(config, cx));
    }
    fn assistant_config(&self) -> assistant::Config {
        let clippy = &self.prefs.clippy;
        let missing_key = clippy
            .provider
            .is_some_and(|p| p.requires_api_key() && self.clippy.key_stored == Some(false));
        assistant::Config {
            settings: clippy.clone(),
            models: self.clippy.models.iter().map(|m| m.id.clone()).collect(),
            context_window: self
                .clippy
                .models
                .iter()
                .find(|m| m.id == clippy.model())
                .and_then(|m| m.context_window),
            configured: clippy.is_configured() && !missing_key,
        }
    }
    /// Shows one download selected on the Downloads page.
    pub(crate) fn locate_in_library(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        self.page(Page::Downloads, w, cx);
        self.selected = HashSet::from([id]);
        self.selection_anchor = Some(id);
        if let Some(index) = self.visible(cx).iter().position(|&i| self.jobs[i].id == id) {
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }
    fn toggle_assistant(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.prefs.clippy.enabled || assistant_window::focus(cx) {
            return;
        }
        if self.assistant_open {
            self.close_assistant(w, cx);
            return;
        }
        if self.prefs.clippy.separate_window {
            self.ensure_assistant(w, cx);
            cx.defer(assistant_window::pop_out);
            return;
        }
        self.open_assistant(w, cx);
    }
    /// The one panel, made the first time it is wanted.
    fn ensure_assistant(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<assistant::AssistantPanel> {
        // The stored key and the model list, for the picker.
        self.ensure_clippy_loaded(cx);
        let config = self.assistant_config();
        let panel = match cx.global::<AppController>().assistant.clone() {
            Some(panel) => panel,
            None => {
                let services = cx.global::<AppController>().clippy_services.clone();
                let panel = cx.new(|cx| assistant::AssistantPanel::new(services, config, w, cx));
                // Heard by the application, which is there when this window is not.
                App::subscribe(cx, &panel, |_, event, cx| {
                    assistant_window::handle(event, cx)
                })
                .detach();
                cx.global_mut::<AppController>().assistant = Some(panel.clone());
                panel
            }
        };
        self.assistant = Some(panel.clone());
        panel
    }
    pub(crate) fn open_assistant(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.prefs.clippy.enabled {
            return;
        }
        let panel = self.ensure_assistant(w, cx);
        panel.update(cx, |panel, cx| {
            panel.bind(false, w, cx);
            panel.focus_composer(w, cx);
        });
        self.assistant_open = true;
        self.assistant_closing = None;
        cx.notify();
    }
    pub(crate) fn close_assistant(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.assistant_open = false;
        self.assistant_closing = (!cx.reduce_motion()).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(260))
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.assistant_closing = None;
                    cx.notify();
                });
            })
        });
        w.focus(&self.focus, cx);
        cx.notify();
    }
    /// The panel's width in this window, zero while it is closed.
    fn assistant_target_width(&self, w: &Window) -> f32 {
        if !self.assistant_open {
            return 0.;
        }
        let rail = if self.prefs.navigation_layout == NavigationLayout::Horizontal {
            0.
        } else {
            RAIL_SMALL
        };
        assistant::panel_width(
            self.assistant_width,
            f32::from(w.viewport_size().width),
            rail,
        )
    }
    /// The panel and its resize handle, docked beside the page rather than over it.
    fn assistant_dock(&self, width: f32, p: Palette, cx: &Context<Self>) -> AnyElement {
        let mounted = self.assistant_open || self.assistant_closing.is_some();
        // While it slides shut the content keeps its width instead of reflowing.
        let content_width = if self.assistant_open {
            width
        } else {
            self.assistant_width
        };
        let dock = div()
            .relative()
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .when_some(self.assistant.clone().filter(|_| mounted), |d, panel| {
                d.child(
                    div()
                        .h_full()
                        .w(px(content_width))
                        .border_l_1()
                        .border_color(p.line)
                        .child(panel),
                )
                .child(
                    div()
                        .id("assistant-resize")
                        .group("assistant-resize")
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .w(px(9.))
                        .cursor_col_resize()
                        // A thin line along the edge while the pointer is on it.
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left_0()
                                .w(px(2.))
                                .group_hover("assistant-resize", |d| d.bg(p.accent.opacity(0.35))),
                        )
                        .on_drag(ResizeAssistant, |_, _, _, cx| cx.new(|_| gpui::Empty))
                        .on_click(cx.listener(|s, event: &ClickEvent, _, cx| {
                            if event.click_count() == 2 {
                                s.assistant_width = assistant::DEFAULT_WIDTH;
                                cx.notify();
                            }
                        })),
                )
            });
        dock.with_spring(
            "assistant-width",
            // The edge follows the pointer exactly while it is being dragged.
            spring(width, self.prefs.reduce || cx.has_active_drag()),
            |d, width| d.w(px(width.max(0.))),
        )
        .into_any_element()
    }
    fn toggle_sidebar(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if w.has_active_dialog(cx)
            || self.new_menu_open
            || self.prefs.navigation_layout == NavigationLayout::Horizontal
            || f32::from(w.viewport_size().width) - self.assistant_target_width(w)
                < SIDEBAR_AUTO_COLLAPSE_PX
        {
            return;
        }
        self.collapsed = !self.collapsed;
        self.prefs.sidebar_collapsed = self.collapsed;
        self.save(cx);
    }
    /// Tool pages the user has not hidden, shared by both navigation layouts.
    fn visible_tools(&self) -> Vec<Page> {
        Page::TOOLS
            .iter()
            .copied()
            .filter(|&pg| match pg {
                Page::Converter => self.prefs.converter.enabled,
                Page::Compressor => self.prefs.compressor.enabled,
                Page::Trimmer => self.prefs.trimmer.enabled,
                Page::Terminal => self.prefs.terminal.show_in_sidebar,
                _ => true,
            })
            .collect()
    }
    fn copy_selection(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Terminal {
            self.copy_terminal_output(w, cx);
        } else {
            self.copy(cx);
        }
    }
    fn select_all(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Terminal {
            self.select_all_terminal(cx);
        } else {
            let vis = self.visible(cx);
            self.selection_anchor = vis.first().map(|&i| self.jobs[i].id);
            self.selected = vis.iter().map(|&i| self.jobs[i].id).collect();
            cx.notify()
        }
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
    /// Makes `id` the active download profile and persists the choice.
    pub(crate) fn set_active_profile(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.prefs.profile_by_id(id).is_none() {
            return;
        }
        self.prefs.active_profile_id = id.to_owned();
        let next = self.prefs.active_profile().clone();
        self.sync_profile_inputs(&next, w, cx);
        self.save(cx);
        cx.refresh_windows();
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
/// "Select Profile": read from the shared preferences on every opening, so created,
/// renamed and deleted profiles are always current.
fn profile_submenu(
    menu: gpui_component::menu::PopupMenu,
    weak: WeakEntity<Screen>,
    p: Palette,
    window: &mut Window,
    cx: &mut Context<gpui_component::menu::PopupMenu>,
) -> gpui_component::menu::PopupMenu {
    let Some(controller) = cx.try_global::<AppController>() else {
        return menu;
    };
    let list: Vec<(String, SharedString)> = controller
        .prefs
        .download_profiles
        .iter()
        .map(|pr| (pr.id.clone(), pr.name.clone().into()))
        .collect();
    menu.submenu_with_icon(
        Some(icon("list-checks").small()),
        i18n::t("action-select-profile"),
        window,
        cx,
        move |mut sub, _, _| {
            sub = sub.min_w(px(200.)).scrollable(true).max_h(px(320.));
            for (ix, (id, name)) in list.iter().enumerate() {
                let (shown_id, row_label) = (id.clone(), name.clone());
                let select = {
                    let (weak, id) = (weak.clone(), id.clone());
                    std::rc::Rc::new(move |w: &mut Window, cx: &mut App| {
                        let _ = weak.update(cx, |s, cx| s.set_active_profile(&id, w, cx));
                    })
                };
                let by_pointer = select.clone();
                sub = sub.item(
                    PopupMenuItem::element(move |_, cx| {
                        // Read on every frame: the menu stays open across selections.
                        let is_active = cx
                            .try_global::<AppController>()
                            .is_some_and(|c| c.prefs.active_profile().id == shown_id);
                        let select = by_pointer.clone();
                        row()
                            .relative()
                            .w_full()
                            .h(rems(1.625))
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .max_w(px(240.))
                                    .truncate()
                                    .text_sm()
                                    .text_color(p.text)
                                    .child(row_label.clone()),
                            )
                            .when(is_active, |r| {
                                r.child(icon("check").size(px(13.)).text_color(p.accent))
                            })
                            // Covers the menu row and keeps the click from reaching it,
                            // which would dismiss the menu.
                            .child(
                                div()
                                    .id(("select-profile", ix))
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(rems(-0.5))
                                    .right(rems(-0.5))
                                    .on_click(move |_, w, cx| {
                                        cx.stop_propagation();
                                        select(w, cx);
                                    }),
                            )
                    })
                    .accessibility_label(name.clone())
                    // Keyboard activation; the menu closes as for any other entry.
                    .on_click(move |_, w, cx| select(w, cx)),
                );
            }
            sub
        },
    )
}

fn build_smart_job(
    m: Media,
    profile: profiles::DownloadProfile,
    prefs: &Settings,
    default_root: &std::path::Path,
    thumbnail: PathBuf,
) -> Result<Job, SmartJobFailure> {
    let playlist = m.playlist;
    clipx_downloader::plan_job(m, profile, prefs, default_root, thumbnail).map_err(
        |err| match err {
            PlanError::Ambiguous { reason, media } => SmartJobFailure::Ambiguous {
                notice: if playlist {
                    i18n::t("dl-smart-playlist-fallback")
                } else {
                    reason.to_string()
                },
                media,
            },
            PlanError::Cancelled(reason) => SmartJobFailure::Cancelled(reason),
            PlanError::Destination(profiles::DestinationError::EmptyCustomFolder) => {
                SmartJobFailure::DestinationError(i18n::t("dl-dest-error-empty-custom"))
            }
            PlanError::Destination(profiles::DestinationError::EmptyDefaultFolder) => {
                SmartJobFailure::DestinationError(i18n::t_args(
                    "dl-dest-error-unavailable",
                    &[("path", "".into())],
                ))
            }
        },
    )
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
                self.show_notice(reason, w, cx);
                cx.notify();
            }
        }
    }
    fn receive(&mut self, e: Event, w: &mut Window, cx: &mut Context<Self>) {
        match e {
            Event::Job(j) => {
                // A record that left this page, perhaps through the API, must not stay
                // selected where the selection can no longer be seen.
                if matches!(self.page, Page::Favorites | Page::History)
                    && !self.matches_page(&j, self.page)
                {
                    self.selected.remove(&j.id);
                }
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
            Event::Media(_)
            | Event::PlaylistItem { .. }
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
                self.notice = None;
                self.error = e;
            }
            Event::Versions(v) => self.versions = v,
            Event::Tools(t) => self.tools = t,
            Event::Maintenance { ok, message } => {
                self.maintenance_msg = Some((ok, message));
            }
            Event::Terminal(chunk) => {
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
                download_window::open_unified_inspect(
                    url,
                    download_window::DownloadMode::Smart,
                    cx,
                );
            }
            Event::Tray(TrayEvent::CustomDownloadUrl(url)) => {
                download_window::open_unified_inspect(
                    url,
                    download_window::DownloadMode::Custom,
                    cx,
                );
            }
            Event::Tray(TrayEvent::Settings) => {
                settings_window::open_settings_window(cx);
            }
            Event::Tray(TrayEvent::Quit) => request_quit(cx),
            // Window-level actions: `dispatch_app_event` runs them outside any view.
            Event::Tray(
                TrayEvent::ToggleWindow
                | TrayEvent::BatchDownload
                | TrayEvent::Converter
                | TrayEvent::Compressor
                | TrayEvent::Trimmer
                | TrayEvent::OpenDownloads
                | TrayEvent::CheckUpdates,
            ) => {}
        }
        cx.notify()
    }
    fn launch_from_clipboard(&mut self, mode: InspectMode, w: &mut Window, cx: &mut Context<Self>) {
        let target_mode = match mode {
            InspectMode::Manual => download_window::DownloadMode::Custom,
            InspectMode::Smart | InspectMode::Unified => download_window::DownloadMode::Smart,
        };
        if !self.prefs.auto_paste_links {
            download_window::open_unified_window(target_mode, None, false, cx);
            return;
        }
        let Some(read) = clipboard::read(cx, false) else {
            download_window::open_unified_window(target_mode, None, false, cx);
            return;
        };
        cx.spawn_in(w, async move |this, cx| {
            let text = read.await.map(|t| t.trim().to_owned()).unwrap_or_default();
            let _ = this.update_in(cx, |s, w, cx| {
                if !text.is_empty() && clipx_downloader::valid(&text) {
                    if target_mode == download_window::DownloadMode::Smart
                        && is_duplicate_active(&s.jobs, &text)
                    {
                        s.show_notice(i18n::t("notice-already-active"), w, cx);
                        cx.notify();
                        return;
                    }
                    download_window::open_unified_inspect(text, target_mode, cx);
                    return;
                }
                download_window::open_unified_window(target_mode, None, false, cx);
            });
        })
        .detach();
    }
    fn smart_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.launch_from_clipboard(InspectMode::Smart, w, cx);
    }
    fn open_custom_download(&self, cx: &mut App) {
        download_window::open_unified_window(download_window::DownloadMode::Custom, None, true, cx);
    }
    fn open_batch_download(&self, cx: &mut App) {
        download_window::open_unified_window(download_window::DownloadMode::Batch, None, true, cx);
    }
    fn close_search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.searching = false;
        self.search_focused = false;
        set(&self.search, String::new(), w, cx);
        w.focus(&self.focus, cx);
        cx.notify();
    }
    fn dismiss(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if cx
            .try_global::<AppController>()
            .is_some_and(|c| c.update_dialog_open)
        {
            cx.defer(updater_ui::close_update_dialog);
            return;
        }
        if self.editing.take().is_none() {
            if !self.error.is_empty() {
                self.error.clear()
            } else if self.notice.take().is_some() {
                // dismissed notice
            } else if self.searching {
                self.close_search(w, cx);
                return;
            } else if self.page == Page::Converter && self.converter.deselect()
                || self.page == Page::Compressor && self.compressor.deselect()
            {
                // closed the tool's settings panel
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
        if let Some(assistant) = &self.assistant {
            // A panel in its own window has fields of that window.
            if cx.global::<AppController>().assistant_window.is_none() {
                assistant.update(cx, |a, cx| a.sync_placeholder(w, cx));
            }
        }
        self.clippy.sync_placeholders(w, cx);
    }
    fn page(&mut self, p: Page, w: &mut Window, cx: &mut Context<Self>) {
        if p == Page::Settings {
            settings_window::open_settings_window(cx);
            return;
        }
        if p != Page::Trimmer
            && let Some(trimmer) = cx.global::<AppController>().trimmer.clone()
        {
            trimmer.update(cx, |t, cx| t.suspend(cx));
        }
        self.page = p;
        self.selected.clear();
        self.selection_anchor = None;
        self.searching = false;
        self.search_focused = false;
        self.filter.reset();
        self.editing = None;
        self.sync_placeholders(w, cx);
        self.mark_seen(cx);
        if p == Page::Trimmer {
            let trimmer = self.trimmer_view(w, cx);
            trimmer.update(cx, |t, cx| t.focus_player(w, cx));
        } else {
            w.focus(&self.focus, cx);
        }
        cx.notify()
    }
    fn trimmer_view(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<trimmer::TrimmerView> {
        let existing = cx.global::<AppController>().trimmer.clone();
        let view = existing.unwrap_or_else(|| {
            let view = cx.new(|cx| trimmer::TrimmerView::new(w, cx));
            cx.global_mut::<AppController>().trimmer = Some(view.clone());
            view
        });
        view.update(cx, |t, cx| t.attach_window(w, cx));
        view
    }
    /// "Trim media" actions: shows the Trimmer with `path` loaded.
    pub(crate) fn open_in_trimmer(
        &mut self,
        path: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.page(Page::Trimmer, w, cx);
        self.trimmer_view(w, cx)
            .update(cx, |t, cx| t.open(path, cx));
    }
    fn new_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        match self.prefs.new_download_behavior {
            NewDownloadBehavior::Ask => {
                download_window::open_unified_window(
                    download_window::DownloadMode::Smart,
                    None,
                    true,
                    cx,
                );
            }
            NewDownloadBehavior::Smart => {
                self.smart_download(w, cx);
            }
            NewDownloadBehavior::Custom => {
                self.open_custom_download(cx);
            }
            NewDownloadBehavior::Batch => {
                self.open_batch_download(cx);
            }
        }
    }
    fn search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            self.page,
            Page::Converter | Page::Compressor | Page::Trimmer
        ) {
            return;
        }
        if self.page == Page::Settings {
            self.page = Page::Downloads
        }
        self.selected.clear();
        self.search_ever_opened = true;
        self.searching = true;
        self.search_focused = true;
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
                  window: &mut Window,
                  cx: &mut Context<gpui_component::menu::PopupMenu>| {
                let w_smart = weak_menu.clone();
                let w_custom = weak_menu.clone();
                let w_batch = weak_menu.clone();
                let batch_label = i18n::t("action-batch-download");
                let menu = menu
                    .min_w(px(260.))
                    .item(
                        PopupMenuItem::element(move |_, _| {
                            library::menu_row(i18n::t("action-smart-download"), "Ctrl+Shift+Z", p)
                        })
                        .icon(icon("zap").small())
                        .accessibility_label(i18n::t("action-smart-download"))
                        .on_click(move |_, w, cx| {
                            let _ = w_smart.update(cx, |s, cx| s.smart_download(w, cx));
                        }),
                    )
                    .item(
                        PopupMenuItem::element(move |_, _| {
                            library::menu_row(i18n::t("action-custom-download"), "Ctrl+Shift+X", p)
                        })
                        .icon(icon("sliders-horizontal").small())
                        .accessibility_label(i18n::t("action-custom-download"))
                        .on_click(move |_, _, cx| {
                            let _ = w_custom.update(cx, |s, cx| s.open_custom_download(cx));
                        }),
                    )
                    .item(
                        PopupMenuItem::element(move |_, _| {
                            library::menu_row(batch_label.clone(), "Ctrl+Shift+C", p)
                        })
                        .icon(icon("layers").small())
                        .accessibility_label(i18n::t("action-batch-download"))
                        .on_click(move |_, _, cx| {
                            let _ = w_batch.update(cx, |s, cx| s.open_batch_download(cx));
                        }),
                    )
                    .separator();
                profile_submenu(menu, weak_menu.clone(), p, window, cx).item(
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
                .child(icon("plus").size(px(12.25)));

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
                    .child(icon("chevron-down").size(px(10.5)).with_spring(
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
                .child(icon("chevron-down").size(px(10.5)).with_spring(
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
                    .child(icon("plus").size(px(12.25)).flex_shrink_0())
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
                    .h(rem_px(20.))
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
            .h(if small {
                Length::from(px(40.))
            } else {
                rem_px(40.).into()
            })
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
            .child(icon(glyph).size(px(14.)).flex_shrink_0())
            .when(selected, |d| d.child(selection_indicator(p)))
            .when_else(
                small,
                |d| {
                    d.justify_center()
                        .tooltip(crate::widgets::tooltip(label.clone()))
                        .when_some(badge_text.clone(), |d, text| {
                            let single = text.len() == 1;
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
                                    .text_size(rem_px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.badge_text)
                                    .child(text),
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
                        let single = text.len() == 1;
                        d.child(
                            row()
                                .flex_shrink_0()
                                .gap(px(3.))
                                .h(rem_px(20.))
                                .min_w(px(20.))
                                .px(px(if single { 0. } else { 6. }))
                                .rounded_full()
                                .justify_center()
                                .bg(p.badge_bg)
                                .font_family(mono_font(cx))
                                .text_size(rem_px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.badge_text)
                                .child(text),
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
        let full_height =
            pages.len() as f32 * 40. * ui_scale() + pages.len().saturating_sub(1) as f32 * 3.;

        let header = row()
            .id(("section-header", id))
            .w_full()
            .flex_shrink_0()
            .h(rem_px(28.))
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
                    .text_size(rem_px(11.))
                    .line_height(rem_px(14.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                icon("chevron-down")
                    .size(px(10.5))
                    .flex_shrink_0()
                    .with_spring(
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
                    ),
            );

        let items: Vec<AnyElement> = pages
            .iter()
            .map(|&pg| self.nav_item(pg, false, expanded, p, cx))
            .collect();

        let body = div()
            .w_full()
            .flex_shrink_0()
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
                    // At rest the items take their natural height, so no rounding of
                    // the computed one can cut the last row's border or corners.
                    if t >= 0.999 {
                        d
                    } else {
                        d.overflow_hidden()
                            .h(px(full_height * t))
                            .opacity(t)
                            .mt(px(-5. * (1. - t)))
                    }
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
        let tools_pages = self.visible_tools();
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
            .w(px(if small { RAIL_SMALL } else { rail_width() }))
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
            Page::Settings | Page::Terminal | Page::Converter | Page::Compressor | Page::Trimmer
        );
        let header_leading: Option<AnyElement> = None;
        let mut header_actions: Vec<AnyElement> = Vec::new();
        // The media tools have nothing to search.
        if !matches!(
            self.page,
            Page::Settings | Page::Converter | Page::Compressor | Page::Trimmer
        ) {
            let reduce = self.prefs.reduce || cx.reduce_motion();
            let anim_reduce = reduce || !self.search_ever_opened;
            let is_searching = self.searching;
            let is_focused = is_searching && self.search_focused;
            let target = if is_searching { 1.0 } else { 0.0 };
            let active_border = if is_focused { p.accent } else { p.line };
            let pill_bg = p.input_bg;
            let icon_color = if !is_searching {
                p.text
            } else if is_focused {
                p.accent
            } else {
                p.dim
            };
            let inner_content = row()
                .flex_1()
                .min_w_0()
                .h_full()
                .items_center()
                .gap(px(2.))
                .pr(px(3.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(mono_font(cx))
                        .text_size(rem_px(SECONDARY))
                        .child(clipboard::input(
                            &self.search,
                            Input::new(&self.search)
                                .small()
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false),
                        )),
                )
                .child(crate::widgets::with_tooltip(
                    "tip-dismiss-search",
                    i18n::t("tip-close-search"),
                    div()
                        .id("dismiss")
                        .size(px(22.))
                        .flex_shrink_0()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_color(p.dim)
                        .hover(|h| h.bg(p.action_hover).text_color(p.text))
                        .active(|h| h.bg(p.action_active).text_color(p.text))
                        .on_click(cx.listener(|s, _, w, cx| s.close_search(w, cx)))
                        .child(icon("x").size(px(12.5))),
                ))
                .with_spring(
                    "header-search-inner-opacity",
                    link_bar_spring(target, anim_reduce),
                    |el, op| el.opacity(op.clamp(0.0, 1.0)),
                );
            let pill = row()
                .relative()
                .h(px(SEARCH_PILL_H))
                .flex_shrink_0()
                .rounded_full()
                .border_1()
                .items_center()
                .overflow_hidden()
                .child(
                    div()
                        .w(px(SEARCH_PILL_COLLAPSED_W - 2.))
                        .h_full()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(is_searching, |d| {
                            d.child(
                                icon("search")
                                    .size(px(HEADER_ACTION_ICON_SIZE))
                                    .text_color(icon_color),
                            )
                        }),
                )
                .child(inner_content)
                .when(!is_searching, |d| {
                    d.child(
                        crate::widgets::with_action_tooltip(
                            "tip-find",
                            i18n::t("tip-search"),
                            &Find,
                            Some("ClipX"),
                            div()
                                .id("find")
                                .size_full()
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_start()
                                .cursor_pointer()
                                .hover(|h| h.bg(p.action_hover))
                                .active(|h| h.bg(p.action_active))
                                .on_click(cx.listener(|s, _, w, cx| s.search(w, cx)))
                                .child(
                                    div()
                                        .w(px(SEARCH_PILL_COLLAPSED_W - 2.))
                                        .h_full()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            icon("search")
                                                .size(px(HEADER_ACTION_ICON_SIZE))
                                                .text_color(p.text),
                                        ),
                                ),
                        )
                        .absolute()
                        .inset_0()
                        .size_full(),
                    )
                })
                .with_spring(
                    "header-search-pill",
                    link_bar_spring(target, anim_reduce),
                    move |d, t| {
                        let clamped = t.clamp(0.0, 1.0);
                        d.w(px(search_pill_width_at(clamped, main_w)))
                            .bg(pill_bg.opacity(clamped))
                            .border_color(active_border.opacity(clamped))
                    },
                );
            header_actions.push(pill.into_any_element());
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
                let filter_trigger = HeaderActionButton::new(
                    "filter",
                    if active_count == 0 {
                        "list-filter"
                    } else {
                        "funnel"
                    },
                    p,
                )
                .active(filters_active);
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

                        // 3. Download status (relevant subset per tab)
                        let states = filter_states_for_page(current_page);
                        if !states.is_empty() {
                            let (group_key, all_key) = if current_page == Page::Downloads {
                                ("filter-group-status", "filter-all-downloads")
                            } else {
                                ("filter-group-state", "filter-all-states")
                            };
                            entries.push(FilterEntry::Separator);
                            entries.push(FilterEntry::Heading {
                                key: group_key,
                                first: false,
                            });
                            entries.push(FilterEntry::Option {
                                label: i18n::t(all_key),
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
                                            .text_size(rem_px(10.))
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
                                            .h(rem_px(26.))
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
                                                    .text_size(rem_px(12.))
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
                            .h(rem_px(26.))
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
                                    .text_size(rem_px(12.))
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
                                .top(px(3.))
                                .right(px(3.))
                                .size(px(7.))
                                .rounded_full()
                                .bg(p.accent),
                        )
                    });
                header_actions.push(filter_btn.into_any_element());
                if current_page == Page::History {
                    let has_history = !page_jobs.is_empty();
                    header_actions.push(
                        crate::widgets::with_tooltip(
                            "tip-clear-history",
                            i18n::t("history-clear-button"),
                            HeaderActionButton::new("clear-history", "eraser", p)
                                .disabled(!has_history)
                                .on_click(
                                    cx.listener(|s, _, w, cx| s.clear_history_confirm(w, cx)),
                                ),
                        )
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
        if self.page == Page::Trimmer
            && let Some(trimmer) = cx.global::<AppController>().trimmer.clone()
        {
            return wrap_page(area.child(div().flex_1().min_h_0().w_full().child(trimmer)));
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
            3 => &mut self.prefs.status_bar.update,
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
            3 => &mut self.prefs.status_bar.show_update,
            _ => &mut self.prefs.status_bar.show_settings,
        };
        if *visible {
            *visible = false;
            self.status_dock_seq = self.status_dock_seq.wrapping_add(1);
            self.save(cx);
        }
    }
    fn status(&self, p: Palette, radii: Corners<Pixels>, cx: &Context<Self>) -> AnyElement {
        let status_label = if self.jobs.iter().any(|j| j.state == State::Downloading) {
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
                    .icon_box(24., 15.)
                    .ghost()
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
        let status_icon = icon(match status_label {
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
        .into_any_element();
        let status_text = match status_label {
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
                            .text_size(rem_px(SECONDARY))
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
                .h(rem_px(24.))
                .px(px(4.))
                .gap(px(5.))
                .items_center()
                .child(icon("arrow-down").size(px(14.)))
                .child(self.total.clone())
                .into_any_element(),
        );
        let update_el = updater_ui::status_bar_update_indicator(p, cx)
            .map(|el| wrap_dock(3, self.prefs.status_bar.update, el));
        let layout = &self.prefs.status_bar;
        let mut left_items: Vec<AnyElement> = Vec::new();
        let mut right_items: Vec<AnyElement> = Vec::new();
        for (visible, dock, el) in [
            (
                layout.show_sidebar
                    && !self.auto_collapsed
                    && self.prefs.navigation_layout == NavigationLayout::Vertical,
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
        if layout.show_update
            && let Some(el) = update_el
        {
            match layout.update {
                StatusDock::Left => left_items.push(el),
                StatusDock::Right => right_items.insert(0, el),
            }
        }

        let w_hide_bar = weak.clone();
        let bar = row()
            .id("status-bar-root")
            .h(rem_px(30.))
            .px_2()
            .gap_2()
            .items_center()
            .border_t_1()
            .border_color(p.line)
            .bg(p.rail)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .font_family(primary_font(cx))
            .text_size(rem_px(SECONDARY))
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
/// The value carried while the edge of the assistant panel is dragged.
struct ResizeAssistant;

/// The header button that opens and closes Clippy, shaped like the Settings button.
fn assistant_toggle(open: bool, p: Palette, cx: &Context<Screen>) -> AnyElement {
    let screen = cx.entity().downgrade();
    design::titlebar_action_btn(
        "assistant-toggle",
        "clippy",
        Some("assistant-toggle"),
        false,
        // Accented while the panel is open.
        if open {
            Palette {
                dim: p.accent,
                text: p.accent,
                ..p
            }
        } else {
            p
        },
        move |w, cx| {
            let _ = screen.update(cx, |s, cx| s.toggle_assistant(w, cx));
        },
    )
    .into_any_element()
}

impl Render for Screen {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let radii = window_frame_radii(w, cx);
        if !self.prefs.clippy.enabled {
            if self.assistant_open {
                self.close_assistant(w, cx);
            }
            assistant_window::close(cx);
        }
        let assistant_w = self.assistant_target_width(w);
        let auto_collapsed =
            f32::from(w.viewport_size().width) - assistant_w < SIDEBAR_AUTO_COLLAPSE_PX;
        self.auto_collapsed = auto_collapsed;
        let small = self.collapsed || auto_collapsed;
        let editing = [
            &self.name,
            &self.rename,
            &self.search,
            &self.accent_input,
            &self.speed_limit_input,
            &self.proxy_input,
            &self.api_port_input,
        ]
        .iter()
        .any(|f| f.read(cx).focus_handle(cx).is_focused(w))
            // Keys typed in Clippy never act on the list behind it.
            || self
                .assistant
                .as_ref()
                .is_some_and(|a| a.read(cx).has_focus(w, cx));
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
        let modal_open = update_modal_open;
        let can_open_with_enter = list_focused
            && !editing
            && !modal_open
            && self.editing.is_none()
            && !self.new_menu_open
            && !self.menubar.is_open()
            && !w.has_active_dialog(cx)
            && self.page != Page::Settings
            && self.prefs.open_on_enter;
        let can_show_props = !editing
            && !modal_open
            && self.editing.is_none()
            && !w.has_active_dialog(cx)
            && self.page != Page::Settings;
        let horizontal = self.prefs.navigation_layout == NavigationLayout::Horizontal;
        if !self.prefs.show_menu_bar && self.menubar.is_open() {
            self.menubar = Default::default();
        }
        // Without client decorations on Linux there is no ClipX title bar to host the menus.
        let has_title_bar = !cfg!(target_os = "linux")
            || matches!(w.window_decorations(), Decorations::Client { .. });
        let menu_bar = self.prefs.show_menu_bar.then(|| self.menu_bar(p, w, cx));
        let (title_menu, loose_menu) = if has_title_bar {
            (menu_bar, None)
        } else {
            (None, menu_bar)
        };
        let rail = self.sidebar(small, p, radii, cx);
        let rail = rail
            .with_spring(
                "rail-width",
                spring(
                    if small { RAIL_SMALL } else { rail_width() },
                    self.prefs.reduce,
                ),
                |d, width| {
                    d.w(px(width.clamp(RAIL_SMALL, rail_width())))
                        .overflow_hidden()
                },
            )
            .into_any_element();
        let rail_w = if horizontal {
            0.
        } else if small {
            RAIL_SMALL
        } else {
            rail_width()
        };
        let main_w = (f32::from(w.viewport_size().width) - rail_w - assistant_w).max(280.);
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
            .text_size(rem_px(BODY))
            .bg(p.bg)
            .text_color(p.text)
            .track_focus(&self.focus)
            .key_context("ClipX")
            .on_action(cx.listener(|s, _: &Dismiss, w, cx| s.dismiss(w, cx)))
            .when(!modal_open, |d| {
                d.on_action(cx.listener(|s, _: &NewDownload, w, cx| s.new_download(w, cx)))
                    .on_action(cx.listener(|s, _: &OpenMenuBar, w, cx| s.toggle_menu_bar(w, cx)))
                    .on_action(cx.listener(|s, _: &SmartDownload, w, cx| s.smart_download(w, cx)))
                    .on_action(
                        cx.listener(|s, _: &CustomDownload, _, cx| s.open_custom_download(cx)),
                    )
                    .on_action(cx.listener(|s, _: &BatchDownload, _, cx| s.open_batch_download(cx)))
                    .on_action(cx.listener(|s, _: &ToggleSidebar, w, cx| s.toggle_sidebar(w, cx)))
                    .on_action(
                        cx.listener(|s, _: &ToggleAssistant, w, cx| s.toggle_assistant(w, cx)),
                    )
                    .on_action(cx.listener(|s, _: &Find, w, cx| s.search(w, cx)))
                    .on_action(cx.listener(|_, _: &Preferences, _, cx| {
                        settings_window::open_settings_window(cx)
                    }))
                    .on_action(cx.listener(|s, _: &NextPage, w, cx| {
                        let next = s.page.next_visible_tools(
                            s.prefs.converter.enabled,
                            s.prefs.compressor.enabled,
                            s.prefs.trimmer.enabled,
                            s.prefs.terminal.show_in_sidebar,
                        );
                        s.page(next, w, cx)
                    }))
                    .on_action(cx.listener(|s, _: &PreviousPage, w, cx| {
                        let prev = s.page.prev_visible_tools(
                            s.prefs.converter.enabled,
                            s.prefs.compressor.enabled,
                            s.prefs.trimmer.enabled,
                            s.prefs.terminal.show_in_sidebar,
                        );
                        s.page(prev, w, cx)
                    }))
            })
            .when(!editing && !modal_open && !self.menubar.is_open(), |d| {
                d.on_action(cx.listener(|s, _: &Rename, w, cx| s.edit(w, cx)))
                    .on_action(cx.listener(|s, _: &Remove, w, cx| s.remove(w, cx)))
                    .on_action(cx.listener(|s, _: &CopyUrl, w, cx| s.copy_selection(w, cx)))
                    .on_action(cx.listener(|s, _: &SelectAllJobs, _, cx| s.select_all(cx)))
                    .on_action(cx.listener(|s, _: &NextJob, _, cx| s.navigate(true, cx)))
                    .on_action(cx.listener(|s, _: &PreviousJob, _, cx| s.navigate(false, cx)))
            })
            .when(can_open_with_enter, |d| {
                d.on_action(cx.listener(|s, _: &OpenSelected, w, cx| {
                    if s.selected.len() == 1
                        && let Some(&id) = s.selected.iter().next()
                    {
                        let key = (
                            if s.page == Page::History {
                                "history"
                            } else {
                                "job"
                            },
                            id,
                        );
                        s.open_completed_job_with_spinner(key, id, w, cx);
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
            .when(has_title_bar, |d| {
                let toggle = self
                    .prefs
                    .clippy
                    .enabled
                    .then(|| assistant_toggle(self.assistant_open, p, cx));
                d.child(title_with_actions(
                    w,
                    p,
                    radii,
                    title_menu,
                    toggle,
                    |_, cx| settings_window::open_settings_window(cx),
                ))
            })
            // Without a ClipX title bar, the button shares a row with the menus.
            .when(
                !has_title_bar && (self.prefs.clippy.enabled || loose_menu.is_some()),
                |d| {
                    d.child(
                        row()
                            .w_full()
                            .px_2()
                            .py_1()
                            .bg(p.rail)
                            .child(div().flex_1().min_w_0().children(loose_menu))
                            .when(self.prefs.clippy.enabled, |d| {
                                d.child(assistant_toggle(self.assistant_open, p, cx))
                            }),
                    )
                },
            )
            .relative()
            .map(|d| {
                let dock = self.assistant_dock(assistant_w, p, cx);
                if horizontal {
                    d.child(self.toolbar(p, cx))
                        .child(div().flex().flex_1().min_h_0().child(main).child(dock))
                } else {
                    d.child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .child(rail)
                            .child(main)
                            .child(dock),
                    )
                }
            })
            .on_drag_move(
                cx.listener(|s, event: &DragMoveEvent<ResizeAssistant>, w, cx| {
                    let dragged = f32::from(event.bounds.right() - event.event.position.x);
                    s.assistant_width = dragged;
                    // Store what is actually shown, so dragging back responds at once.
                    s.assistant_width = s.assistant_target_width(w);
                    cx.notify();
                }),
            )
            .when(self.prefs.status_bar.show_bar, |d| {
                d.child(self.status(p, radii, cx))
            })
            .when(update_modal_open, |d| {
                d.child(self.update_dialog_overlay(p, radii, cx))
            })
            .when_some(theme_transition::driver(cx), |d, el| d.child(el))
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
            count_badge_for_jobs(&jobs, &seen_history, Page::Downloads),
            2
        );
        // Favorites never shows a noisy counter badge
        assert_eq!(
            count_badge_for_jobs(&jobs, &seen_history, Page::Favorites),
            0
        );
        // History counts unseen Completed + Failed + Cancelled
        assert_eq!(count_badge_for_jobs(&jobs, &seen_history, Page::History), 3);

        // Marking History as seen clears its badge
        seen_history.extend([4, 5, 6]);
        assert_eq!(count_badge_for_jobs(&jobs, &seen_history, Page::History), 0);
    }

    #[::core::prelude::v1::test]
    fn removed_type_pages_fall_back_to_downloads() {
        assert_eq!(Page::from_stored_or_default("Video"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("audio"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("Playlists"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("other"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("unknown"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("completed"), Page::Downloads);
        assert_eq!(Page::from_stored_or_default("favorites"), Page::Favorites);
        assert_eq!(Page::from_stored_or_default("History"), Page::History);
        assert_eq!(Page::from_stored_or_default("terminal"), Page::Terminal);
    }

    #[::core::prelude::v1::test]
    fn filter_states_and_reset_respect_page_relevance() {
        assert!(filter_states_for_page(Page::Favorites).is_empty());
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
            Page::History.next_visible_tools(true, true, false, true),
            Page::Converter
        );
        assert_eq!(
            Page::Converter.next_visible_tools(true, true, false, true),
            Page::Compressor
        );
        assert_eq!(
            Page::Compressor.next_visible_tools(true, true, false, true),
            Page::Terminal
        );
        assert_eq!(
            Page::Converter.next_visible_tools(true, true, false, false),
            Page::Compressor
        );
        assert_eq!(
            Page::Compressor.next_visible_tools(true, true, false, false),
            Page::Settings
        );
        assert_eq!(
            Page::History.next_visible_tools(false, false, false, true),
            Page::Terminal
        );
        assert_eq!(
            Page::History.next_visible_tools(false, false, false, false),
            Page::Settings
        );
        assert_eq!(
            Page::Compressor.next_visible_tools(true, true, true, true),
            Page::Trimmer
        );
        assert_eq!(
            Page::Trimmer.next_visible_tools(true, true, true, true),
            Page::Terminal
        );
        assert_eq!(
            Page::Settings.prev_visible_tools(false, true, false, false),
            Page::Compressor
        );
    }

    #[::core::prelude::v1::test]
    fn official_logo_assets_are_embedded_and_intact() {
        for path in ["clipx.svg", "simple.svg"] {
            let bytes = Assets
                .load(path)
                .expect("Assets::load should not error")
                .expect("logo must be embedded in Assets");
            let svg_text = std::str::from_utf8(&bytes).expect("logo must be valid UTF-8");
            assert!(svg_text.starts_with("<svg "), "{path}");
        }
    }

    #[::core::prelude::v1::test]
    fn contextual_search_placeholders_cover_all_pages_in_both_locales() {
        i18n::set_locale(i18n::Locale::EnUs);
        assert_eq!(Page::Downloads.search_placeholder(), "Search downloads");
        assert_eq!(Page::Favorites.search_placeholder(), "Search favorites");
        assert_eq!(Page::History.search_placeholder(), "Search history");
        assert_eq!(Page::Terminal.search_placeholder(), "Search terminal");

        i18n::set_locale(i18n::Locale::PtBr);
        assert_eq!(Page::Downloads.search_placeholder(), "Pesquisar downloads");
        assert_eq!(Page::Favorites.search_placeholder(), "Pesquisar favoritos");
        assert_eq!(Page::History.search_placeholder(), "Pesquisar no histórico");
        assert_eq!(Page::Terminal.search_placeholder(), "Pesquisar no terminal");
    }

    #[::core::prelude::v1::test]
    fn expandable_search_pill_interpolates_without_overshoot_or_clipping() {
        assert_eq!(search_pill_width_at(0.0, 860.), SEARCH_PILL_COLLAPSED_W);
        assert_eq!(search_pill_width_at(1.0, 860.), SEARCH_PILL_EXPANDED_W);
        assert_eq!(search_pill_width_at(-0.5, 860.), SEARCH_PILL_COLLAPSED_W);
        assert_eq!(search_pill_width_at(1.5, 860.), SEARCH_PILL_EXPANDED_W);
        let mid = search_pill_width_at(0.5, 860.);
        assert!(mid > SEARCH_PILL_COLLAPSED_W && mid < SEARCH_PILL_EXPANDED_W);
        // Narrow pane clamps gracefully instead of pushing title or filter button.
        let narrow = search_pill_width_at(1.0, 340.);
        assert!((150. ..SEARCH_PILL_EXPANDED_W).contains(&narrow));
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
