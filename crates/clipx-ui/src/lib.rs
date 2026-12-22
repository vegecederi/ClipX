mod design;
mod library;
mod panel;
mod settings;
mod settings_window;
mod terminal;
use clipx_core::*;
use clipx_downloader::{Client, Event, Request, ToolDiagnostics, media::SmartPlan};
use clipx_platform::TrayEvent;
use design::*;
use gpui::{prelude::*, *};
use gpui_component::{
    Disableable, Icon, Root, Sizable, Theme, ThemeMode, TitleBar, WindowExt,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
    scroll::ScrollableElement,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::Duration,
};
use terminal::TerminalBuffer;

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
    prefs: Settings,
    jobs: Vec<Job>,
    versions: String,
    tools: ToolDiagnostics,
    alerts: Vec<String>,
    seen_history: HashSet<i64>,
    window: Option<WindowHandle<Root>>,
    settings_window: Option<WindowHandle<Root>>,
    settings_ui: settings_window::SettingsUiState,
    screen: Option<WeakEntity<Screen>>,
    opening: bool,
    pending_quit_confirm: bool,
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
                    #[cfg(not(target_os = "linux"))]
                    cx.activate(true);
                    if confirm_quit {
                        open_quit_dialog(handle, cx);
                    }
                }
                Err(e) => {
                    controller.screen = None;
                    controller.pending_quit_confirm = false;
                    eprintln!("Could not open ClipX window: {e:#}");
                }
            }
        });
    })
    .detach();
}

fn apply_accent_to_theme(light: bool, custom_rgb: Option<u32>, active: bool, cx: &mut App) {
    let p = Palette::with_accent(light, custom_rgb);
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
        t.primary = p.accent;
        t.primary_hover = p.accent_hover;
        t.primary_active = p.accent_pressed;
        t.primary_foreground = p.ink;
        t.ring = p.accent;
        t.link = p.accent;
        t.link_hover = p.accent_hover;
        t.link_active = p.accent_pressed;
        t.slider_bar = p.accent;
        t.progress_bar = p.accent;
    });
}

fn theme(s: &Settings, w: &mut Window, cx: &mut App) {
    let locale = i18n::set_language_pref(&s.language);
    gpui_component::set_locale(locale.code());
    let mode = match s.theme.as_str() {
        "Light" => ThemeMode::Light,
        "Automatic" => w.appearance().into(),
        _ => ThemeMode::Dark,
    };
    if Theme::global(cx).is_dark() != mode.is_dark() {
        Theme::change(mode, Some(w), cx);
    }
    let custom_rgb = parse_hex_color(&s.accent);
    apply_accent_to_theme(!mode.is_dark(), custom_rgb, w.is_window_active(), cx);
    cx.set_reduce_motion(s.reduce);
    if cx.has_global::<AppController>() {
        cx.global_mut::<AppController>().prefs = s.clone();
    }
}

fn dispatch_app_event(event: Event, cx: &mut App) {
    match event {
        Event::Tray(TrayEvent::Show) => {
            show_or_open_window(cx);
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
                            c.alerts
                                .insert(0, format!("{} · {}", state_label(j.state), j.name));
                            c.alerts.truncate(20);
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
                    Event::Processing(id) => {
                        if let Some(j) = c.jobs.iter_mut().find(|j| j.id == *id) {
                            j.state.transition(State::Processing);
                        }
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

pub fn run(client: Client) {
    gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            load_fonts(cx);
            gpui_component::init(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-n", NewDownload, Some("ClipX")),
                KeyBinding::new("ctrl-l", NewDownload, Some("ClipX")),
                KeyBinding::new("ctrl-b", ToggleSidebar, Some("ClipX")),
                KeyBinding::new("ctrl-f", Find, Some("ClipX")),
                KeyBinding::new("ctrl-,", Preferences, Some("ClipX")),
                KeyBinding::new("escape", Dismiss, Some("ClipX")),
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
            cx.set_global(AccentOverride(parse_hex_color(&client.settings.accent)));
            cx.set_global(AppController {
                tx: client.tx,
                prefs: client.settings,
                jobs: client.jobs,
                versions: i18n::t("tool-checking"),
                tools: ToolDiagnostics::default(),
                alerts: vec![],
                seen_history,
                window: None,
                settings_window: None,
                settings_ui: settings_window::SettingsUiState::default(),
                screen: None,
                opening: false,
                pending_quit_confirm: false,
            });
            show_or_open_window(cx);
            cx.spawn(async move |cx| {
                while let Ok(event) = rx.recv().await {
                    cx.update(|cx| dispatch_app_event(event, cx));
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
    Terminal,
    Settings,
}
impl Page {
    pub const ALL: [Self; 10] = [
        Self::Downloads,
        Self::Queue,
        Self::Completed,
        Self::History,
        Self::Video,
        Self::Audio,
        Self::Playlists,
        Self::Other,
        Self::Terminal,
        Self::Settings,
    ];
    pub const LIBRARY: [Self; 4] = [Self::Downloads, Self::Queue, Self::Completed, Self::History];
    pub const TYPES: [Self; 4] = [Self::Video, Self::Audio, Self::Playlists, Self::Other];
    pub const TOOLS: [Self; 1] = [Self::Terminal];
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
            Self::Terminal => "terminal",
            Self::Settings => "settings",
        }
    }
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }
    pub fn next_visible(self, terminal_enabled: bool) -> Self {
        let mut p = Self::ALL[(self.index() + 1) % Self::ALL.len()];
        if p == Self::Terminal && !terminal_enabled {
            p = Self::ALL[(p.index() + 1) % Self::ALL.len()];
        }
        p
    }
    pub fn prev_visible(self, terminal_enabled: bool) -> Self {
        let mut p = Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()];
        if p == Self::Terminal && !terminal_enabled {
            p = Self::ALL[(p.index() + Self::ALL.len() - 1) % Self::ALL.len()];
        }
        p
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum InspectMode {
    #[default]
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
                matches!(j.state, State::Completed | State::Failed | State::Cancelled)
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
        Page::Terminal | Page::Settings => 0,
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
    terminal_selected: HashSet<u64>,
    terminal_auto_paused: bool,
    terminal_unread: bool,
    focus: FocusHandle,
    url: Field,
    search: Field,
    name: Field,
    rename: Field,
    accent_input: Field,
    speed_limit_input: Field,
    proxy_input: Field,
    editing: Option<i64>,
    selected: HashSet<i64>,
    page: Page,
    collapsed: bool,
    hovered_nav: Option<Page>,
    hovered_section: Option<usize>,
    hovered_new_main: bool,
    pressed_new_main: bool,
    hovered_new_menu: bool,
    pressed_new_menu: bool,
    new_menu_open: bool,

    recent_completed: usize,
    completed_badge_visible: bool,
    completed_badge_timer: Option<Task<()>>,
    seen_history: HashSet<i64>,

    searching: bool,
    filter: usize,
    loading: bool,
    inspect_mode: InspectMode,
    playlist_mode: PlaylistMode,
    playlist_selected: HashSet<usize>,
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
    format: usize,
    output: String,
    sub: String,
    folder: PathBuf,
    alerts: Vec<String>,
    last_clip: String,
}
fn set(field: &Field, value: String, w: &mut Window, cx: &mut App) {
    field.update(cx, |s, cx| s.set_value(value, w, cx))
}
fn focus(field: &Field, w: &mut Window, cx: &mut App) {
    field.update(cx, |s, cx| s.focus(w, cx))
}
impl Screen {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, prefs, jobs, versions, tools, alerts, seen_history) = {
            let c = cx.global::<AppController>();
            (
                c.tx.clone(),
                c.prefs.clone(),
                c.jobs.clone(),
                c.versions.clone(),
                c.tools.clone(),
                c.alerts.clone(),
                c.seen_history.clone(),
            )
        };
        let mut field = |s: String| cx.new(|cx| InputState::new(w, cx).placeholder(s));
        let url = field(i18n::t("action-paste-url-placeholder"));
        let search = field(Page::Downloads.search_placeholder());
        let name = field(i18n::t("placeholder-filename"));
        let rename = field(i18n::t("placeholder-filename"));
        let light = !Theme::global(cx).is_dark();
        let initial_accent = if prefs.accent.is_empty() {
            default_accent_hex(light).to_string()
        } else {
            prefs.accent.clone()
        };
        let accent_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(default_accent_hex(light))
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
        cx.subscribe_in(&url, w, |s, _, ev: &InputEvent, w, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                s.inspect(w, cx)
            }
        })
        .detach();
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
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
                    let default_hex = default_accent_hex(!Theme::global(cx).is_dark());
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
                if s.prefs.theme == "Automatic" {
                    theme(&s.prefs, w, cx);
                    cx.notify()
                }
            });
        })
        .detach();
        cx.observe_window_activation(w, |s, w, cx| {
            theme(&s.prefs, w, cx);
            if w.is_window_active() && s.prefs.clipboard {
                s.paste(true, w, cx)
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
            terminal_selected: HashSet::new(),
            terminal_auto_paused: false,
            terminal_unread: false,
            focus: handle,
            url,
            search,
            name,
            rename,
            accent_input,
            speed_limit_input,
            proxy_input,
            editing: None,
            selected: HashSet::new(),
            page: Page::Downloads,
            collapsed,
            hovered_nav: None,
            hovered_section: None,
            hovered_new_main: false,
            pressed_new_main: false,
            hovered_new_menu: false,
            pressed_new_menu: false,
            new_menu_open: false,

            recent_completed: 0,
            completed_badge_visible: false,
            completed_badge_timer: None,
            seen_history,

            searching: false,
            filter: 0,
            loading: false,
            inspect_mode: InspectMode::Manual,
            playlist_mode: PlaylistMode::All,
            playlist_selected: HashSet::new(),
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
            format: 0,
            output: String::new(),
            sub: String::new(),
            folder: PathBuf::new(),
            alerts,
            last_clip: String::new(),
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
    pub(crate) fn open_completed_job(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else {
            return;
        };
        if job.state != State::Completed {
            return;
        }
        if job.file.as_os_str().is_empty() || !job.file.exists() {
            self.show_notice(
                "File not found on disk — it may have been moved or deleted",
                w,
                cx,
            );
            cx.notify();
            return;
        }
        clipx_platform::open(job.file.clone());
    }
    fn badge_count(&self, page: Page) -> usize {
        count_badge_for_jobs(&self.jobs, self.recent_completed, &self.seen_history, page)
    }
    fn toggle_sidebar(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if w.has_active_dialog(cx) || self.new_menu_open {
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
    fn open_manual_panel(&mut self, m: Media, w: &mut Window, cx: &mut Context<Self>) {
        self.folder = if self.prefs.folder.as_os_str().is_empty() {
            clipx_platform::directories().1
        } else {
            self.prefs.folder.clone()
        };
        self.thumb = PathBuf::new();
        self.sub.clear();
        self.playlist_mode = if m.playlist {
            PlaylistMode::All
        } else {
            PlaylistMode::Single
        };
        self.playlist_selected = m.entries.iter().map(|e| e.index).collect();
        set(&self.name, filename(&m.title), w, cx);
        self.exiting_media = None;
        self.media = Some(m);
        self.choose_default(false);
    }
    fn receive(&mut self, e: Event, w: &mut Window, cx: &mut Context<Self>) {
        match e {
            Event::Job(j) => {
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
                    self.alerts.insert(0, format!("{:?} · {}", j.state, j.name));
                    self.alerts.truncate(20)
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
            Event::Processing(id) => {
                if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                    j.state.transition(State::Processing);
                }
                self.total.update(cx, |t, cx| {
                    t.0.remove(&id);
                    cx.notify()
                });
            }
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
                let mode = std::mem::replace(&mut self.inspect_mode, InspectMode::Manual);
                self.smart_url = None;
                if mode == InspectMode::Smart && !m.playlist {
                    if is_duplicate_active(&self.jobs, &m.url) {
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
                            self.send(Request::Add(Box::new(Job {
                                url: m.url,
                                name: name.clone(),
                                folder,
                                thumbnail: PathBuf::new(),
                                format,
                                output,
                                sub: String::new(),
                                playlist: m.playlist,
                                meta,
                                ..Default::default()
                            })));
                            self.error.clear();
                            self.show_notice(format!("Added to queue · {name}"), w, cx);
                        }
                        SmartPlan::Ambiguous(reason) => {
                            self.show_notice(reason, w, cx);
                            self.open_manual_panel(*m, w, cx);
                        }
                    }
                } else {
                    self.open_manual_panel(*m, w, cx);
                }
            }
            Event::Image(url, path) => {
                if self.media.as_ref().is_some_and(|m| m.url == url) {
                    self.thumb = path
                } else if !path.as_os_str().is_empty() {
                    self.send(Request::SetThumbnail(url, path));
                }
            }
            Event::Error(e) => {
                self.loading = false;
                self.inspect_mode = InspectMode::Manual;
                self.smart_url = None;
                self.notice = None;
                self.error = e
            }
            Event::Versions(v) => self.versions = v,
            Event::Tools(t) => self.tools = t,
            Event::Maintenance { ok, message } => {
                self.maintenance_msg = Some((ok, message));
            }
            Event::Terminal(chunk) => {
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
            Event::Tray(TrayEvent::Quit) => cx.quit(),
        }
        cx.notify()
    }
    fn smart_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let read = cx.read_from_clipboard_async();
        cx.spawn_in(w, async move |this, cx| {
            let text = read
                .await
                .ok()
                .flatten()
                .and_then(|item| item.text())
                .map(|t| t.trim().to_owned())
                .unwrap_or_default();
            let _ = this.update_in(cx, |s, w, cx| {
                if text.is_empty() || !clipx_downloader::valid(&text) {
                    if s.page != Page::Downloads {
                        s.page(Page::Downloads, w, cx);
                    }
                    focus(&s.url, w, cx);
                    s.show_notice(
                        if text.is_empty() {
                            "Clipboard is empty — paste a media URL"
                        } else {
                            "Clipboard does not contain a valid URL"
                        },
                        w,
                        cx,
                    );
                    cx.notify();
                    return;
                }
                let norm = normalize_url(&text);
                if s.smart_url.as_deref() == Some(norm.as_str())
                    || is_duplicate_active(&s.jobs, &text)
                {
                    s.show_notice(i18n::t("notice-already-active"), w, cx);
                    cx.notify();
                    return;
                }
                s.error.clear();
                s.inspect_mode = InspectMode::Smart;
                s.smart_url = Some(norm);
                s.loading = true;
                s.notice = Some(format!(
                    "{} · {}…",
                    i18n::t("action-smart-download"),
                    i18n::t("status-extracting")
                ));
                s.send(Request::Inspect(text));
                cx.notify();
            });
        })
        .detach();
    }
    fn custom_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let current = self.url.read(cx).value().trim().to_owned();
        if clipx_downloader::valid(&current) {
            self.inspect_mode = InspectMode::Manual;
            self.smart_url = None;
            self.inspect(w, cx);
            return;
        }
        let read = cx.read_from_clipboard_async();
        cx.spawn_in(w, async move |this, cx| {
            let text = read
                .await
                .ok()
                .flatten()
                .and_then(|item| item.text())
                .map(|t| t.trim().to_owned())
                .unwrap_or_default();
            let _ = this.update_in(cx, |s, w, cx| {
                if clipx_downloader::valid(&text) {
                    set(&s.url, text, w, cx);
                    s.inspect_mode = InspectMode::Manual;
                    s.smart_url = None;
                    s.inspect(w, cx);
                } else {
                    if s.page != Page::Downloads {
                        s.page(Page::Downloads, w, cx);
                    }
                    focus(&s.url, w, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn paste(&mut self, automatic: bool, w: &mut Window, cx: &mut Context<Self>) {
        let read = cx.read_from_clipboard_async();
        cx.spawn_in(w, async move |this, cx| {
            if let Ok(Some(item)) = read.await
                && let Some(text) = item.text()
            {
                let _ = this.update_in(cx, |s, w, cx| {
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
                    focus(&s.url, w, cx);
                    cx.notify()
                });
            }
        })
        .detach()
    }
    fn inspect(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().trim().to_owned();
        self.error.clear();
        self.notice = None;
        self.inspect_mode = InspectMode::Manual;
        self.smart_url = None;
        if let Some(media) = self.media.take() {
            self.exiting_media = Some(media);
        }
        self.loading = true;
        self.send(Request::Inspect(url));
        w.focus(&self.focus, cx);
        cx.notify()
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
                self.selected.clear()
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
        self.searching = false;
        self.filter = 0;
        self.editing = None;
        self.sync_placeholders(w, cx);
        self.mark_seen(cx);
        w.focus(&self.focus, cx);
        cx.notify()
    }
    fn new_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.page != Page::Downloads {
            self.page(Page::Downloads, w, cx);
        }
        focus(&self.url, w, cx)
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
fn build_download_menu(weak: WeakEntity<Screen>, menu: PopupMenu, p: Palette) -> PopupMenu {
    let smart_weak = weak.clone();
    let custom_weak = weak;
    menu.min_w(px(244.))
        .item(
            PopupMenuItem::element(move |_, _| {
                col()
                    .w_full()
                    .gap(px(2.))
                    .py(px(2.))
                    .child(
                        row()
                            .w_full()
                            .justify_start()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_family(UI_FONT)
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(smart_gradient_label(
                                        &i18n::t("action-smart-download"),
                                        p.bg.l > 0.5,
                                        0.0,
                                    )),
                            )
                            .child(smart_glow_zap("menu-smart-zap", p.bg.l > 0.5, false, false)),
                    )
                    .child(caption(i18n::t("action-smart-download-desc"), p).text_size(px(11.)))
            })
            .accessibility_label(i18n::t("action-smart-download"))
            .on_click(move |_, w, cx| {
                let _ = smart_weak.update(cx, |s, cx| s.smart_download(w, cx));
            }),
        )
        .item(
            PopupMenuItem::element(move |_, _| {
                col()
                    .w_full()
                    .gap(px(2.))
                    .py(px(2.))
                    .child(
                        row()
                            .w_full()
                            .justify_start()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_family(UI_FONT)
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .child(i18n::t("action-custom-download")),
                            )
                            .child(
                                icon("sliders-horizontal")
                                    .small()
                                    .flex_shrink_0()
                                    .text_color(p.dim),
                            ),
                    )
                    .child(caption(i18n::t("action-custom-download-desc"), p).text_size(px(11.)))
            })
            .accessibility_label(i18n::t("action-custom-download"))
            .on_click(move |_, w, cx| {
                let _ = custom_weak.update(cx, |s, cx| s.custom_download(w, cx));
            }),
        )
}

impl Screen {
    fn split_button(&self, small: bool, p: Palette, cx: &Context<Self>) -> AnyElement {
        let reduce = self.prefs.reduce;
        let menu_open = self.new_menu_open;
        let weak_open = cx.weak_entity();
        let weak_menu = cx.weak_entity();

        let chevron = icon("chevron-down")
            .xsmall()
            .with_spring(
                "new-chevron-rot",
                section_spring(if menu_open { std::f32::consts::PI } else { 0. }, reduce),
                |i, rad| i.rotate(Radians(rad)),
            )
            .into_any_element();

        if small {
            let main_btn = div()
                .id("new-main-compact")
                .size(px(36.))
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
                    gpui_component::tooltip::Tooltip::new(i18n::t("action-smart-download"))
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
                .on_click(cx.listener(|s, _, w, cx| s.smart_download(w, cx)))
                .on_key_down(cx.listener(|s, ev: &KeyDownEvent, w, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        s.smart_download(w, cx);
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
                );

            let menu_btn = MenuTrigger::new(
                row()
                    .id("new-menu-compact")
                    .w(px(36.))
                    .h(px(20.))
                    .justify_center()
                    .rounded_full()
                    .bg(if menu_open || self.pressed_new_menu {
                        p.selected
                    } else if self.hovered_new_menu {
                        p.hover
                    } else {
                        p.badge_bg
                    })
                    .text_color(if menu_open || self.hovered_new_menu {
                        p.text
                    } else {
                        p.dim
                    })
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .focus(|d| d.border_1().border_color(p.accent))
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new("Download options").build(w, cx)
                    })
                    .on_hover(cx.listener(|s, hovered: &bool, _, cx| {
                        s.hovered_new_menu = *hovered;
                        cx.notify()
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_menu = true;
                            cx.notify()
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_menu = false;
                            cx.notify()
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new_menu = false;
                            cx.notify()
                        }),
                    )
                    .child(chevron),
            )
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                build_download_menu(weak_menu.clone(), menu, p)
            })
            .on_open_change(move |open, _, cx| {
                let _ = weak_open.update(cx, |s, cx| {
                    s.new_menu_open = *open;
                    if !*open {
                        s.pressed_new_menu = false;
                    }
                    cx.notify();
                });
            });

            return col()
                .w_full()
                .items_center()
                .gap(px(5.))
                .child(main_btn)
                .child(menu_btn)
                .into_any_element();
        }

        let main_region = row()
            .id("new-main")
            .flex_1()
            .min_w_0()
            .h_full()
            .pl_3()
            .pr_2()
            .gap(px(7.))
            .justify_center()
            .rounded_l(px(18.))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .focus(|d| d.border_1().border_color(p.text))
            .bg(if self.pressed_new_main {
                p.ink.opacity(0.18)
            } else if self.hovered_new_main {
                p.ink.opacity(0.09)
            } else {
                gpui::transparent_black()
            })
            .tooltip(|w, cx| {
                gpui_component::tooltip::Tooltip::new(i18n::t("action-smart-download")).build(w, cx)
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
            .on_click(cx.listener(|s, _, w, cx| s.smart_download(w, cx)))
            .on_key_down(cx.listener(|s, ev: &KeyDownEvent, w, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    s.smart_download(w, cx);
                }
            }))
            .child(icon("plus").small().flex_shrink_0())
            .child(
                div()
                    .truncate()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(i18n::t("action-new-download")),
            );

        let menu_region = MenuTrigger::new(
            row()
                .id("new-menu")
                .w(px(34.))
                .h(px(36.))
                .flex_shrink_0()
                .justify_center()
                .rounded_r(px(18.))
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus(|d| d.border_1().border_color(p.text))
                .bg(if menu_open || self.pressed_new_menu {
                    p.ink.opacity(0.20)
                } else if self.hovered_new_menu {
                    p.ink.opacity(0.10)
                } else {
                    gpui::transparent_black()
                })
                .tooltip(|w, cx| {
                    gpui_component::tooltip::Tooltip::new("Download options").build(w, cx)
                })
                .on_hover(cx.listener(|s, hovered: &bool, _, cx| {
                    s.hovered_new_menu = *hovered;
                    cx.notify()
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_menu = true;
                        cx.notify()
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_menu = false;
                        cx.notify()
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.pressed_new_menu = false;
                        cx.notify()
                    }),
                )
                .child(chevron),
        )
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            build_download_menu(weak_menu.clone(), menu, p)
        })
        .on_open_change(move |open, _, cx| {
            let _ = weak_open.update(cx, |s, cx| {
                s.new_menu_open = *open;
                if !*open {
                    s.pressed_new_menu = false;
                }
                cx.notify();
            });
        });

        row()
            .gap_0()
            .w_full()
            .h(px(36.))
            .rounded(px(18.))
            .overflow_hidden()
            .bg(p.accent)
            .text_color(p.ink)
            .child(main_region)
            .child(
                div()
                    .w(px(1.))
                    .h(px(18.))
                    .flex_shrink_0()
                    .bg(p.ink.opacity(0.24)),
            )
            .child(menu_region)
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
            .when(selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(9.))
                        .h(px(22.))
                        .w(px(3.))
                        .rounded(px(2.))
                        .bg(p.accent),
                )
            })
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
            .h(px(28.))
            .px(px(10.))
            .mt_3()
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
                    .truncate()
                    .whitespace_nowrap()
                    .font_family(META_FONT)
                    .text_size(px(11.))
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

        col().w_full().child(header).child(body).into_any_element()
    }
    fn sidebar(&self, small: bool, p: Palette, cx: &Context<Self>) -> Div {
        let term_enabled = self.prefs.terminal.enabled;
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
                .when(term_enabled, |d| {
                    d.child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.line))
                        .children(
                            Page::TOOLS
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
                .when(term_enabled, |d| {
                    d.child(self.nav_section(
                        2,
                        i18n::t("nav-section-tools").to_uppercase(),
                        &Page::TOOLS,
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
                    .overflow_y_scrollbar()
                    .id("sidebar-nav-scroll"),
            )
            // Fixed bottom region: Settings
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(10.))
                    .pt_2()
                    .pb_3()
                    .border_t_1()
                    .border_color(p.line)
                    .child(self.nav_item(Page::Settings, small, true, p, cx)),
            )
    }
    fn main_area(&self, p: Palette, cx: &Context<Self>) -> Div {
        let weak = cx.weak_entity();
        let selected = self.filter;
        let mut header = row().h(px(61.)).flex_shrink_0().px_5().child(
            div()
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(21.))
                .child(self.page.label()),
        );
        if self.page != Page::Settings {
            if self.searching {
                header = header
                    .child(
                        div()
                            .max_w(px(204.))
                            .flex_1()
                            .child(Input::new(&self.search).small()),
                    )
                    .child(
                        tool("dismiss", "x", "Close search")
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    )
            } else {
                header = header.child(
                    tool("find", "search", "Search  Ctrl+F")
                        .on_click(cx.listener(|s, _, w, cx| s.search(w, cx))),
                )
            }
            if self.page == Page::Downloads {
                header = header.child(
                    tool(
                        "filter",
                        if selected == 0 {
                            "list-filter"
                        } else {
                            "funnel-x"
                        },
                        i18n::t("action-filter"),
                    )
                    .dropdown_menu_with_anchor(
                        Anchor::TopRight,
                        move |mut menu, _, _| {
                            let filter_labels = [
                                i18n::t("filter-all-media"),
                                i18n::t("nav-video"),
                                i18n::t("nav-audio"),
                                i18n::t("filter-failed"),
                            ];
                            for (i, label) in filter_labels.into_iter().enumerate() {
                                let weak = weak.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(label).checked(i == selected).on_click(
                                        move |_, _, cx| {
                                            let _ = weak.update(cx, |s, cx| {
                                                s.filter = i;
                                                s.selected.clear();
                                                cx.notify()
                                            });
                                        },
                                    ),
                                )
                            }
                            menu
                        },
                    ),
                );
            }
        }
        let mut area = col().flex_1().overflow_hidden().child(header);
        if !self.error.is_empty() {
            area = area.child(
                row()
                    .px_4()
                    .pb_2()
                    .text_color(p.bad)
                    .child(div().flex_1().child(self.error.clone()))
                    .child(
                        tool("error", "x", "Dismiss")
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    ),
            )
        } else if let Some(notice) = &self.notice {
            area = area.child(
                row()
                    .px_5()
                    .pb_2()
                    .gap_2()
                    .text_color(p.dim)
                    .child(icon("zap").xsmall().text_color(p.accent))
                    .child(caption(notice.clone(), p).flex_1())
                    .child(
                        tool("dismiss-notice", "x", "Dismiss")
                            .xsmall()
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    ),
            )
        }
        if self.page == Page::Settings {
            return area.child(self.settings(p, cx));
        }
        if self.page == Page::Terminal {
            return area.child(self.terminal_view(p, cx));
        }
        if self.page == Page::Downloads {
            area = area.child(
                row()
                    .id("url-bar")
                    .hover(|d| d.border_color(p.dim))
                    .in_focus(|d| d.border_color(p.accent))
                    .mx_5()
                    .mb_3()
                    .px_2()
                    .gap_1()
                    .h(px(41.))
                    .flex_shrink_0()
                    .bg(p.rail)
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.line)
                    .child(icon("link").small().text_color(p.dim))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.url)
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false),
                        ),
                    )
                    .child(
                        tool("paste", "clipboard-paste", "Paste URL")
                            .on_click(cx.listener(|s, _, w, cx| s.paste(false, w, cx))),
                    )
                    .child(div().h(px(18.)).w(px(1.)).bg(p.line))
                    .when_else(
                        self.loading,
                        |d| {
                            d.child(
                                tool("stop", "x", "Cancel lookup")
                                    .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                            )
                        },
                        |d| {
                            d.child(
                                tool("go", "arrow-right", "Fetch metadata  Enter")
                                    .on_click(cx.listener(|s, _, w, cx| s.inspect(w, cx))),
                            )
                        },
                    ),
            );
        }
        area.child(self.list(p, cx))
    }
    fn dock_status_item(&mut self, slot: usize, dock: StatusDock, cx: &mut Context<Self>) {
        let target = match slot {
            0 => &mut self.prefs.status_bar.sidebar,
            1 => &mut self.prefs.status_bar.status,
            2 => &mut self.prefs.status_bar.speed,
            3 => &mut self.prefs.status_bar.alerts,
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
            3 => &mut self.prefs.status_bar.show_alerts,
            _ => &mut self.prefs.status_bar.show_settings,
        };
        if *visible {
            *visible = false;
            self.status_dock_seq = self.status_dock_seq.wrapping_add(1);
            self.save(cx);
        }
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
        let alerts = self.alerts.clone();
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
            tool(
                "sidebar",
                "panel-left",
                i18n::t("statusbar-toggle-sidebar-tooltip"),
            )
            .xsmall()
            .on_click(cx.listener(|s, _, w, cx| s.toggle_sidebar(w, cx)))
            .into_any_element(),
        );
        let status_icon = if self.loading && !self.prefs.reduce {
            icon("loader-circle")
                .small()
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
            .small()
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
                let light = p.bg.l > 0.5;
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
                .gap(px(4.))
                .child(icon("arrow-down").xsmall())
                .child(self.total.clone())
                .into_any_element(),
        );
        let alerts_el = wrap_dock(
            3,
            self.prefs.status_bar.alerts,
            tool(
                "alerts",
                if alerts.is_empty() {
                    "bell"
                } else {
                    "bell-dot"
                },
                i18n::t("statusbar-notifications-tooltip"),
            )
            .xsmall()
            .dropdown_menu_with_anchor(Anchor::BottomRight, move |mut menu, _, _| {
                if alerts.is_empty() {
                    return menu
                        .item(PopupMenuItem::new(i18n::t("no-downloads-found")).disabled(true));
                }
                for a in &alerts {
                    menu = menu.item(PopupMenuItem::new(a.clone()).disabled(true))
                }
                menu
            })
            .into_any_element(),
        );
        let settings_el = wrap_dock(
            4,
            self.prefs.status_bar.settings,
            tool(
                "prefs",
                "settings",
                format!("{}  Ctrl+,", i18n::t("nav-settings")),
            )
            .xsmall()
            .on_click(cx.listener(|s, _, w, cx| s.page(Page::Settings, w, cx)))
            .into_any_element(),
        );

        let layout = &self.prefs.status_bar;
        let mut left_items: Vec<AnyElement> = Vec::new();
        let mut right_items: Vec<AnyElement> = Vec::new();
        for (visible, dock, el) in [
            (layout.show_sidebar, layout.sidebar, sidebar_el),
            (layout.show_status, layout.status, status_el),
            (layout.show_speed, layout.speed, speed_el),
            (layout.show_alerts, layout.alerts, alerts_el),
            (layout.show_settings, layout.settings, settings_el),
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
            .h(px(29.))
            .px_2()
            .gap_2()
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
        let presence = gpui_base::Presence::new("download-panel", self.media.is_some())
            .transition(
                gpui_base::Transition::new(Duration::from_millis(240)).ease(gpui::ease_in_out),
            )
            .sample(w, cx);
        if !presence.should_render() {
            self.exiting_media = None;
        }
        let panel = self
            .media
            .as_ref()
            .or(self.exiting_media.as_ref())
            .map(|m| {
                div()
                    .flex_shrink_0()
                    .w(px(350. * presence.progress))
                    .overflow_hidden()
                    .relative()
                    .child(self.panel(m, p, cx))
                    .when(self.media.is_none(), |d| {
                        d.child(div().absolute().size_full().block_mouse_except_scroll())
                    })
                    .into_any_element()
            });
        let small = self.collapsed
            || w.viewport_size().width < px(if self.media.is_some() { 1000. } else { 820. });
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
        let can_open_with_enter = list_focused
            && !editing
            && self.editing.is_none()
            && !self.new_menu_open
            && !w.has_active_dialog(cx)
            && self.page != Page::Settings
            && self.prefs.open_on_enter;
        let can_show_props = !editing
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
        let main = self.main_area(p, cx);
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
            .on_action(cx.listener(|s, _: &NewDownload, w, cx| s.new_download(w, cx)))
            .on_action(cx.listener(|s, _: &ToggleSidebar, w, cx| s.toggle_sidebar(w, cx)))
            .on_action(cx.listener(|s, _: &Find, w, cx| s.search(w, cx)))
            .on_action(
                cx.listener(|_, _: &Preferences, _, cx| settings_window::open_settings_window(cx)),
            )
            .on_action(cx.listener(|s, _: &Dismiss, w, cx| s.dismiss(w, cx)))
            .on_action(cx.listener(|s, _: &NextPage, w, cx| {
                let next = s.page.next_visible(s.prefs.terminal.enabled);
                s.page(next, w, cx)
            }))
            .on_action(cx.listener(|s, _: &PreviousPage, w, cx| {
                let prev = s.page.prev_visible(s.prefs.terminal.enabled);
                s.page(prev, w, cx)
            }))
            .when(!editing, |d| {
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
                            s.selected = s.visible(cx).iter().map(|&i| s.jobs[i].id).collect();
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
                |d| d.child(title(w, p, radii)),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(rail)
                    .child(main)
                    .children(panel),
            )
            .child(self.status(p, radii, cx))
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
        assert_eq!(Page::Other.next_visible(false), Page::Settings);
        assert_eq!(Page::Other.next_visible(true), Page::Terminal);
        assert_eq!(Page::Terminal.next_visible(true), Page::Settings);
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
    }
}
