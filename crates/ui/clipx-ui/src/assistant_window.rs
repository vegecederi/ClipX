//! Clippy in a window of its own. The panel is the same entity, so the conversation, the
//! draft and the work under way go with it; only its text fields are made again.

use crate::{
    AppController, Screen,
    assistant::{self, AssistantPanel},
    design::{Palette, app_window_icon, window_frame_radii, with_windows_window_frame},
};
use gpui::*;
use gpui_component::{Root, TitleBar};
use std::time::Duration;

const MIN_SIZE: (f32, f32) = (380., 460.);
/// How long a resize rests before its size is written down.
const SIZE_SETTLES: Duration = Duration::from_millis(600);

/// Something to do on the main window, which may have to be opened first.
pub(crate) type MainAction = Box<dyn FnOnce(&mut Screen, &mut Window, &mut Context<Screen>)>;

struct AssistantWindow {
    panel: Entity<AssistantPanel>,
    saving: Task<()>,
    _resized: Subscription,
}

impl AssistantWindow {
    fn new(panel: Entity<AssistantPanel>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let resized = cx.observe_window_bounds(w, |s, w, cx| {
            s.saving = cx.spawn_in(w, async move |_, cx| {
                cx.background_executor().timer(SIZE_SETTLES).await;
                let _ = cx.update(remember_size);
            });
        });
        Self {
            panel,
            saving: Task::ready(()),
            _resized: resized,
        }
    }
}

/// Keeps the size the window has while it is neither maximized nor full screen.
fn remember_size(w: &mut Window, cx: &mut App) {
    if w.is_maximized() || w.is_fullscreen() {
        return;
    }
    let size = w.viewport_size();
    let mut prefs = cx.global::<AppController>().prefs.clone();
    let mut kept = prefs.clippy_window;
    kept.width = f32::from(size.width);
    kept.height = f32::from(size.height);
    if kept != prefs.clippy_window {
        prefs.clippy_window = kept;
        crate::profiles_window::persist_prefs(prefs, cx);
    }
}

impl Render for AssistantWindow {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let radii = window_frame_radii(w, cx);
        let frame = div()
            .key_context("ClipXAssistantWindow")
            .size_full()
            .bg(p.bg)
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .overflow_hidden()
            .child(self.panel.clone());
        with_windows_window_frame(frame, w, p)
    }
}

/// Runs `action` on the main window, opening it if it is closed.
pub(crate) fn on_main_window(action: MainAction, cx: &mut App) {
    cx.defer(move |cx| {
        let controller = cx.global::<AppController>();
        let mut action = Some(action);
        if let (Some(window), Some(screen)) = (controller.window, controller.screen.clone()) {
            let _ = window.update(cx, |_, w, cx| {
                w.activate_window();
                if let Some(action) = action.take() {
                    let _ = screen.update(cx, |s, cx| action(s, w, cx));
                }
            });
        }
        // Still here when there is no window to run it on.
        if let Some(action) = action {
            cx.global_mut::<AppController>().pending_main.push(action);
            crate::show_or_open_window(cx);
        }
    });
}

/// Moves the panel to its own window, or brings that window forward.
pub(crate) fn pop_out(cx: &mut App) {
    if focus(cx) {
        return;
    }
    let controller = cx.global_mut::<AppController>();
    let Some(panel) = controller.assistant.clone() else {
        return;
    };
    if std::mem::replace(&mut controller.assistant_popping, true) {
        return;
    }
    let kept = cx.global::<AppController>().prefs.clippy_window;
    // A size kept from a larger screen must still fit this one.
    let (mut width, mut height) = (kept.width.max(MIN_SIZE.0), kept.height.max(MIN_SIZE.1));
    if let Some(display) = cx.primary_display() {
        let visible = display.visible_bounds().size;
        width = width.min(f32::from(visible.width)).max(MIN_SIZE.0);
        height = height.min(f32::from(visible.height)).max(MIN_SIZE.1);
    }
    let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
    let options = WindowOptions {
        app_id: Some("clipx".into()),
        icon: app_window_icon(),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    };
    let task = cx.open_window(options, move |w, cx| {
        w.set_window_title(assistant::NAME);
        let prefs = cx.global::<AppController>().prefs.clone();
        crate::theme(&prefs, w, cx);
        w.on_window_should_close(cx, |w, cx| {
            closed(w, cx);
            false
        });
        panel.update(cx, |panel, cx| {
            panel.bind(true, w, cx);
            panel.focus_composer(w, cx);
        });
        let view = cx.new(|cx| AssistantWindow::new(panel, w, cx));
        cx.new(|cx| Root::new(view, w, cx))
    });
    cx.spawn(async move |cx| {
        let opened = task.await;
        cx.update(|cx| {
            let controller = cx.global_mut::<AppController>();
            controller.assistant_popping = false;
            let Ok(handle) = opened else {
                return;
            };
            controller.assistant_window = Some(handle);
            #[cfg(not(target_os = "linux"))]
            cx.activate(true);
            // Only now does the sidebar give way, so a failure leaves it in place.
            let controller = cx.global::<AppController>();
            if let (Some(window), Some(screen)) = (controller.window, controller.screen.clone()) {
                let _ = window.update(cx, |_, w, cx| {
                    // No closing slide: the panel is already in the other window.
                    let _ = screen.update(cx, |s, cx| {
                        s.close_assistant(w, cx);
                        s.assistant_closing = None;
                    });
                });
            }
        });
    })
    .detach();
}

/// Closes the window as its close button does. Whoever opens Clippy here by preference
/// is not handed the sidebar instead.
pub(crate) fn closed(w: &mut Window, cx: &mut App) {
    if cx.global::<AppController>().prefs.clippy.separate_window {
        remember_size(w, cx);
        cx.global_mut::<AppController>().assistant_window = None;
        w.remove_window();
    } else {
        dock(w, cx);
    }
}

/// Brings the separate window forward, if there is one.
pub(crate) fn focus(cx: &mut App) -> bool {
    let Some(handle) = cx.global::<AppController>().assistant_window else {
        return false;
    };
    if handle.update(cx, |_, w, _| w.activate_window()).is_ok() {
        return true;
    }
    cx.global_mut::<AppController>().assistant_window = None;
    false
}

/// Closes the separate window and opens the sidebar on the same conversation.
pub(crate) fn dock(w: &mut Window, cx: &mut App) {
    remember_size(w, cx);
    cx.global_mut::<AppController>().assistant_window = None;
    w.remove_window();
    on_main_window(Box::new(|s, w, cx| s.open_assistant(w, cx)), cx);
}

/// Closes the separate window, as when Clippy is turned off.
pub(crate) fn close(cx: &mut App) {
    if let Some(handle) = cx.global_mut::<AppController>().assistant_window.take() {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, w, _| w.remove_window());
        });
    }
}

/// What the panel asks for, wherever it is shown.
pub(crate) fn handle(event: &assistant::Event, cx: &mut App) {
    match event {
        assistant::Event::Close => {
            if cx.global::<AppController>().assistant_window.is_none() {
                on_main_window(Box::new(|s, w, cx| s.close_assistant(w, cx)), cx);
            }
        }
        assistant::Event::PickModel(model) => {
            let model = model.clone();
            let controller = cx.global::<AppController>();
            // Picking a model must not bring back a main window the user closed.
            if controller.screen.is_none() {
                let mut prefs = controller.prefs.clone();
                if let (Some(provider), Some(panel)) =
                    (prefs.clippy.provider, controller.assistant.clone())
                {
                    prefs.clippy.prefs_mut(provider).model = model;
                    let clippy = prefs.clippy.clone();
                    panel.update(cx, |panel, cx| panel.use_settings(clippy, cx));
                    crate::profiles_window::persist_prefs(prefs, cx);
                }
                return;
            }
            on_main_window(
                Box::new(move |s, w, cx| {
                    s.pick_clippy_model(model, w, cx);
                    s.sync_assistant(cx);
                }),
                cx,
            );
        }
        assistant::Event::Locate(id) => {
            let id = *id;
            on_main_window(Box::new(move |s, w, cx| s.locate_in_library(id, w, cx)), cx);
        }
        assistant::Event::OpenSettings => on_main_window(
            Box::new(|_, _, cx| {
                cx.defer(|cx| {
                    crate::settings_window::open_settings_at(
                        crate::settings_window::SettingsCategory::Clippy,
                        cx,
                    )
                })
            }),
            cx,
        ),
        assistant::Event::PopOut => cx.defer(pop_out),
        assistant::Event::Dock => {
            if let Some(window) = cx.global::<AppController>().assistant_window {
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, w, cx| dock(w, cx));
                });
            }
        }
    }
}
