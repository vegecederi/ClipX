mod clipboard;
mod compressor;
mod converter;
mod design;
mod download_window;
mod library;
mod panel;
mod settings;
mod settings_window;
mod terminal;
use clipx_converter::{CompressorClient, CompressorRequest, ConverterClient, ConverterRequest};
use clipx_core::*;
use clipx_downloader::{Client, Event, Request, ToolDiagnostics, media::SmartPlan};
use clipx_platform::TrayEvent;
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
const URL_BAR_INLINE_MIN_W: f32 = 540.;
const URL_BAR_INLINE_SEARCH_MIN_W: f32 = 720.;

fn url_bar_fits_inline(searching: bool, main_w: f32) -> bool {
    main_w
        >= if searching {
            URL_BAR_INLINE_SEARCH_MIN_W
        } else {
            URL_BAR_INLINE_MIN_W
        }
}

actions!(
    clipx,
    [
        NewDownload,
        ToggleSidebar,
        ToggleUrlBar,
        ToggleNotifications,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotificationKind {
    Completed,
    Failed,
    Warning,
    Info,
}

#[derive(Clone, Debug)]
struct NotificationItem {
    id: usize,
    dismissing: bool,
    kind: NotificationKind,
    title_key: &'static str,
    media_name: String,
    timestamp_secs: i64,
    read: bool,
}

impl NotificationItem {
    fn next_id() -> usize {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn from_job(j: &Job) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let (kind, title_key) = match j.state {
            State::Completed => (NotificationKind::Completed, "notif-event-completed"),
            State::Failed => (NotificationKind::Failed, "notif-event-failed"),
            _ => (NotificationKind::Info, "notif-event-info"),
        };
        Self {
            id: Self::next_id(),
            dismissing: false,
            kind,
            title_key,
            media_name: j.name.clone(),
            timestamp_secs: j.meta.completed_at.unwrap_or(now),
            read: false,
        }
    }

    fn custom(kind: NotificationKind, title_key: &'static str, media_name: String) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Self {
            id: Self::next_id(),
            dismissing: false,
            kind,
            title_key,
            media_name,
            timestamp_secs: now,
            read: false,
        }
    }
}

struct AppController {
    tx: async_channel::Sender<Request>,
    converter_tx: async_channel::Sender<ConverterRequest>,
    compressor_tx: async_channel::Sender<CompressorRequest>,
    tool_watch_tx: clipx_downloader::monitor::WatchSender<Vec<clipx_downloader::monitor::Target>>,
    prefs: Settings,
    jobs: Vec<Job>,
    versions: String,
    tools: ToolDiagnostics,
    alerts: Vec<NotificationItem>,
    seen_history: HashSet<i64>,
    window: Option<WindowHandle<Root>>,
    settings_window: Option<WindowHandle<Root>>,
    settings_ui: settings_window::SettingsUiState,
    download_window: Option<WindowHandle<Root>>,
    download_view: Option<WeakEntity<download_window::NewDownloadView>>,
    screen: Option<WeakEntity<Screen>>,
    opening: bool,
    pending_quit_confirm: bool,
    pending_tray_download: Option<InspectMode>,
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
                    let screen_weak = controller.screen.clone();
                    #[cfg(not(target_os = "linux"))]
                    cx.activate(true);
                    if confirm_quit {
                        open_quit_dialog(handle, cx);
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
                    eprintln!("Could not open ClipX window: {e:#}");
                }
            }
        });
    })
    .detach();
}

fn apply_theme_to_app(theme_id: ThemeId, custom_rgb: Option<u32>, active: bool, cx: &mut App) {
    let prev_theme = cx.try_global::<ActiveTheme>().map(|t| t.0);
    let prev_accent = cx.try_global::<AccentOverride>().and_then(|a| a.0);
    let changed = prev_theme != Some(theme_id) || prev_accent != custom_rgb;
    let p = Palette::for_theme(theme_id, custom_rgb);
    cx.set_global(ActiveTheme(theme_id));
    cx.set_global(AccentOverride(custom_rgb));
    Theme::update(cx, |t| {
        t.font_family = UI_FONT.into();
        t.mono_font_family = META_FONT.into();
        t.font_size = px(BODY);
        t.mono_font_size = px(SECONDARY);
        t.motion.duration_fast = Duration::from_millis(120);
        t.motion.duration_normal = Duration::from_millis(160);
        t.motion.duration_slow = Duration::from_millis(240);
        t.window_radius = px(9.);
        t.window_border = if active { p.line } else { p.line.opacity(0.6) };

        // Core surfaces & typography
        t.background = p.bg;
        t.foreground = p.text;
        t.popover = p.popover_bg;
        t.popover_foreground = p.text;
        t.muted = p.badge_bg;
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
        t.sidebar_accent = p.hover;
        t.sidebar_accent_foreground = p.text;

        // Borders, inputs & scrollbars
        t.border = p.line;
        t.input = p.line;
        t.caret = p.accent;
        t.selection = p.selected;
        t.scrollbar = p.scrollbar_track;
        t.scrollbar_thumb = p.scrollbar_thumb;
        t.scrollbar_thumb_hover = p.scrollbar_thumb_hover;

        // Primary, secondary & interactive states
        t.primary = p.accent;
        t.primary_hover = p.accent_hover;
        t.primary_active = p.accent_pressed;
        t.primary_foreground = p.ink;
        t.accent = p.hover;
        t.accent_foreground = p.text;
        t.secondary = p.rail;
        t.secondary_foreground = p.text;
        t.secondary_hover = p.hover;
        t.secondary_active = p.selected;
        t.button_foreground = p.text;
        t.button_hover = p.hover;
        t.button_active = p.selected;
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
    apply_theme_to_app(theme_id, custom_rgb, w.is_window_active(), cx);
    cx.set_reduce_motion(s.reduce);
    if cx.has_global::<AppController>() {
        cx.global_mut::<AppController>().prefs = s.clone();
    }
}

fn dispatch_tray_download(mode: InspectMode, cx: &mut App) {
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
        Event::Tray(TrayEvent::Settings) => {
            settings_window::open_settings_window(cx);
        }
        Event::Tray(TrayEvent::Quit) => {
            request_quit(cx);
        }
        other => {
            let (win_handle, screen_weak) = {
                let c = cx.global_mut::<AppController>();
                match &other {
                    Event::Job(j) => {
                        if matches!(j.state, State::Failed | State::Completed)
                            && !c
                                .jobs
                                .iter()
                                .any(|old| old.id == j.id && old.state == j.state)
                        {
                            c.alerts.insert(0, NotificationItem::from_job(j));
                            c.alerts.truncate(40);
                        }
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

fn finish_compressor_event(cx: &mut App, ev: clipx_converter::CompressorEvent) {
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
            gpui_component::init(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-n", NewDownload, Some("ClipX")),
                KeyBinding::new("ctrl-l", NewDownload, Some("ClipX")),
                KeyBinding::new("ctrl-shift-l", ToggleUrlBar, Some("ClipX")),
                KeyBinding::new("ctrl-shift-n", ToggleNotifications, Some("ClipX")),
                KeyBinding::new("ctrl-b", ToggleSidebar, Some("ClipX")),
                KeyBinding::new("ctrl-f", Find, Some("ClipX")),
                KeyBinding::new("ctrl-,", Preferences, Some("ClipX")),
                KeyBinding::new("escape", Dismiss, Some("ClipX")),
                KeyBinding::new("escape", Dismiss, Some("ClipXInspectModal")),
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
            let init_theme_id = ThemePreference::parse(&client.settings.theme).resolve(true);
            cx.set_global(ActiveTheme(init_theme_id));
            cx.set_global(AccentOverride(parse_hex_color(&client.settings.accent)));
            cx.set_global(AppController {
                tx: client.tx,
                converter_tx: converter.tx,
                compressor_tx: compressor.tx,
                tool_watch_tx,
                prefs: client.settings,
                jobs: client.jobs,
                versions: i18n::t("tool-checking"),
                tools: ToolDiagnostics::default(),
                alerts: vec![],
                seen_history,
                window: None,
                settings_window: None,
                settings_ui: settings_window::SettingsUiState::default(),
                download_window: None,
                download_view: None,
                screen: None,
                opening: false,
                pending_quit_confirm: false,
                pending_tray_download: None,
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
        });
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Page {
    Downloads,
    Queue,
    Completed,
    History,
    Video,
    Audio,
    Playlists,
    Other,
    Converter,
    Compressor,
    Terminal,
    Settings,
}
impl Page {
    pub const ALL: [Self; 12] = [
        Self::Downloads,
        Self::Queue,
        Self::Completed,
        Self::History,
        Self::Video,
        Self::Audio,
        Self::Playlists,
        Self::Other,
        Self::Converter,
        Self::Compressor,
        Self::Terminal,
        Self::Settings,
    ];
    pub const LIBRARY: [Self; 4] = [Self::Downloads, Self::Queue, Self::Completed, Self::History];
    pub const TYPES: [Self; 4] = [Self::Video, Self::Audio, Self::Playlists, Self::Other];
    pub const TOOLS: [Self; 3] = [Self::Converter, Self::Compressor, Self::Terminal];
    pub fn label(self) -> String {
        match self {
            Self::Downloads => i18n::t("nav-downloads"),
            Self::Queue => i18n::t("nav-queue"),
            Self::Completed => i18n::t("nav-completed"),
            Self::History => i18n::t("nav-history"),
            Self::Video => i18n::t("nav-video"),
            Self::Audio => i18n::t("nav-audio"),
            Self::Playlists => i18n::t("nav-playlists"),
            Self::Other => i18n::t("nav-other"),
            Self::Converter => i18n::t("nav-converter"),
            Self::Compressor => i18n::t("nav-compressor"),
            Self::Terminal => i18n::t("nav-terminal"),
            Self::Settings => i18n::t("nav-settings"),
        }
    }
    pub fn search_placeholder_key(self) -> &'static str {
        match self {
            Self::Downloads | Self::Settings => "search-downloads",
            Self::Queue => "search-queue",
            Self::Completed => "search-completed",
            Self::History => "search-history",
            Self::Video => "search-video",
            Self::Audio => "search-audio",
            Self::Playlists => "search-playlists",
            Self::Other => "search-other",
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
            Self::Queue => "list-video",
            Self::Completed => "circle-check",
            Self::History => "rotate-ccw-clock",
            Self::Video => "film",
            Self::Audio => "music",
            Self::Playlists => "list-video",
            Self::Other => "file",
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
    pub fn next_visible(self, terminal_enabled: bool) -> Self {
        self.next_visible_tools(false, terminal_enabled)
    }
    pub fn next_visible_tools(self, converter_enabled: bool, terminal_enabled: bool) -> Self {
        let mut idx = self.index();
        for _ in 0..Self::ALL.len() {
            idx = (idx + 1) % Self::ALL.len();
            let p = Self::ALL[idx];
            if (p == Self::Converter && !converter_enabled)
                || (p == Self::Terminal && !terminal_enabled)
            {
                continue;
            }
            return p;
        }
        Self::Downloads
    }
    #[allow(dead_code)]
    pub fn prev_visible(self, terminal_enabled: bool) -> Self {
        self.prev_visible_tools(false, terminal_enabled)
    }
    pub fn prev_visible_tools(self, converter_enabled: bool, terminal_enabled: bool) -> Self {
        let mut idx = self.index();
        for _ in 0..Self::ALL.len() {
            idx = (idx + Self::ALL.len() - 1) % Self::ALL.len();
            let p = Self::ALL[idx];
            if (p == Self::Converter && !converter_enabled)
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FilterState {
    pub kind: Option<MediaKind>,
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

fn count_badge_for_jobs(
    jobs: &[Job],
    recent_completed: usize,
    seen_history: &HashSet<i64>,
    page: Page,
) -> usize {
    match page {
        Page::Downloads => jobs.iter().filter(|j| j.state.running()).count(),
        Page::Queue => jobs.iter().filter(|j| j.state == State::Queued).count(),
        Page::Completed => recent_completed,
        Page::History => jobs
            .iter()
            .filter(|j| {
                !j.history_hidden
                    && matches!(j.state, State::Completed | State::Failed | State::Cancelled)
                    && !seen_history.contains(&j.id)
            })
            .count(),
        Page::Video => jobs
            .iter()
            .filter(|j| j.state.running() && j.media_kind() == MediaKind::Video)
            .count(),
        Page::Audio => jobs
            .iter()
            .filter(|j| j.state.running() && j.media_kind() == MediaKind::Audio)
            .count(),
        Page::Playlists => jobs
            .iter()
            .filter(|j| j.state.running() && j.playlist)
            .count(),
        Page::Other => jobs
            .iter()
            .filter(|j| j.state.running() && j.media_kind() == MediaKind::Other)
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
    url: Field,
    search: Field,
    playlist_popover_search: Field,
    name: Field,
    rename: Field,
    accent_input: Field,
    speed_limit_input: Field,
    proxy_input: Field,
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
    open_alerts_menu: bool,
    url_bar_expanded: bool,

    recent_completed: usize,
    completed_badge_visible: bool,
    completed_badge_timer: Option<Task<()>>,
    seen_history: HashSet<i64>,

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
    alerts: Vec<NotificationItem>,
    last_clip: String,
    last_auto_read: Option<std::time::Instant>,
    auto_paste: Option<Task<()>>,
}
fn set(field: &Field, value: String, w: &mut Window, cx: &mut App) {
    field.update(cx, |s, cx| s.set_value(value, w, cx))
}
fn focus(field: &Field, w: &mut Window, cx: &mut App) {
    field.update(cx, |s, cx| s.focus(w, cx))
}
impl Screen {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, converter_tx, compressor_tx, prefs, jobs, versions, tools, alerts, seen_history) = {
            let c = cx.global::<AppController>();
            (
                c.tx.clone(),
                c.converter_tx.clone(),
                c.compressor_tx.clone(),
                c.prefs.clone(),
                c.jobs.clone(),
                c.versions.clone(),
                c.tools.clone(),
                c.alerts.clone(),
                c.seen_history.clone(),
            )
        };
        let converter = converter::ConverterUi::new(converter_tx, &prefs);
        let compressor = compressor::CompressorUi::new(compressor_tx);
        let mut field = |s: String| cx.new(|cx| InputState::new(w, cx).placeholder(s));
        let url = field(i18n::t("action-paste-url-placeholder"));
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
        cx.subscribe_in(&url, w, |s, _, ev: &InputEvent, w, cx| match ev {
            InputEvent::PressEnter { .. } => s.inspect(w, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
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
            if w.is_window_active() && s.prefs.clipboard {
                s.paste(true, w, cx)
            } else {
                s.auto_paste = None;
            }
            cx.notify();
        })
        .detach();
        let meters = jobs
            .iter()
            .map(|j| (j.id, cx.new(|_| library::Meter::default())))
            .collect();
        let collapsed = prefs.sidebar_collapsed;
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
            url,
            search,
            playlist_popover_search,
            name,
            rename,
            accent_input,
            speed_limit_input,
            proxy_input,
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
            open_alerts_menu: false,
            url_bar_expanded: false,

            recent_completed: 0,
            completed_badge_visible: false,
            completed_badge_timer: None,
            seen_history,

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
            alerts,
            last_clip: String::new(),
            last_auto_read: None,
            auto_paste: None,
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
            1 => self.prefs.types_expanded = !self.prefs.types_expanded,
            _ => self.prefs.tools_expanded = !self.prefs.tools_expanded,
        }
        self.save(cx);
    }
    pub(crate) fn start_smart_from_media(
        &mut self,
        m: Media,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !m.playlist && is_duplicate_active(&self.jobs, &m.url) {
            self.show_notice(i18n::t("notice-already-active"), w, cx);
            cx.notify();
            return;
        }
        match clipx_downloader::media::smart_plan(&m, &self.prefs) {
            SmartPlan::Ready {
                format_index,
                output,
                name,
            } => {
                let root = if self.prefs.folder.as_os_str().is_empty() {
                    clipx_platform::directories().1
                } else {
                    self.prefs.folder.clone()
                };
                let format = m.formats[format_index].clone();
                let meta = job_meta_from_media(&m, &format);
                let temp_job = Job {
                    format: format.clone(),
                    output: output.clone(),
                    playlist: m.playlist,
                    ..Default::default()
                };
                let folder = self.prefs.destination_for(
                    &root,
                    temp_job.media_kind(),
                    m.playlist.then_some(name.as_str()),
                );
                let _ = std::fs::create_dir_all(&folder);
                let playlist_total = m.entries.len();
                self.send(Request::Add(Box::new(Job {
                    url: m.url,
                    name: name.clone(),
                    folder,
                    thumbnail: self.thumb.clone(),
                    format,
                    output,
                    sub: String::new(),
                    playlist: m.playlist,
                    playlist_total,
                    playlist_selected_count: playlist_total,
                    meta,
                    ..Default::default()
                })));
                self.media = None;
                self.exiting_media = None;
                self.error.clear();
                set(&self.url, String::new(), w, cx);
                self.show_notice(
                    i18n::t_args("download-added-msg", &[("title", name.into())]),
                    w,
                    cx,
                );
                self.page(Page::Downloads, w, cx);
            }
            SmartPlan::Ambiguous(reason) => {
                self.show_notice(reason, w, cx);
                download_window::open_download_window(
                    m,
                    self.thumb.clone(),
                    download_window::WizardStep::Configure,
                    cx,
                );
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
                if matches!(j.state, State::Failed | State::Completed)
                    && !self
                        .jobs
                        .iter()
                        .any(|old| old.id == j.id && old.state == j.state)
                {
                    let item = NotificationItem::from_job(&j);
                    self.alerts.insert(0, item.clone());
                    self.alerts.truncate(40);
                    if cx.has_global::<AppController>() {
                        let c = cx.global_mut::<AppController>();
                        c.alerts = self
                            .alerts
                            .iter()
                            .filter(|item| !item.dismissing)
                            .cloned()
                            .collect();
                    }
                }
                let id = j.id;
                if let Some(old) = self.jobs.iter_mut().find(|x| x.id == id) {
                    if j.state == State::Queued {
                        self.meters
                            .insert(id, cx.new(|_| library::Meter::default()));
                    }
                    *old = *j
                } else {
                    self.jobs.insert(0, *j);
                    self.scroll.scroll_to_item(0, ScrollStrategy::Top);
                    self.meters
                        .insert(id, cx.new(|_| library::Meter::default()));
                }
                if newly_completed {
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
                        m.0 = p;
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
                    NewDownloadBehavior::Smart if !m.playlist => {
                        self.start_smart_from_media(*m, w, cx);
                    }
                    _ => {
                        download_window::open_download_window(
                            *m,
                            PathBuf::new(),
                            download_window::WizardStep::Configure,
                            cx,
                        );
                    }
                }
            }
            Event::PlaylistItem { .. }
            | Event::PlaylistFileDone { .. }
            | Event::PlaylistItemMoved { .. }
            | Event::PlaylistItemFailed(_) => {}
            Event::EntryImage { url, index, path } => {
                download_window::update_entry_thumbnail(&url, index, &path, cx);
            }
            Event::Image(url, path) => {
                download_window::update_thumbnail(&url, &path, cx);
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
                self.alerts.insert(
                    0,
                    NotificationItem::custom(
                        NotificationKind::Failed,
                        "notif-event-failed",
                        e.clone(),
                    ),
                );
                self.alerts.truncate(40);
                if cx.has_global::<AppController>() {
                    cx.global_mut::<AppController>().alerts = self
                        .alerts
                        .iter()
                        .filter(|item| !item.dismissing)
                        .cloned()
                        .collect();
                }
                self.error = e;
                if was_loading {
                    w.focus(&self.focus, cx);
                }
            }
            Event::Versions(v) => self.versions = v,
            Event::Tools(t) => self.tools = t,
            Event::Maintenance { ok, message } => {
                self.alerts.insert(
                    0,
                    NotificationItem::custom(
                        if ok {
                            NotificationKind::Info
                        } else {
                            NotificationKind::Warning
                        },
                        if ok {
                            "notif-event-info"
                        } else {
                            "notif-event-warning"
                        },
                        message.clone(),
                    ),
                );
                self.alerts.truncate(40);
                if cx.has_global::<AppController>() {
                    cx.global_mut::<AppController>().alerts = self
                        .alerts
                        .iter()
                        .filter(|item| !item.dismissing)
                        .cloned()
                        .collect();
                }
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
                if !self.prefs.terminal.enabled {
                    return;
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
        set(&self.url, text.clone(), w, cx);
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
                if text.is_empty() || !clipx_downloader::valid(&text) {
                    if s.page != Page::Downloads {
                        s.page(Page::Downloads, w, cx);
                    }
                    s.focus_url_bar(w, cx);
                    s.show_notice(
                        i18n::t(if text.is_empty() {
                            "notice-clipboard-empty"
                        } else {
                            "notice-clipboard-invalid"
                        }),
                        w,
                        cx,
                    );
                    cx.notify();
                    return;
                }
                s.start_inspect_url(text, mode, w, cx);
            });
        })
        .detach();
    }
    fn unified_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.launch_from_clipboard(InspectMode::Unified, w, cx);
    }
    #[allow(dead_code)]
    fn smart_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.launch_from_clipboard(InspectMode::Smart, w, cx);
    }
    #[allow(dead_code)]
    fn custom_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.launch_from_clipboard(InspectMode::Manual, w, cx);
    }
    fn paste(&mut self, automatic: bool, w: &mut Window, cx: &mut Context<Self>) {
        if automatic {
            if self
                .last_auto_read
                .is_some_and(|last| last.elapsed() < Duration::from_millis(500))
            {
                return;
            }
            self.last_auto_read = Some(std::time::Instant::now());
        }
        let Some(read) = clipboard::read(cx, automatic) else {
            return;
        };
        let task = cx.spawn_in(w, async move |this, cx| {
            let Some(text) = read.await else { return };
            let text = text.trim().to_owned();
            if !text.is_empty() {
                let _ = this.update_in(cx, |s, w, cx| {
                    if automatic && (!w.is_window_active() || !s.prefs.clipboard) {
                        return;
                    }
                    if automatic
                        && (!clipx_downloader::valid(&text)
                            || s.last_clip == text
                            || s.loading
                            || s.media.is_some()
                            || !s.url.read(cx).value().is_empty())
                    {
                        return;
                    }
                    s.last_clip = text.clone();
                    if s.page == Page::Settings {
                        s.page = Page::Downloads;
                    }
                    set(&s.url, text, w, cx);
                    s.focus_url_bar(w, cx);
                    cx.notify()
                });
            }
        });
        if automatic {
            self.auto_paste = Some(task);
        } else {
            task.detach();
        }
    }
    fn inspect(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().trim().to_owned();
        if url.is_empty() || !clipx_downloader::valid(&url) {
            self.focus_url_bar(w, cx);
            self.show_notice(
                i18n::t(if url.is_empty() {
                    "notice-clipboard-empty"
                } else {
                    "notice-clipboard-invalid"
                }),
                w,
                cx,
            );
            cx.notify();
            return;
        }
        self.start_inspect_url(url, InspectMode::Unified, w, cx);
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
            } else if self.page == Page::Downloads
                && self.url_bar_expanded
                && !self.is_url_bar_inline(w)
            {
                self.url_bar_expanded = false;
            } else {
                self.selected.clear();
                self.selection_anchor = None;
            }
        }
        w.focus(&self.focus, cx);
        cx.notify()
    }
    pub(crate) fn sync_placeholders(&self, w: &mut Window, cx: &mut Context<Self>) {
        self.url.update(cx, |s, cx| {
            s.set_placeholder(i18n::t("action-paste-url-placeholder"), w, cx)
        });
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
    fn main_content_width(&self, w: &Window) -> f32 {
        let auto_collapsed = w.viewport_size().width < px(SIDEBAR_AUTO_COLLAPSE_PX);
        let small = self.collapsed || auto_collapsed;
        let rail_w = if small { RAIL_SMALL } else { RAIL_W };
        (f32::from(w.viewport_size().width) - rail_w).max(280.)
    }
    fn is_url_bar_inline(&self, w: &Window) -> bool {
        url_bar_fits_inline(self.searching, self.main_content_width(w))
    }
    fn focus_url_bar(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.is_url_bar_inline(w) {
            self.url_bar_expanded = true;
        }
        focus(&self.url, w, cx);
        cx.notify();
    }
    fn url_bar_element(
        &self,
        inline: bool,
        main_w: f32,
        p: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let detected_url_platform = detect_platform(&self.url.read(cx).value());
        let url_leading_icon = match detected_url_platform {
            Some(info) => Icon::default()
                .path(info.icon_path)
                .size(px(18.))
                .text_color(p.accent),
            None => icon("link").size(px(16.)).text_color(p.dim),
        };
        let inline_w = if self.searching {
            (main_w - 450.).clamp(220., 360.)
        } else {
            (main_w - 260.).clamp(220., 360.)
        };
        row()
            .id("url-bar")
            .hover(|d| d.border_color(p.dim))
            .in_focus(|d| d.border_color(p.accent))
            .when(inline, |d| {
                d.w(px(inline_w)).flex_shrink_0().h(px(34.)).mr_1().bg(p.bg)
            })
            .when(!inline, |d| {
                d.mx_5().my_2().h(px(38.)).flex_shrink_0().bg(p.rail)
            })
            .px_2()
            .gap_1()
            .rounded(px(6.))
            .border_1()
            .border_color(p.line)
            .child(url_leading_icon)
            .child(
                div().flex_1().min_w_0().child(clipboard::input(
                    &self.url,
                    Input::new(&self.url)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false),
                )),
            )
            .child(
                tool("paste", "clipboard-paste", i18n::t("tip-paste-url"))
                    .on_click(cx.listener(|s, _, w, cx| s.paste(false, w, cx))),
            )
            .child(div().h(px(18.)).w(px(1.)).bg(p.line))
            .when_else(
                self.loading,
                |d| {
                    d.child(
                        tool("stop", "x", i18n::t("tip-cancel-lookup"))
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    )
                },
                |d| {
                    d.child(
                        tool("go", "arrow-right", i18n::t("tip-fetch-metadata"))
                            .on_click(cx.listener(|s, _, w, cx| s.inspect(w, cx))),
                    )
                },
            )
    }
    fn new_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.page != Page::Downloads {
            self.page(Page::Downloads, w, cx);
        }
        self.focus_url_bar(w, cx);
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
        if small {
            return div()
                .id("new-main-compact")
                .size(px(36.))
                .mx_auto()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(p.accent)
                .text_color(p.ink)
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus(|d| d.border_1().border_color(p.text))
                .tooltip(|w, cx| {
                    gpui_component::tooltip::Tooltip::new(i18n::t("action-new-download"))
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
                .on_click(cx.listener(|s, _, w, cx| s.custom_download(w, cx)))
                .on_key_down(cx.listener(|s, ev: &KeyDownEvent, w, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        s.custom_download(w, cx);
                    }
                }))
                .child(icon("plus").small())
                .with_spring(
                    "new-main-compact-fade",
                    spring(
                        if self.pressed_new_main {
                            0.78
                        } else if self.hovered_new_main {
                            0.90
                        } else {
                            1.0
                        },
                        reduce,
                    ),
                    |d, t| d.opacity(t.clamp(0.75, 1.0)),
                )
                .into_any_element();
        }

        let weak_menu = cx.weak_entity();
        let weak_open = cx.weak_entity();
        let menu_open = self.new_menu_open;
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
                        gpui_component::tooltip::Tooltip::new(i18n::t("action-new-download"))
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
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
            let w_smart = weak_menu.clone();
            let w_custom = weak_menu.clone();
            let batch_label = i18n::t("action-batch-download");
            let batch_soon = i18n::t("action-batch-download-soon");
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
                        .on_click(move |_, w, cx| {
                            let _ = w_custom.update(cx, |s, cx| s.custom_download(w, cx));
                        }),
                )
                .separator()
                .item(
                    PopupMenuItem::element(move |_, _| {
                        row()
                            .id("new-menu-batch-disabled")
                            .w_full()
                            .justify_between()
                            .gap_3()
                            .text_color(p.dim.opacity(0.5))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(p.dim.opacity(0.5))
                                    .child(batch_label.clone()),
                            )
                            .tooltip({
                                let value = batch_soon.clone();
                                move |w, cx| {
                                    gpui_component::tooltip::Tooltip::new(value.clone())
                                        .build(w, cx)
                                }
                            })
                    })
                    .icon(icon("layers").small().text_color(p.dim.opacity(0.5)))
                    .disabled(true),
                )
        })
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
                        gpui_component::tooltip::Tooltip::new(i18n::t("action-custom-download"))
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
                    .on_click(cx.listener(|s, _, w, cx| s.custom_download(w, cx)))
                    .on_key_down(cx.listener(|s, ev: &KeyDownEvent, w, cx| {
                        if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                            s.custom_download(w, cx);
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
                        .tooltip({
                            let tip = label.clone();
                            move |w, cx| {
                                gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                            }
                        })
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
                                    .font_family(META_FONT)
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
                                        .font_family(META_FONT)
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
                    .font_family(META_FONT)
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
    fn sidebar(&self, small: bool, p: Palette, cx: &Context<Self>) -> Div {
        let tools_pages: Vec<Page> = Page::TOOLS
            .iter()
            .copied()
            .filter(|&pg| match pg {
                Page::Converter => self.prefs.converter.enabled,
                Page::Terminal => self.prefs.terminal.enabled,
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
                .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.line))
                .children(
                    Page::TYPES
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
                .child(self.nav_section(
                    1,
                    i18n::t("nav-section-types").to_uppercase(),
                    &Page::TYPES,
                    self.prefs.types_expanded,
                    p,
                    cx,
                ))
                .when(has_tools, |d| {
                    d.child(self.nav_section(
                        2,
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
            // Scrollable center region: LIBRARY, TYPES & optional TOOLS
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
        let url_bar_inline =
            current_page == Page::Downloads && url_bar_fits_inline(self.searching, main_w);
        let mut header_actions: Vec<AnyElement> = Vec::new();
        if url_bar_inline {
            header_actions.push(self.url_bar_element(true, main_w, p, cx).into_any_element());
        }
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
                    tool("dismiss", "x", i18n::t("tip-close-search"))
                        .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx)))
                        .into_any_element(),
                );
            } else {
                header_actions.push(
                    tool("find", "search", i18n::t("tip-search"))
                        .on_click(cx.listener(|s, _, w, cx| s.search(w, cx)))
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
                let weak_filter_open = cx.weak_entity();
                let filter_btn = div()
                    .relative()
                    .flex_shrink_0()
                    .child(
                        Button::new("filter")
                            .ghost()
                            .small()
                            .icon(icon(if active_count == 0 {
                                "list-filter"
                            } else {
                                "funnel"
                            }))
                            .when(!filter_open, |b| b.tooltip(i18n::t("action-filter")))
                            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                                let f = active_filter.clone();
                                let w_base = weak.clone();
                                // 1. Media type (only on mixed-type pages)
                                if matches!(
                                    current_page,
                                    Page::Downloads | Page::Queue | Page::Completed | Page::History
                                ) {
                                    menu = menu.label(i18n::t("filter-group-type"));
                                    for (val, label) in [
                                        (None, i18n::t("filter-all-types")),
                                        (Some(MediaKind::Video), i18n::t("nav-video")),
                                        (Some(MediaKind::Audio), i18n::t("nav-audio")),
                                        (Some(MediaKind::Other), i18n::t("nav-other")),
                                    ] {
                                        let w = w_base.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new(label)
                                                .checked(f.kind == val)
                                                .on_click(move |_, _, cx| {
                                                    let _ = w.update(cx, |s, cx| {
                                                        s.filter.kind = val;
                                                        s.selected.clear();
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    menu = menu.separator();
                                }

                                // 2. File format (when multiple formats exist or filter active)
                                if formats.len() > 1 || f.format.is_some() {
                                    menu = menu.label(i18n::t("filter-group-format"));
                                    let w = w_base.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new(i18n::t("filter-all-formats"))
                                            .checked(f.format.is_none())
                                            .on_click(move |_, _, cx| {
                                                let _ = w.update(cx, |s, cx| {
                                                    s.filter.format = None;
                                                    s.selected.clear();
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                    for fmt in &formats {
                                        let w = w_base.clone();
                                        let val = fmt.to_ascii_lowercase();
                                        let checked = f.format.as_deref() == Some(val.as_str());
                                        menu = menu.item(
                                            PopupMenuItem::new(fmt.clone())
                                                .checked(checked)
                                                .on_click(move |_, _, cx| {
                                                    let _ = w.update(cx, |s, cx| {
                                                        s.filter.format = Some(val.clone());
                                                        s.selected.clear();
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    menu = menu.separator();
                                }

                                // 3. Download state (relevant subset per page)
                                let states: &[State] = match current_page {
                                    Page::Completed => &[],
                                    Page::Queue => {
                                        &[State::Queued, State::Paused, State::Interrupted]
                                    }
                                    Page::History => {
                                        &[State::Completed, State::Failed, State::Cancelled]
                                    }
                                    _ => &[
                                        State::Queued,
                                        State::Downloading,
                                        State::Processing,
                                        State::Paused,
                                        State::Completed,
                                        State::Failed,
                                        State::Cancelled,
                                    ],
                                };
                                if !states.is_empty() {
                                    menu = menu.label(i18n::t("filter-group-state"));
                                    let w = w_base.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new(i18n::t("filter-all-states"))
                                            .checked(f.state.is_none())
                                            .on_click(move |_, _, cx| {
                                                let _ = w.update(cx, |s, cx| {
                                                    s.filter.state = None;
                                                    s.selected.clear();
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                    for &st in states {
                                        let w = w_base.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new(state_label(st))
                                                .checked(f.state == Some(st))
                                                .on_click(move |_, _, cx| {
                                                    let _ = w.update(cx, |s, cx| {
                                                        s.filter.state = Some(st);
                                                        s.selected.clear();
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    menu = menu.separator();
                                }

                                // 4. Source platform (dynamic)
                                if platforms.len() > 1 || f.platform.is_some() {
                                    menu = menu.label(i18n::t("filter-group-platform"));
                                    let w = w_base.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new(i18n::t("filter-all-platforms"))
                                            .checked(f.platform.is_none())
                                            .on_click(move |_, _, cx| {
                                                let _ = w.update(cx, |s, cx| {
                                                    s.filter.platform = None;
                                                    s.selected.clear();
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                    for plat in &platforms {
                                        let w = w_base.clone();
                                        let val = plat.clone();
                                        let checked = f.platform.as_deref() == Some(val.as_str());
                                        menu = menu.item(
                                            PopupMenuItem::new(plat.clone())
                                                .checked(checked)
                                                .on_click(move |_, _, cx| {
                                                    let _ = w.update(cx, |s, cx| {
                                                        s.filter.platform = Some(val.clone());
                                                        s.selected.clear();
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    menu = menu.separator();
                                }

                                // 5. Resolution (hidden on Audio page)
                                if current_page != Page::Audio
                                    && (resolutions.len() > 1 || f.resolution.is_some())
                                {
                                    menu = menu.label(i18n::t("filter-group-resolution"));
                                    let w = w_base.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new(i18n::t("filter-all-resolutions"))
                                            .checked(f.resolution.is_none())
                                            .on_click(move |_, _, cx| {
                                                let _ = w.update(cx, |s, cx| {
                                                    s.filter.resolution = None;
                                                    s.selected.clear();
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                    for &h in &resolutions {
                                        let w = w_base.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new(format!("{h}p"))
                                                .checked(f.resolution == Some(h))
                                                .on_click(move |_, _, cx| {
                                                    let _ = w.update(cx, |s, cx| {
                                                        s.filter.resolution = Some(h);
                                                        s.selected.clear();
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    menu = menu.separator();
                                }

                                // 5b. History period filter (History page only)
                                if current_page == Page::History {
                                    menu = menu.label(i18n::t("filter-group-period"));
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
                                        let w = w_base.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new(label)
                                                .checked(f.period == val)
                                                .on_click(move |_, _, cx| {
                                                    let _ = w.update(cx, |s, cx| {
                                                        s.filter.period = val;
                                                        s.selected.clear();
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    menu = menu.separator();
                                }

                                // 6. Sort by & Direction
                                menu = menu.label(i18n::t("filter-group-sort"));
                                for (key, label) in [
                                    (SortKey::Added, i18n::t("filter-sort-added")),
                                    (SortKey::Name, i18n::t("filter-sort-name")),
                                    (SortKey::Size, i18n::t("filter-sort-size")),
                                    (SortKey::Duration, i18n::t("filter-sort-duration")),
                                ] {
                                    let w = w_base.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new(label).checked(f.sort == key).on_click(
                                            move |_, _, cx| {
                                                let _ = w.update(cx, |s, cx| {
                                                    s.filter.sort = key;
                                                    cx.notify();
                                                });
                                            },
                                        ),
                                    );
                                }
                                menu = menu.separator();
                                for (asc, label) in [
                                    (true, i18n::t("filter-order-asc")),
                                    (false, i18n::t("filter-order-desc")),
                                ] {
                                    let w = w_base.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new(label)
                                            .checked(f.ascending == asc)
                                            .on_click(move |_, _, cx| {
                                                let _ = w.update(cx, |s, cx| {
                                                    s.filter.ascending = asc;
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                }

                                // 7. Reset filters
                                if !f.is_default() {
                                    let w = w_base.clone();
                                    menu = menu.separator().item(
                                        PopupMenuItem::new(i18n::t("filter-reset"))
                                            .icon(icon("rotate-ccw").small())
                                            .on_click(move |_, _, cx| {
                                                let _ = w.update(cx, |s, cx| {
                                                    s.filter.reset();
                                                    s.selected.clear();
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                }
                                menu
                            })
                            .on_open_change(move |open, _, cx| {
                                let _ = weak_filter_open.update(cx, |s, cx| {
                                    s.open_filter_menu = *open;
                                    cx.notify();
                                });
                            }),
                    )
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
                if current_page == Page::Downloads && !url_bar_fits_inline(self.searching, main_w) {
                    let expanded = self.url_bar_expanded;
                    header_actions.push(
                        tool(
                            "toggle-url-bar",
                            "link",
                            i18n::t(if expanded {
                                "tip-hide-link-bar"
                            } else {
                                "tip-show-link-bar"
                            }),
                        )
                        .when(expanded, |b| b.bg(p.selected).text_color(p.accent))
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.url_bar_expanded = !s.url_bar_expanded;
                            if s.url_bar_expanded {
                                focus(&s.url, w, cx);
                            } else {
                                w.focus(&s.focus, cx);
                            }
                            cx.notify();
                        }))
                        .into_any_element(),
                    );
                }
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
        let header = page_header(self.page.label(), p, header_actions);
        let mut area = col().flex_1().min_h_0().w_full().overflow_hidden();
        if current_page == Page::Downloads && !url_bar_inline {
            let expanded = self.url_bar_expanded;
            let drawer = self.url_bar_element(false, main_w, p, cx);
            area = area.child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .overflow_hidden()
                    .relative()
                    .bg(p.bg)
                    .child(drawer)
                    .when(!expanded, |d| {
                        d.child(div().absolute().size_full().block_mouse_except_scroll())
                    })
                    .with_spring(
                        ("url-bar-vis", 0usize),
                        link_bar_spring(if expanded { 1. } else { 0. }, self.prefs.reduce),
                        move |d, t| {
                            let t = t.clamp(0., 1.);
                            d.h(px(54. * t))
                                .opacity(t)
                                .when(t > 0.05, |d| d.border_b_1().border_color(p.line))
                        },
                    ),
            );
        }
        if !self.error.is_empty() {
            area = area.child(
                row()
                    .px_5()
                    .pt_3()
                    .pb_2()
                    .flex_shrink_0()
                    .text_color(p.bad)
                    .child(div().flex_1().min_w_0().child(self.error.clone()))
                    .child(
                        tool("error", "x", i18n::t("tip-dismiss"))
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    ),
            )
        } else if let Some(notice) = &self.notice {
            let is_smart_notice =
                self.inspect_mode == InspectMode::Smart || self.smart_url.is_some();
            if is_smart_notice {
                let smart_lbl = i18n::t("action-smart-download");
                let light = !p.is_dark;
                let reduce = self.prefs.reduce;
                let title_el = if self.loading && !reduce {
                    smart_gradient_label(&smart_lbl, light, 0.0)
                        .font_weight(FontWeight::MEDIUM)
                        .with_animation(
                            "smart-notice-shimmer",
                            Animation::new(Duration::from_millis(1600)).repeat(),
                            move |_, delta| smart_gradient_label(&smart_lbl, light, delta),
                        )
                        .into_any_element()
                } else {
                    smart_gradient_label(&smart_lbl, light, 0.0)
                        .font_weight(FontWeight::MEDIUM)
                        .into_any_element()
                };
                area = area.child(
                    row()
                        .px_5()
                        .pt_3()
                        .pb_2()
                        .flex_shrink_0()
                        .gap_2()
                        .child(smart_glow_zap(
                            "notice-smart-zap",
                            light,
                            self.loading,
                            reduce,
                        ))
                        .child(title_el)
                        .child(caption("·", p))
                        .child(caption(format!("{}…", i18n::t("status-extracting")), p).flex_1())
                        .child(
                            tool("dismiss-notice", "x", i18n::t("tip-dismiss"))
                                .xsmall()
                                .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                        ),
                );
            } else {
                area = area.child(
                    row()
                        .px_5()
                        .pt_3()
                        .pb_2()
                        .flex_shrink_0()
                        .gap_2()
                        .text_color(p.dim)
                        .child(icon("zap").xsmall().text_color(p.accent))
                        .child(caption(notice.clone(), p).flex_1())
                        .child(
                            tool("dismiss-notice", "x", i18n::t("tip-dismiss"))
                                .xsmall()
                                .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                        ),
                );
            }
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
    fn set_notifications_open(&mut self, next_open: bool, cx: &mut Context<Self>) {
        let was_open = self.open_alerts_menu;
        self.open_alerts_menu = next_open;
        if was_open && !next_open {
            for a in &mut self.alerts {
                a.read = true;
            }
            if cx.has_global::<AppController>() {
                for a in &mut cx.global_mut::<AppController>().alerts {
                    a.read = true;
                }
            }
        }
        cx.notify();
    }
    fn dismiss_notification(&mut self, id: usize, cx: &mut Context<Self>) {
        let Some(item) = self
            .alerts
            .iter_mut()
            .find(|item| item.id == id && !item.dismissing)
        else {
            return;
        };
        item.read = true;
        item.dismissing = true;
        if cx.has_global::<AppController>() {
            cx.global_mut::<AppController>()
                .alerts
                .retain(|item| item.id != id);
        }
        if self.prefs.reduce {
            self.alerts.retain(|item| item.id != id);
        } else {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(240))
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.alerts.retain(|item| item.id != id);
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }
    fn toggle_notifications(&mut self, cx: &mut Context<Self>) {
        self.set_notifications_open(!self.open_alerts_menu, cx);
    }
    fn titlebar_notifications_control(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let open = self.open_alerts_menu;
        let unread_count = self.alerts.iter().filter(|a| !a.read).count();
        let items = self.alerts.clone();
        let weak_open = cx.weak_entity();
        let weak_clear = cx.weak_entity();
        let reduce = self.prefs.reduce;
        let trigger = MenuTrigger::new(
            div()
                .id("tb-notifications-btn")
                .relative()
                .size(px(26.))
                .rounded(px(6.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(if open { p.text } else { p.dim })
                .bg(if open {
                    p.selected
                } else {
                    gpui::transparent_black()
                })
                .hover(|d| d.bg(p.hover).text_color(p.text))
                .active(|d| d.bg(p.selected).text_color(p.text))
                // Prevent TitleBar drag without stopping propagation so Popover's own
                // mouse_down handler receives the press and applies its
                // `if state.is_open() == open` guard against click-outside races.
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.prevent_default();
                })
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .when(!open, |d| {
                    d.tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new(i18n::t("tip-titlebar-notifications"))
                            .build(w, cx)
                    })
                })
                .child(icon("bell").size(px(14.)))
                .when(unread_count > 0, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(4.))
                            .right(px(4.))
                            .size(px(7.))
                            .rounded_full()
                            .bg(p.accent)
                            .border_1()
                            .border_color(p.rail),
                    )
                }),
        );

        let warn_color: Hsla = p.warn;
        gpui_component::popover::Popover::new("tb-notifications-popover")
            .appearance(false)
            .anchor(Anchor::TopRight)
            .offset(px(6.))
            .overlay_closable(true)
            .open(open)
            .on_open_change(move |is_open, _, cx| {
                let _ = weak_open.update(cx, |s, cx| {
                    s.set_notifications_open(*is_open, cx);
                });
            })
            .trigger(trigger)
            .content(move |_pop_state, _w, _cx| {
                let has_items = !items.is_empty();
                let wc = weak_clear.clone();
                let count = items.len();
                let list_body: AnyElement = if !has_items {
                    col()
                        .w_full()
                        .py_8()
                        .px_4()
                        .gap_2()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .size(px(36.))
                                .rounded_full()
                                .bg(p.hover)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(p.dim)
                                .child(icon("bell").size(px(16.))),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .child(i18n::t("notifications-empty-title")),
                        )
                        .child(
                            caption(i18n::t("notifications-empty-desc"), p)
                                .text_size(px(11.5))
                                .text_color(p.dim),
                        )
                        .into_any_element()
                } else {
                    let list_el = div()
                        .id("notif-pop-list")
                        .flex()
                        .flex_col()
                        .w_full()
                        .children(items.iter().map(|item| {
                            let id = item.id;
                            let dismiss = wc.clone();
                            let keyboard = wc.clone();
                            let label = i18n::t("tip-dismiss-notification");
                            let closing = item.dismissing;
                            let group = SharedString::from(format!("notif-{id}"));
                            let (glyph, tint) = match item.kind {
                                NotificationKind::Completed => ("circle-check", p.ok),
                                NotificationKind::Failed => ("circle-x", p.bad),
                                NotificationKind::Warning => ("triangle-alert", warn_color),
                                NotificationKind::Info => ("info", p.accent),
                            };
                            let local_ts = clipx_platform::utc_to_local_secs(item.timestamp_secs);
                            let sod = local_ts.rem_euclid(86_400);
                            let clock = if item.timestamp_secs > 0 {
                                format!("{:02}:{:02}", sod / 3600, (sod % 3600) / 60)
                            } else {
                                String::new()
                            };
                            let is_unread = !item.read;
                            let content = row()
                                .id(("notif-row", id))
                                .group(group.clone())
                                .w_full()
                                .flex_shrink_0()
                                .px(px(10.))
                                .py(px(8.))
                                .gap(px(10.))
                                .rounded(px(7.))
                                .items_start()
                                .when(is_unread, |d| d.bg(p.accent.opacity(0.08)))
                                .hover(|d| d.bg(p.hover))
                                .child(
                                    div()
                                        .pt(px(2.))
                                        .flex_shrink_0()
                                        .text_color(tint)
                                        .child(icon(glyph).size(px(15.))),
                                )
                                .child(
                                    col()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(2.))
                                        .child(
                                            row()
                                                .w_full()
                                                .min_w_0()
                                                .gap(px(6.))
                                                .items_center()
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .truncate()
                                                        .text_size(px(12.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.text)
                                                        .child(i18n::t(item.title_key)),
                                                )
                                                .when(!clock.is_empty(), |d| {
                                                    d.child(
                                                        caption(clock, p)
                                                            .flex_shrink_0()
                                                            .text_size(px(11.))
                                                            .text_color(p.dim),
                                                    )
                                                })
                                                .when(is_unread, |d| {
                                                    d.child(
                                                        div()
                                                            .size(px(6.))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .bg(p.accent),
                                                    )
                                                }),
                                        )
                                        .when(!item.media_name.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .w_full()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_size(px(12.))
                                                    .text_color(p.dim)
                                                    .child(item.media_name.clone()),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .id(("notif-dismiss", id))
                                        .focusable()
                                        .tab_stop(true)
                                        .aria_label(label.clone())
                                        .size(px(20.))
                                        .rounded(px(5.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .text_color(p.dim)
                                        .opacity(0.)
                                        .group_hover(group, |d| d.opacity(1.))
                                        .focus(|d| d.opacity(1.).bg(p.selected))
                                        .hover(|d| d.bg(p.selected).text_color(p.text))
                                        .tooltip(move |w, cx| {
                                            gpui_component::tooltip::Tooltip::new(label.clone())
                                                .build(w, cx)
                                        })
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            let _ = dismiss
                                                .update(cx, |s, cx| s.dismiss_notification(id, cx));
                                        })
                                        .on_key_down(move |ev, _, cx| {
                                            if matches!(
                                                ev.keystroke.key.as_str(),
                                                "enter" | "space"
                                            ) {
                                                cx.stop_propagation();
                                                let _ = keyboard.update(cx, |s, cx| {
                                                    s.dismiss_notification(id, cx)
                                                });
                                            }
                                        })
                                        .child(icon("x").size(px(13.))),
                                );
                            div()
                                .w_full()
                                .flex_shrink_0()
                                .overflow_hidden()
                                .child(content)
                                .with_spring(
                                    ("notif-collapse", id),
                                    section_spring(if closing { 0. } else { 1. }, reduce),
                                    |d, t| {
                                        let t = t.clamp(0., 1.);
                                        d.max_h(px(60. * t)).mb(px(2. * t)).opacity(t)
                                    },
                                )
                        }));
                    if count > 5 {
                        list_el
                            .max_h(px(340.))
                            .overflow_y_scrollbar()
                            .into_any_element()
                    } else {
                        list_el.into_any_element()
                    }
                };

                // Single unified Zed-style surface
                div()
                    .w(px(360.))
                    .max_w(px(380.))
                    .p_2()
                    .gap_2()
                    .flex()
                    .flex_col()
                    .rounded(px(10.))
                    .bg(p.rail)
                    .border_1()
                    .border_color(p.line)
                    .shadow_lg()
                    .child(
                        row()
                            .w_full()
                            .flex_shrink_0()
                            .px_2()
                            .pt(px(2.))
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(i18n::t("notifications-title")),
                            )
                            .child(
                                Button::new("notif-clear-all")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!has_items)
                                    .label(i18n::t("notifications-clear-all"))
                                    .on_click(move |_, _, cx| {
                                        if !has_items {
                                            return;
                                        }
                                        let _ = wc.update(cx, |s, cx| {
                                            s.alerts.clear();
                                            if cx.has_global::<AppController>() {
                                                cx.global_mut::<AppController>().alerts.clear();
                                            }
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    .child(div().w_full().h(px(1.)).bg(p.line.opacity(0.65)))
                    .child(list_body)
            })
            .into_any_element()
    }
    fn metadata_overlay(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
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
        let is_smart = self.inspect_mode == InspectMode::Smart;
        let is_pl = is_playlist_url(url);
        let light = !p.is_dark;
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
                    .bg(if is_smart {
                        linear_gradient(
                            90.0,
                            linear_color_stop(smart_gradient_color(0.0, light), 0.0),
                            linear_color_stop(smart_gradient_color(1.0, light), 1.0),
                        )
                    } else {
                        p.accent.into()
                    })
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
                    .child(
                        tool("close-inspect", "x", i18n::t("action-close"))
                            .xsmall()
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    ),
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
                            .child(if let Some(info) = platform_info {
                                Icon::default()
                                    .path(info.icon_path)
                                    .size(px(20.))
                                    .flex_shrink_0()
                                    .text_color(if is_smart {
                                        smart_gradient_color(0.5, light)
                                    } else {
                                        p.accent
                                    })
                                    .into_any_element()
                            } else if is_smart {
                                smart_glow_zap("overlay-smart-zap", light, true, reduce)
                            } else {
                                icon("link")
                                    .size(px(18.))
                                    .flex_shrink_0()
                                    .text_color(p.accent)
                                    .into_any_element()
                            })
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
                .tooltip(i18n::t(if self.collapsed {
                    "statusbar-expand-sidebar-tooltip"
                } else {
                    "statusbar-collapse-sidebar-tooltip"
                }))
                .on_click(cx.listener(|s, _, w, cx| s.toggle_sidebar(w, cx)))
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
                let smart_lbl = i18n::t("action-smart-download");
                let light = !p.is_dark;
                let reduce = self.prefs.reduce;
                let title_el = if !reduce {
                    smart_gradient_label(&smart_lbl, light, 0.0)
                        .font_weight(FontWeight::MEDIUM)
                        .with_animation(
                            "smart-sb-shimmer",
                            Animation::new(Duration::from_millis(1600)).repeat(),
                            move |_, delta| smart_gradient_label(&smart_lbl, light, delta),
                        )
                        .into_any_element()
                } else {
                    smart_gradient_label(&smart_lbl, light, 0.0)
                        .font_weight(FontWeight::MEDIUM)
                        .into_any_element()
                };
                row()
                    .gap(px(6.))
                    .child(smart_glow_zap("sb-smart-zap", light, true, reduce))
                    .child(title_el)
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

        let bar = row()
            .h(px(30.))
            .px_2()
            .gap_2()
            .items_center()
            .border_t_1()
            .border_color(p.line)
            .bg(p.rail)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .font_family(META_FONT)
            .text_size(px(SECONDARY))
            .text_color(p.dim)
            .flex_shrink_0()
            .overflow_hidden()
            .child(row().gap_2().min_w_0().children(left_items))
            .child(div().flex_1().min_w(px(8.)))
            .child(row().gap_2().flex_shrink_0().children(right_items));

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
        let radii = if w.is_maximized() || w.is_fullscreen() {
            Corners::default()
        } else {
            gpui_component::window_corner_radii(w, cx)
        };
        let auto_collapsed = w.viewport_size().width < px(SIDEBAR_AUTO_COLLAPSE_PX);
        self.auto_collapsed = auto_collapsed;
        let small = self.collapsed || auto_collapsed;
        let editing = [
            &self.url,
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
        let modal_open = self.loading;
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
        let rail = self.sidebar(small, p, cx);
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
        col()
            .size_full()
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .overflow_hidden()
            .font_family(UI_FONT)
            .text_size(px(BODY))
            .bg(p.bg)
            .text_color(p.text)
            .track_focus(&self.focus)
            .key_context("ClipX")
            .on_action(cx.listener(|s, _: &Dismiss, w, cx| s.dismiss(w, cx)))
            .when(!modal_open, |d| {
                d.on_action(cx.listener(|s, _: &NewDownload, w, cx| s.new_download(w, cx)))
                    .on_action(cx.listener(|s, _: &ToggleSidebar, w, cx| s.toggle_sidebar(w, cx)))
                    .on_action(cx.listener(|s, _: &ToggleUrlBar, w, cx| {
                        if s.page == Page::Downloads {
                            if s.is_url_bar_inline(w) {
                                focus(&s.url, w, cx);
                            } else {
                                s.url_bar_expanded = !s.url_bar_expanded;
                                if s.url_bar_expanded {
                                    focus(&s.url, w, cx);
                                } else {
                                    w.focus(&s.focus, cx);
                                }
                            }
                            cx.notify();
                        }
                    }))
                    .on_action(cx.listener(|s, _: &ToggleNotifications, _, cx| {
                        s.toggle_notifications(cx);
                    }))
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
                    let notifications_el = self.titlebar_notifications_control(p, cx);
                    d.child(title_with_actions(
                        w,
                        p,
                        radii,
                        notifications_el,
                        |_, cx| settings_window::open_settings_window(cx),
                    ))
                },
            )
            .relative()
            .child(div().flex().flex_1().min_h_0().child(rail).child(main))
            .child(self.status(p, radii, cx))
            .when(modal_open, |d| d.child(self.metadata_overlay(p, cx)))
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
        // Queue counts Queued
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::Queue),
            1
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
        // Types count active jobs per category (playlist counted independently)
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::Video),
            1
        );
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::Audio),
            1
        );
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::Playlists),
            1
        );
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::Other),
            0
        );

        // Marking History as seen clears its badge
        seen_history.extend([4, 5, 6]);
        assert_eq!(
            count_badge_for_jobs(&jobs, 0, &seen_history, Page::History),
            0
        );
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
        assert_eq!(Page::History.next_visible(false), Page::Video);
        assert_eq!(Page::Other.next_visible(false), Page::Compressor);
        assert_eq!(Page::Compressor.next_visible(false), Page::Settings);
        assert_eq!(Page::Other.next_visible(true), Page::Compressor);
        assert_eq!(Page::Compressor.next_visible(true), Page::Terminal);
        assert_eq!(Page::Terminal.next_visible(true), Page::Settings);
        assert_eq!(Page::Other.next_visible_tools(true, true), Page::Converter);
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
            Page::Settings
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
        assert_eq!(Page::Queue.search_placeholder(), "Search queue");
        assert_eq!(
            Page::Completed.search_placeholder(),
            "Search completed downloads"
        );
        assert_eq!(Page::History.search_placeholder(), "Search history");
        assert_eq!(Page::Video.search_placeholder(), "Search videos");
        assert_eq!(Page::Audio.search_placeholder(), "Search audio");
        assert_eq!(Page::Playlists.search_placeholder(), "Search playlists");
        assert_eq!(Page::Other.search_placeholder(), "Search files");
        assert_eq!(Page::Terminal.search_placeholder(), "Search terminal");
        assert_eq!(Page::Converter.search_placeholder(), "Search conversions");
        assert_eq!(Page::Compressor.search_placeholder(), "Search compressions");

        i18n::set_locale(i18n::Locale::PtBr);
        assert_eq!(Page::Downloads.search_placeholder(), "Pesquisar downloads");
        assert_eq!(Page::Queue.search_placeholder(), "Pesquisar na fila");
        assert_eq!(Page::Completed.search_placeholder(), "Pesquisar concluídos");
        assert_eq!(Page::History.search_placeholder(), "Pesquisar no histórico");
        assert_eq!(Page::Video.search_placeholder(), "Pesquisar vídeos");
        assert_eq!(Page::Audio.search_placeholder(), "Pesquisar áudios");
        assert_eq!(Page::Playlists.search_placeholder(), "Pesquisar playlists");
        assert_eq!(Page::Other.search_placeholder(), "Pesquisar arquivos");
        assert_eq!(Page::Terminal.search_placeholder(), "Pesquisar no terminal");
        assert_eq!(Page::Converter.search_placeholder(), "Pesquisar conversões");
        assert_eq!(
            Page::Compressor.search_placeholder(),
            "Pesquisar compressões"
        );
    }
}
