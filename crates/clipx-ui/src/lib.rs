mod design;
mod library;
mod panel;
use clipx_core::*;
use clipx_downloader::{Client, Event, Request};
use clipx_platform::TrayEvent;
use design::*;
use gpui::{prelude::*, *};
use gpui_component::{
    Icon, Root, Sizable, Theme, ThemeMode, TitleBar,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt, DropdownMenu, PopupMenuItem},
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::Duration,
};

actions!(
    clipx,
    [
        NewDownload,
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
        PreviousJob
    ]
);
struct Minimize(bool);
impl Global for Minimize {}
fn close(w: &mut Window, cx: &mut App) {
    if cx.global::<Minimize>().0 {
        w.minimize_window()
    } else {
        cx.quit()
    }
}
fn theme(s: &Settings, w: &mut Window, cx: &mut App) {
    let mode = match s.theme.as_str() {
        "Light" => ThemeMode::Light,
        "Automatic" => w.appearance().into(),
        _ => ThemeMode::Dark,
    };
    if Theme::global(cx).is_dark() != mode.is_dark() {
        Theme::change(mode, Some(w), cx);
    }
    if Theme::global(cx).font_family.as_ref() != UI_FONT {
        Theme::update(cx, |t| {
            t.font_family = UI_FONT.into();
            t.mono_font_family = META_FONT.into();
            t.font_size = px(BODY);
            t.mono_font_size = px(SECONDARY);
            t.motion.duration_fast = Duration::from_millis(120);
            t.motion.duration_normal = Duration::from_millis(160);
            t.motion.duration_slow = Duration::from_millis(240);
        });
    }
    cx.set_reduce_motion(s.reduce);
    cx.set_global(Minimize(s.minimize));
}
pub fn run(client: Client) {
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            load_fonts(cx);
            gpui_component::init(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-n", NewDownload, Some("ClipX")),
                KeyBinding::new("ctrl-l", NewDownload, Some("ClipX")),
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
            ]);
            let bounds = Bounds::centered(None, size(px(1080.), px(690.)), cx);
            let options = WindowOptions {
                app_id: Some("ClipX".into()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(720.), px(470.))),
                window_decorations: Some(WindowDecorations::Client),
                ..TitleBar::window_options()
            };
            cx.open_window(options, |w, cx| {
                w.set_window_title("ClipX");
                theme(&client.settings, w, cx);
                w.on_window_should_close(cx, |w, cx| {
                    close(w, cx);
                    false
                });
                let view = cx.new(|cx| Screen::new(client, w, cx));
                cx.new(|cx| Root::new(view, w, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
const PAGES: [(&str, &str); 5] = [
    ("Downloads", "download"),
    ("Queue", "list-video"),
    ("Completed", "circle-check"),
    ("History", "rotate-ccw-clock"),
    ("Settings", "settings"),
];
type Field = Entity<InputState>;
struct Screen {
    tx: async_channel::Sender<Request>,
    prefs: Settings,
    jobs: Vec<Job>,
    meters: HashMap<i64, Entity<library::Meter>>,
    total: Entity<library::Speed>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    url: Field,
    search: Field,
    name: Field,
    rename: Field,
    editing: Option<i64>,
    selected: HashSet<i64>,
    page: usize,
    collapsed: bool,
    hovered_nav: Option<usize>,
    hovered_new: bool,
    pressed_new: bool,

    searching: bool,
    filter: usize,
    loading: bool,
    error: String,
    versions: String,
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
    fn new(client: Client, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |s: &'static str| cx.new(|cx| InputState::new(w, cx).placeholder(s));
        let url = field("Paste a video URL...");
        let search = field("Search downloads");
        let name = field("File name");
        let rename = field("File name");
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
        let handle = cx.focus_handle();
        w.focus(&handle, cx);
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(event) = client.rx.recv().await {
                if this
                    .update_in(cx, |s, w, cx| s.receive(event, w, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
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
            if w.is_window_active() && s.prefs.clipboard {
                s.paste(true, w, cx)
            }
        })
        .detach();
        let meters = client
            .jobs
            .iter()
            .map(|j| (j.id, cx.new(|_| library::Meter::default())))
            .collect();
        Self {
            tx: client.tx,
            prefs: client.settings,
            jobs: client.jobs,
            meters,
            total: cx.new(|_| library::Speed::default()),
            scroll: UniformListScrollHandle::new(),
            focus: handle,
            url,
            search,
            name,
            rename,
            editing: None,
            selected: HashSet::new(),
            page: 0,
            collapsed: false,
            hovered_nav: None,
            hovered_new: false,
            pressed_new: false,

            searching: false,
            filter: 0,
            loading: false,
            error: String::new(),
            versions: "Checking tools…".into(),
            media: None,
            exiting_media: None,
            thumb: PathBuf::new(),
            format: 0,
            output: String::new(),
            sub: String::new(),
            folder: PathBuf::new(),
            alerts: vec![],
            last_clip: String::new(),
        }
    }
    fn send(&self, r: Request) {
        let _ = self.tx.try_send(r);
    }
    fn receive(&mut self, e: Event, w: &mut Window, cx: &mut Context<Self>) {
        match e {
            Event::Job(j) => {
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
                self.total.update(cx, |t, cx| {
                    t.0.remove(&id);
                    cx.notify()
                });
            }
            Event::Removed(id) => {
                self.jobs.retain(|x| x.id != id);
                self.selected.remove(&id);
                self.meters.remove(&id);
                self.total.update(cx, |t, cx| {
                    t.0.remove(&id);
                    cx.notify()
                });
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
                self.folder = self.prefs.folder.clone();
                self.thumb = PathBuf::new();
                self.sub.clear();
                set(&self.name, filename(&m.title), w, cx);
                self.exiting_media = None;
                self.media = Some(*m);
                self.choose_default(false);
            }
            Event::Image(url, path) => {
                if self.media.as_ref().is_some_and(|m| m.url == url) {
                    self.thumb = path
                }
            }
            Event::Error(e) => {
                self.loading = false;
                self.error = e
            }
            Event::Versions(v) => self.versions = v,
            Event::Tray(TrayEvent::Show) => {
                cx.activate(true);
                w.activate_window()
            }
            Event::Tray(TrayEvent::Quit) => cx.quit(),
        }
        cx.notify()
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
                    s.page = 0;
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
            } else if self.loading || self.media.is_some() {
                self.loading = false;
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
    fn page(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.page = i;
        self.selected.clear();
        self.searching = false;
        self.filter = 0;
        self.editing = None;
        w.focus(&self.focus, cx);
        cx.notify()
    }
    fn new_download(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.page(0, w, cx);
        focus(&self.url, w, cx)
    }
    fn search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.page == 4 {
            self.page = 0
        }
        self.selected.clear();
        self.searching = true;
        focus(&self.search, w, cx);
        cx.notify()
    }
}
impl Screen {
    fn sidebar(&self, small: bool, p: Palette, cx: &Context<Self>) -> Div {
        let nav = |i: usize| {
            let (label, glyph) = PAGES[i];
            let selected = i == self.page;
            row()
                .id(label)
                .h(px(40.))
                .w_full()
                .relative()
                .focusable()
                .tab_stop(true)
                .focus(|d| d.border_1().border_color(p.accent))
                .px(px(10.))
                .gap(px(10.))
                .rounded(px(5.))
                .cursor_pointer()
                .text_color(if i == self.page || self.hovered_nav == Some(i) {
                    p.text
                } else {
                    p.dim
                })
                .on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                    if *hovered {
                        s.hovered_nav = Some(i)
                    } else if s.hovered_nav == Some(i) {
                        s.hovered_nav = None
                    }
                    cx.notify()
                }))
                .active(|d| d.bg(p.selected))
                .child(icon(glyph))
                .when(i == self.page, |d| {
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
                        d.justify_center().tooltip(move |w, cx| {
                            gpui_component::tooltip::Tooltip::new(label).build(w, cx)
                        })
                    },
                    |d| d.child(label),
                )
                .on_click(cx.listener(move |s, _, w, cx| s.page(i, w, cx)))
                .with_spring(
                    ("nav-hover", i),
                    spring(
                        if i == self.page || self.hovered_nav == Some(i) {
                            1.
                        } else {
                            0.
                        },
                        self.prefs.reduce,
                    ),
                    move |d, t| {
                        d.bg(if selected {
                            p.selected
                        } else {
                            p.hover.opacity(t.clamp(0., 1.))
                        })
                    },
                )
        };
        col()
            .flex_shrink_0()
            .w(px(if small { RAIL_SMALL } else { RAIL_W }))
            .px(px(10.))
            .py_4()
            .gap(px(3.))
            .bg(p.rail)
            .border_r_1()
            .border_color(p.line)
            .child(
                primary("new", if small { "" } else { "New download" }, "plus", p)
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new("New download  Ctrl+N").build(w, cx)
                    })
                    .on_click(cx.listener(|s, _, w, cx| s.new_download(w, cx)))
                    .on_hover(cx.listener(|s, hovered: &bool, _, cx| {
                        s.hovered_new = *hovered;
                        cx.notify()
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new = true;
                            cx.notify()
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new = false;
                            cx.notify()
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.pressed_new = false;
                            cx.notify()
                        }),
                    )
                    .with_spring(
                        "new-hover",
                        spring(
                            if self.pressed_new {
                                0.8
                            } else if self.hovered_new {
                                0.9
                            } else {
                                1.
                            },
                            self.prefs.reduce,
                        ),
                        |d, t| d.opacity(t.clamp(0.8, 1.)),
                    ),
            )
            .child(
                caption(if small { "" } else { "LIBRARY" }, p)
                    .pl(px(10.))
                    .mt_5()
                    .mb_1()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD),
            )
            .children((0..4).map(nav))
            .child(div().flex_1())
            .child(nav(4))
    }
    fn main_area(&self, p: Palette, cx: &Context<Self>) -> Div {
        let weak = cx.weak_entity();
        let selected = self.filter;
        let mut header = row().h(px(61.)).flex_shrink_0().px_5().child(
            div()
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(21.))
                .child(PAGES[self.page].0),
        );
        if self.page != 4 {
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
            header = header.child(
                tool(
                    "filter",
                    if selected == 0 {
                        "list-filter"
                    } else {
                        "funnel-x"
                    },
                    "Filter downloads",
                )
                .dropdown_menu_with_anchor(
                    Anchor::TopRight,
                    move |mut menu, _, _| {
                        for (i, label) in ["All media", "Video", "Audio", "Failed"]
                            .into_iter()
                            .enumerate()
                        {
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
        }
        if self.page == 4 {
            return area.child(self.settings(p, cx));
        }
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
        area.child(self.list(p, cx))
    }
    fn status(&self, p: Palette, cx: &Context<Self>) -> Div {
        let status = if self.loading {
            "Fetching metadata"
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
        row()
            .h(px(29.))
            .px_2()
            .border_t_1()
            .border_color(p.line)
            .bg(p.rail)
            .font_family(META_FONT)
            .text_size(px(SECONDARY))
            .text_color(p.dim)
            .flex_shrink_0()
            .child(
                tool("sidebar", "panel-left", "Toggle sidebar")
                    .xsmall()
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.collapsed = !s.collapsed;
                        cx.notify()
                    })),
            )
            .child(if self.loading && !self.prefs.reduce {
                icon("loader-circle")
                    .small()
                    .with_animation(
                        "metadata-spin",
                        Animation::new(Duration::from_millis(900)).repeat(),
                        |i, t| i.rotate(Radians(t * std::f32::consts::TAU)),
                    )
                    .into_any_element()
            } else {
                icon(match status {
                    "Fetching metadata" => "loader-circle",
                    "Downloading" => "download",
                    "Processing" => "cog",
                    "Paused" => "pause",
                    "Offline" => "wifi-off",
                    "Ready" => "circle-check",
                    _ => "circle-alert",
                })
                .small()
                .text_color(if status == "Error" { p.bad } else { p.dim })
                .into_any_element()
            })
            .child(status)
            .child(div().flex_1())
            .child(icon("arrow-down").xsmall())
            .child(self.total.clone())
            .child(
                tool(
                    "alerts",
                    if alerts.is_empty() {
                        "bell"
                    } else {
                        "bell-dot"
                    },
                    "Notifications",
                )
                .xsmall()
                .dropdown_menu_with_anchor(
                    Anchor::BottomRight,
                    move |mut menu, _, _| {
                        if alerts.is_empty() {
                            return menu
                                .item(PopupMenuItem::new("No notifications").disabled(true));
                        }
                        for a in &alerts {
                            menu = menu.item(PopupMenuItem::new(a.clone()).disabled(true))
                        }
                        menu
                    },
                ),
            )
            .child(
                tool("prefs", "settings", "Settings  Ctrl+,")
                    .xsmall()
                    .on_click(cx.listener(|s, _, w, cx| s.page(4, w, cx))),
            )
    }
}
impl Render for Screen {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(!Theme::global(cx).is_dark());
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
        let editing = [&self.url, &self.name, &self.rename, &self.search]
            .iter()
            .any(|f| f.read(cx).focus_handle(cx).is_focused(w));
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
                ("page", self.page),
                Animation::new(Duration::from_millis(185)).with_easing(gpui::ease_in_out),
                |d, t| d.opacity(0.65 + t * 0.35),
            )
            .into_any_element()
        };
        col()
            .size_full()
            .font_family(UI_FONT)
            .text_size(px(BODY))
            .bg(p.bg)
            .text_color(p.text)
            .track_focus(&self.focus)
            .key_context("ClipX")
            .on_action(cx.listener(|s, _: &NewDownload, w, cx| s.new_download(w, cx)))
            .on_action(cx.listener(|s, _: &Find, w, cx| s.search(w, cx)))
            .on_action(cx.listener(|s, _: &Preferences, w, cx| s.page(4, w, cx)))
            .on_action(cx.listener(|s, _: &Dismiss, w, cx| s.dismiss(w, cx)))
            .on_action(cx.listener(|s, _: &NextPage, w, cx| s.page((s.page + 1) % 5, w, cx)))
            .on_action(cx.listener(|s, _: &PreviousPage, w, cx| s.page((s.page + 4) % 5, w, cx)))
            .when(!editing, |d| {
                d.on_action(cx.listener(|s, _: &Rename, w, cx| s.edit(w, cx)))
                    .on_action(cx.listener(|s, _: &Remove, w, cx| s.remove(w, cx)))
                    .on_action(cx.listener(|s, _: &CopyUrl, _, cx| s.copy(cx)))
                    .on_action(cx.listener(|s, _: &SelectAllJobs, _, cx| {
                        s.selected = s.visible(cx).iter().map(|&i| s.jobs[i].id).collect();
                        cx.notify()
                    }))
                    .on_action(cx.listener(|s, _: &NextJob, _, cx| s.navigate(true, cx)))
                    .on_action(cx.listener(|s, _: &PreviousJob, _, cx| s.navigate(false, cx)))
            })
            .when(
                !cfg!(target_os = "linux")
                    || matches!(w.window_decorations(), Decorations::Client { .. }),
                |d| d.child(title(w, p)),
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
            .child(self.status(p, cx))
    }
}
