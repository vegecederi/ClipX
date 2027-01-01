//! Clippy in its own window: the saved conversations on the left, the current one in a
//! readable column. The messages, the composer and the settings are the sidebar's own.

use super::*;
use crate::design::{ui_scale, window_controls_row, window_frame_radii};
use gpui_component::TitleBar;

/// The widest the conversation gets, before the interface scale.
const COLUMN: f32 = 760.;
const SIDEBAR: f32 = 264.;
/// The collapsed sidebar: a column of icons.
const RAIL: f32 = 48.;
/// What the conversation keeps before the sidebar stops sharing the window with it.
const ROOM: f32 = 460.;
const BAR: f32 = 44.;
const SLIDE: Duration = Duration::from_millis(200);
/// The composer's way from the middle to the bottom.
const SETTLE: Duration = Duration::from_millis(320);

/// What only the separate window has.
#[derive(Default)]
pub(super) struct Desktop {
    /// The user's own choice, which is remembered.
    collapsed: bool,
    /// Opened over the conversation in a window too narrow for both.
    peek: bool,
    /// Set while the sidebar changes width: whether it moves over the conversation.
    sliding: Option<(bool, Task<()>)>,
    history_scroll: ScrollHandle,
    history_focus: Option<FocusHandle>,
    /// The conversation whose composer is on its way down.
    settling: Option<(u64, Task<()>)>,
}

/// Whether the window lacks room for the sidebar beside the conversation.
fn narrow(w: &Window) -> bool {
    f32::from(w.viewport_size().width) < SIDEBAR * ui_scale().max(1.) + ROOM
}

/// One of the two contents of a moving sidebar, fading as the width changes.
fn fading(id: &'static str, shown: bool, content: Stateful<Div>) -> AnyElement {
    div()
        .absolute()
        .top_0()
        .left_0()
        .h_full()
        .child(content)
        .with_animation(
            (id, usize::from(shown)),
            Animation::new(SLIDE).with_easing(gpui::ease_in_out),
            move |d, t| d.opacity(if shown { t } else { 1. - t }),
        )
        .into_any_element()
}

/// A column of readable width in the middle of whatever room there is.
fn centered(child: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .items_center()
        .child(
            div()
                .w_full()
                .max_w(px(COLUMN * ui_scale()))
                .flex()
                .flex_col()
                .child(child),
        )
}

fn nav_row(id: &'static str, glyph: &str, label: String, p: Palette) -> Stateful<Div> {
    row()
        .id(id)
        .w_full()
        .flex_shrink_0()
        .gap(px(10.))
        .h(rem_px(34.))
        .px(px(PAD))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .tab_index(0)
        .hover(|d| d.bg(p.hover))
        .focus_visible(|d| d.border_color(p.accent))
        .child(
            icon(glyph)
                .size(px(BUTTON_ICON))
                .flex_shrink_0()
                .text_color(p.accent),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(rem_px(12.5))
                .child(label),
        )
}

impl AssistantPanel {
    /// Reads the remembered layout as the panel moves into its window.
    pub(super) fn enter_desktop(&mut self, cx: &mut Context<Self>) {
        self.desktop = Desktop {
            collapsed: cx
                .global::<crate::AppController>()
                .prefs
                .clippy_window
                .collapsed,
            history_focus: Some(cx.focus_handle()),
            ..Default::default()
        };
        // The history is beside the conversation here, not in place of it.
        if self.view == View::History {
            self.view = View::Chat;
        }
    }

    /// The first message of a conversation sends the composer to the bottom.
    pub(super) fn settle_composer(&mut self, cx: &mut Context<Self>) {
        if !self.popped || cx.reduce_motion() {
            return;
        }
        let id = self.conversations[self.current].id;
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update(cx, |s, cx| {
                s.desktop.settling = None;
                cx.notify();
            });
        });
        self.desktop.settling = Some((id, task));
    }

    /// Returns whether Escape had a sidebar to close.
    pub(super) fn close_peek(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.desktop.peek;
        if open {
            self.set_sidebar(false, true, cx);
        }
        open
    }

    fn set_sidebar(&mut self, open: bool, narrow: bool, cx: &mut Context<Self>) {
        if narrow {
            if self.desktop.peek == open {
                return;
            }
            self.desktop.peek = open;
        } else {
            if self.desktop.collapsed != open {
                return;
            }
            self.desktop.collapsed = !open;
            let mut prefs = cx.global::<crate::AppController>().prefs.clone();
            prefs.clippy_window.collapsed = !open;
            crate::profiles_window::persist_prefs(prefs, cx);
        }
        self.desktop.sliding = (!cx.reduce_motion()).then(|| {
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SLIDE).await;
                let _ = this.update(cx, |s, cx| {
                    s.desktop.sliding = None;
                    cx.notify();
                });
            });
            (narrow, task)
        });
        cx.notify();
    }

    pub(super) fn toggle_sidebar(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let narrow = narrow(w);
        let open = if narrow {
            !self.desktop.peek
        } else {
            self.desktop.collapsed
        };
        self.set_sidebar(open, narrow, cx);
        // What had the keyboard may be gone with the old shape, and the shortcut with it.
        if self.view == View::Chat {
            self.focus_composer(w, cx);
        } else {
            w.focus(&self.focus, cx);
        }
    }

    fn search_conversations(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.set_sidebar(true, narrow(w), cx);
        self.search.update(cx, |input, cx| input.focus(w, cx));
    }

    fn browse_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.set_sidebar(true, narrow(w), cx);
        self.search
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.desktop
            .history_scroll
            .set_offset(point(px(0.), px(0.)));
        if let Some(focus) = &self.desktop.history_focus {
            w.focus(focus, cx);
        }
    }

    pub(super) fn desktop(&self, p: Palette, w: &Window, cx: &Context<Self>) -> Div {
        let narrow = narrow(w);
        let sliding = self
            .desktop
            .sliding
            .as_ref()
            .is_some_and(|(over, _)| *over == narrow);
        let docked = !narrow && !self.desktop.collapsed;
        let base = self.side_panel("clippy-sidebar", docked, sliding && !narrow, p, w, cx);
        let radii = window_frame_radii(w, cx);
        let overlay = (narrow && (self.desktop.peek || sliding)).then(|| {
            let open = self.desktop.peek;
            let scrim = div()
                .id("clippy-sidebar-scrim")
                .flex_1()
                .h_full()
                .bg(gpui::black().opacity(0.3))
                .rounded_tr(radii.top_right)
                .rounded_br(radii.bottom_right)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.close_peek(cx);
                }));
            let scrim = if sliding {
                scrim
                    .with_animation(
                        ("clippy-scrim", usize::from(open)),
                        Animation::new(SLIDE).with_easing(gpui::ease_in_out),
                        move |d, t| d.opacity(if open { t } else { 1. - t }),
                    )
                    .into_any_element()
            } else {
                scrim.into_any_element()
            };
            div()
                .absolute()
                .inset_0()
                .flex()
                .occlude()
                .child(
                    div()
                        .h_full()
                        .flex_shrink_0()
                        .shadow_lg()
                        .child(self.side_panel("clippy-sidebar-over", open, sliding, p, w, cx)),
                )
                .child(scrim)
        });
        div()
            .relative()
            .flex()
            .size_full()
            .child(base)
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.desktop_bar(p, w, cx))
                    .child(self.desktop_body(p, w, cx)),
            )
            .children(overlay)
    }

    /// The sidebar in either shape, or on the way from one to the other.
    fn side_panel(
        &self,
        id: &'static str,
        open: bool,
        moving: bool,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let scale = ui_scale().max(1.);
        let (side, rail) = (SIDEBAR * scale, RAIL * scale);
        let radii = window_frame_radii(w, cx);
        let frame = div()
            .id(id)
            .relative()
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .bg(p.rail)
            .rounded_tl(radii.top_left)
            .rounded_bl(radii.bottom_left)
            .border_r_1()
            .border_color(p.line.opacity(0.65));
        // Each content keeps its own width, so nothing reflows while the frame moves.
        let full = |s: &Self| s.sidebar(side - 1., p, w, cx);
        let bare = |s: &Self| s.rail(rail - 1., p, w, cx);
        if !moving {
            return if open {
                frame.w(px(side)).child(full(self))
            } else {
                frame.w(px(rail)).child(bare(self))
            }
            .into_any_element();
        }
        let full = fading("clippy-sidebar-full-fade", open, full(self));
        let bare = fading("clippy-rail-fade", !open, bare(self));
        // The one arriving is painted last, and so takes the clicks.
        let contents = if open { [bare, full] } else { [full, bare] };
        frame
            .children(contents)
            .with_animation(
                (id, usize::from(open)),
                Animation::new(SLIDE).with_easing(gpui::ease_in_out),
                move |d, t| {
                    let open_by = if open { t } else { 1. - t };
                    d.w(px(rail + (side - rail) * open_by))
                },
            )
            .into_any_element()
    }

    fn rail(&self, width: f32, p: Palette, w: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let radii = window_frame_radii(w, cx);
        let bar = TitleBar::new()
            .h(rem_px(BAR))
            .bg(p.rail)
            .border_color(gpui::transparent_black())
            .rounded_tl(radii.top_left)
            .rounded_tr(px(0.))
            .pl(px(0.))
            .window_controls(false)
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(icon("clippy").size(px(18.)).text_color(p.accent)),
            );
        let button = |id: &'static str, glyph: &str, label: String| {
            round_button(id, glyph, label, false, p, cx)
        };
        col()
            .id("clippy-rail")
            .w(px(width))
            .h_full()
            .items_center()
            .child(bar)
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        button(
                            "assistant-rail-expand",
                            "panel-left-open",
                            format!("{} (Ctrl+B)", i18n::t("assistant-sidebar-show")),
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.toggle_sidebar(w, cx))),
                    )
                    .child(
                        button("assistant-rail-new", "square-pen", i18n::t("assistant-new"))
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.close_peek(cx);
                                s.new_conversation(w, cx);
                            })),
                    )
                    .child(
                        button(
                            "assistant-rail-search",
                            "search",
                            i18n::t("assistant-history-search"),
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.search_conversations(w, cx))),
                    )
                    .child(
                        button(
                            "assistant-rail-history",
                            "clock",
                            i18n::t("assistant-history"),
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.browse_history(w, cx))),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .py(px(GAP))
                    .border_t_1()
                    .border_color(p.line.opacity(0.65))
                    .child(
                        button(
                            "assistant-rail-settings",
                            "settings",
                            i18n::t("assistant-open-settings"),
                        )
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::OpenSettings))),
                    ),
            )
    }

    fn sidebar(&self, width: f32, p: Palette, w: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let radii = window_frame_radii(w, cx);
        let bar = TitleBar::new()
            .h(rem_px(BAR))
            .bg(p.rail)
            .border_color(gpui::transparent_black())
            .rounded_tl(radii.top_left)
            .rounded_tr(px(0.))
            .pl(px(PAD))
            .window_controls(false)
            .child(
                row()
                    .gap(px(GAP))
                    .child(icon("clippy").size(px(18.)).text_color(p.accent))
                    .child(
                        div()
                            .text_size(rem_px(13.5))
                            .font_weight(FontWeight::BOLD)
                            .child(NAME),
                    ),
            )
            .child(
                div().pr(px(GAP)).occlude().child(
                    round_button(
                        "assistant-sidebar-hide",
                        "panel-left-close",
                        format!("{} (Ctrl+B)", i18n::t("assistant-sidebar-hide")),
                        false,
                        p,
                        cx,
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.toggle_sidebar(w, cx))),
                ),
            );
        let list = self.saved_list(col().w_full().flex_shrink_0().gap(px(2.)), true, p, cx);
        col()
            .id("clippy-sidebar-full")
            .w(px(width))
            .h_full()
            .child(bar)
            .child(
                col()
                    .w_full()
                    .flex_shrink_0()
                    .px(px(GAP))
                    .gap(px(6.))
                    .child(
                        nav_row(
                            "assistant-sidebar-new",
                            "square-pen",
                            i18n::t("assistant-new"),
                            p,
                        )
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.close_peek(cx);
                            s.new_conversation(w, cx);
                        })),
                    )
                    .child(self.search_field(p, w, cx)),
            )
            .child(
                div()
                    .id("assistant-sidebar-history")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(px(GAP))
                    .py(px(GAP))
                    .overflow_y_scroll()
                    .track_scroll(&self.desktop.history_scroll)
                    .when_some(self.desktop.history_focus.as_ref(), |d, focus| {
                        d.track_focus(focus)
                    })
                    .child(list),
            )
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .p(px(GAP))
                    .border_t_1()
                    .border_color(p.line.opacity(0.65))
                    .child(
                        nav_row(
                            "assistant-sidebar-settings",
                            "settings",
                            i18n::t("assistant-open-settings"),
                            p,
                        )
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::OpenSettings))),
                    ),
            )
    }

    fn desktop_bar(&self, p: Palette, w: &Window, cx: &Context<Self>) -> Div {
        let linux = cfg!(target_os = "linux");
        let radii = window_frame_radii(w, cx);
        let bar = TitleBar::new()
            .h(rem_px(BAR))
            .bg(p.bg)
            .border_color(p.line.opacity(0.5))
            .rounded_tl(px(0.))
            .rounded_tr(radii.top_right)
            .pl(px(PAD))
            .window_controls(!linux)
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(GAP))
                    .pr(px(GAP))
                    .when(self.conversations[self.current].name.is_some(), |d| {
                        d.child(self.heading(cx))
                    }),
            )
            .child(
                row()
                    .flex_shrink_0()
                    .gap(px(2.))
                    .pr(px(GAP))
                    .occlude()
                    .child(
                        round_button(
                            "assistant-settings-toggle",
                            "settings-2",
                            i18n::t("assistant-settings"),
                            self.view == View::Settings,
                            p,
                            cx,
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.show(View::Settings, w, cx))),
                    )
                    .child(
                        round_button(
                            "assistant-dock",
                            "panel-right",
                            i18n::t("assistant-dock"),
                            false,
                            p,
                            cx,
                        )
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Dock))),
                    ),
            )
            .when(linux, |bar| {
                bar.child(window_controls_row(w, p, crate::assistant_window::closed))
            });
        div()
            .w_full()
            .flex_shrink_0()
            .when(cfg!(target_os = "windows"), |d| {
                d.on_mouse_up(MouseButton::Right, |_, _, _| {
                    clipx_platform::show_native_window_menu_at_cursor();
                })
            })
            .child(bar)
    }

    /// The conversation and the composer. An empty one holds them in the middle of the
    /// window; the same three boxes then share the height differently.
    fn desktop_body(&self, p: Palette, w: &Window, cx: &Context<Self>) -> Div {
        let conversation = &self.conversations[self.current];
        let chat = self.view == View::Chat;
        let fresh = chat && conversation.turns.is_empty() && self.config.configured;
        let body = match self.view {
            View::Settings => self.preferences(p, cx),
            _ if fresh => self.greeting(p),
            _ => self.chat(p, cx),
        }
        .px(px(GUTTER))
        .flex_shrink_0();
        let body = centered(body).when(!fresh, |d| d.flex_grow(1.));
        let body = if cx.reduce_motion() {
            body.into_any_element()
        } else {
            body.with_animation(
                (self.view.key(), self.current),
                Animation::new(Duration::from_millis(180)).with_easing(gpui::ease_in_out),
                |d, t| d.opacity(t),
            )
            .into_any_element()
        };
        let jump = chat && !conversation.turns.is_empty() && !self.at_bottom();
        let above = div()
            .relative()
            .flex_grow(1.)
            .flex_basis(px(0.))
            .min_h_0()
            .w_full()
            .child(
                scroll_area(&self.scroll)
                    // The greeting rests on the composer.
                    .when(fresh, |d| d.child(div().flex_grow(1.)))
                    .child(body),
            )
            .when(!fresh, |d| d.vertical_scrollbar(&self.scroll))
            .when(jump, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(GAP))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .rounded(px(PILL))
                                .border_1()
                                .border_color(p.line)
                                .bg(p.elevated)
                                .child(
                                    round_button(
                                        "assistant-jump",
                                        "arrow-down",
                                        i18n::t("assistant-jump"),
                                        false,
                                        p,
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        |s, _, _, cx| {
                                            s.scroll.scroll_to_bottom();
                                            cx.notify();
                                        },
                                    )),
                                ),
                        ),
                )
            });
        let settling = self
            .desktop
            .settling
            .as_ref()
            .is_some_and(|(id, _)| *id == conversation.id);
        // The room under the composer: half the window while fresh, then none.
        let below = div().flex_basis(px(0.)).min_h_0().w_full();
        let below = if fresh {
            below
                .id("assistant-starting-points")
                .flex_grow(1.)
                .overflow_y_scroll()
                .child(centered(self.starting_points(p, cx)))
                .into_any_element()
        } else if chat && settling {
            below
                .with_animation(
                    ("assistant-settle", conversation.id as usize),
                    Animation::new(SETTLE).with_easing(gpui::ease_in_out),
                    |d, t| d.flex_grow(1. - t),
                )
                .into_any_element()
        } else {
            below.flex_grow(0.).into_any_element()
        };
        col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(above)
            .when(chat, |d| d.child(centered(self.composer(p, w, cx))))
            .child(below)
    }

    fn greeting(&self, p: Palette) -> Div {
        col()
            .w_full()
            .items_center()
            .gap(px(GAP))
            .py(px(20.))
            .text_center()
            .child(
                div()
                    .size(px(48.))
                    .mb(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(PAD))
                    .bg(p.accent.opacity(0.12))
                    .child(icon("clippy").size(px(26.)).text_color(p.accent)),
            )
            .child(
                div()
                    .w_full()
                    .text_size(rem_px(22.))
                    .font_weight(FontWeight::BOLD)
                    .whitespace_normal()
                    .child(i18n::t("assistant-greeting")),
            )
            .child(
                div()
                    .w_full()
                    .text_color(p.dim)
                    .whitespace_normal()
                    .child(i18n::t("assistant-intro")),
            )
    }

    fn starting_points(&self, p: Palette, cx: &Context<Self>) -> Div {
        let chips = SUGGESTIONS.iter().enumerate().map(|(i, (glyph, key))| {
            let prompt = i18n::t(key);
            row()
                .id(("assistant-starting-point", i))
                .gap(px(6.))
                .max_w_full()
                .px(px(PAD))
                .py(px(6.))
                .rounded(px(PILL))
                .border_1()
                .border_color(p.line)
                .cursor_pointer()
                .tab_index(0)
                .hover(|d| d.bg(p.hover))
                .focus_visible(|d| d.border_color(p.accent))
                .child(
                    icon(glyph)
                        .size(px(12.))
                        .flex_shrink_0()
                        .text_color(p.accent),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(rem_px(11.5))
                        .child(prompt.clone()),
                )
                .on_click(cx.listener(move |s, _, _, cx| s.ask(prompt.clone(), cx)))
        });
        row()
            .w_full()
            .flex_wrap()
            .justify_center()
            .px(px(GUTTER))
            .py(px(GAP))
            .children(chips)
    }
}
