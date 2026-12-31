use super::*;
use gpui_component::Side;
use gpui_component::button::ButtonCustomVariant;
use gpui_component::kbd::Kbd;
use std::rc::Rc;

fn is_shortcut_hint(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s.chars().count() > 28 {
        return false;
    }
    let upper = s.to_ascii_uppercase();
    if upper.contains("CTRL")
        || upper.contains("ALT")
        || upper.contains("SHIFT")
        || upper.contains("CMD")
        || upper.contains("SUPER")
        || upper.contains("META")
        || upper.contains('+')
    {
        return true;
    }
    matches!(
        upper.as_str(),
        "ENTER"
            | "ESC"
            | "ESCAPE"
            | "TAB"
            | "SPACE"
            | "DEL"
            | "DELETE"
            | "F1"
            | "F2"
            | "F3"
            | "F4"
            | "F5"
            | "F6"
            | "F7"
            | "F8"
            | "F9"
            | "F10"
            | "F11"
            | "F12"
    )
}

/// Splits an embedded trailing keyboard shortcut suffix from a localized tooltip string.
/// Supports both double-space suffixes (`"Settings  Ctrl+,"`) and parenthesized hints
/// (`"Collapse sidebar (Ctrl+B)"`) without affecting ordinary prose parentheses.
pub fn split_tooltip_shortcut(text: &str) -> (&str, Option<&str>) {
    if let Some((label, shortcut)) = text.rsplit_once("  ") {
        let label = label.trim();
        let shortcut = shortcut.trim();
        if !label.is_empty() && !shortcut.is_empty() {
            return (label, Some(shortcut));
        }
    }
    if let Some(without_close) = text.trim_end().strip_suffix(')')
        && let Some((label, inner)) = without_close.rsplit_once('(')
    {
        let label = label.trim_end();
        let shortcut = inner.trim();
        if !label.is_empty() && is_shortcut_hint(shortcut) {
            return (label, Some(shortcut));
        }
    }
    (text, None)
}

/// Shared ClipX tooltip view rendered inside GPUI/`gpui-component`'s native `TooltipOverlay`
/// so delay, edge clamping, cursor pass-through, close-on-leave, close-on-click, and cleanup
/// work identically across every window without orphan overlays.
///
/// Supports both string-parsed shortcuts (`"Settings  Ctrl+,"`) and live GPUI keybinding
/// resolution via `with_action`, keeping every keyboard shortcut pill visually identical
/// (rounded container, subtle contrasting background, monospace font, centered alignment).
type TooltipAction = (Rc<Box<dyn gpui::Action>>, Option<SharedString>);

pub struct ClipxTooltip {
    text: SharedString,
    shortcut: Option<SharedString>,
    action: Option<TooltipAction>,
}

impl ClipxTooltip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        let raw: SharedString = text.into();
        let (label, sc) = split_tooltip_shortcut(raw.as_ref());
        match sc {
            Some(shortcut) => Self {
                text: label.to_string().into(),
                shortcut: Some(shortcut.to_string().into()),
                action: None,
            },
            None => Self {
                text: raw,
                shortcut: None,
                action: None,
            },
        }
    }

    pub fn with_action(
        text: impl Into<SharedString>,
        action: Rc<Box<dyn gpui::Action>>,
        context: Option<SharedString>,
    ) -> Self {
        let raw: SharedString = text.into();
        let (label, fallback_sc) = split_tooltip_shortcut(raw.as_ref());
        Self {
            text: label.to_string().into(),
            shortcut: fallback_sc.map(|s| s.to_string().into()),
            action: Some((action, context)),
        }
    }

    pub fn build(self, _: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|_| self).into()
    }
}

impl Render for ClipxTooltip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let ft = FloatingTokens::from_palette(p);
        let reduce = cx
            .try_global::<AppController>()
            .is_some_and(|c| c.prefs.reduce);
        let primary = primary_font(cx);
        let mono = mono_font(cx);

        let resolved_kbd = self.action.as_ref().and_then(|(action, ctx)| {
            Kbd::binding_for_action(action.as_ref().as_ref(), ctx.as_deref(), window)
        });
        let shortcut_el: Option<AnyElement> = if let Some(kbd) = resolved_kbd {
            Some(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(4.))
                    .bg(ft.kbd_bg)
                    .border_1()
                    .border_color(ft.popup_border.opacity(0.6))
                    .font_family(mono.clone())
                    .text_size(rem_px(10.5))
                    .line_height(rem_px(14.))
                    .text_color(p.text_secondary)
                    .child(kbd.appearance(false))
                    .into_any_element(),
            )
        } else {
            self.shortcut.clone().map(|sc| {
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(4.))
                    .bg(ft.kbd_bg)
                    .border_1()
                    .border_color(ft.popup_border.opacity(0.6))
                    .font_family(mono)
                    .text_size(rem_px(10.5))
                    .line_height(rem_px(14.))
                    .text_color(p.text_secondary)
                    .child(sc)
                    .into_any_element()
            })
        };

        let body = row()
            .id("clipx-tooltip")
            .px(px(9.))
            .py(px(5.))
            .gap(px(8.))
            .items_center()
            .rounded(ft.tooltip_radius)
            .bg(p.tooltip_bg)
            .border_1()
            .border_color(ft.popup_border)
            .shadow(ft.popup_shadow)
            .font_family(primary)
            .text_size(rem_px(12.))
            .line_height(rem_px(16.))
            .text_color(p.text)
            .child(div().whitespace_nowrap().child(self.text.clone()))
            .when_some(shortcut_el, |d, sc| d.child(sc));

        // Subtle outer margin prevents the shadow from clipping against screen edges.
        let wrapped = div().p(px(4.)).child(body);
        if reduce {
            wrapped.into_any_element()
        } else {
            wrapped
                .with_spring(
                    "clipx-tooltip-fade",
                    link_bar_spring(1.0, false),
                    |el, t| el.opacity(t.clamp(0.0, 1.0)),
                )
                .into_any_element()
        }
    }
}

/// Convenience builder compatible with `.tooltip(widgets::tooltip(text))`.
pub fn tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |w, cx| ClipxTooltip::new(text.clone()).build(w, cx)
}

/// Convenience builder resolving a live GPUI keybinding for `action` inside `context`.
pub fn tooltip_with_action(
    text: impl Into<SharedString>,
    action: &dyn gpui::Action,
    context: Option<&'static str>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    let action = Rc::new(action.boxed_clone());
    let context = context.map(SharedString::from);
    move |w, cx| {
        ClipxTooltip::with_action(text.clone(), action.clone(), context.clone()).build(w, cx)
    }
}

/// Wraps any element (such as a `gpui_component::Button`) in a ClipX tooltip container so
/// every tooltip in the app shares the exact same `ClipxTooltip` visual identity.
pub fn with_tooltip(
    id: impl Into<ElementId>,
    tip: impl Into<SharedString>,
    child: impl IntoElement,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .flex()
        .items_center()
        .tooltip(tooltip(tip))
        .child(child)
}

/// Wraps any element in a ClipX tooltip that pulls its keyboard shortcut pill live from GPUI.
pub fn with_action_tooltip(
    id: impl Into<ElementId>,
    tip: impl Into<SharedString>,
    action: &dyn gpui::Action,
    context: Option<&'static str>,
    child: impl IntoElement,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .flex()
        .items_center()
        .tooltip(tooltip_with_action(tip, action, context))
        .child(child)
}

/// Height and corner radius shared by every control of a Settings row: buttons, droplists
/// and text fields.
pub(crate) const CONTROL_HEIGHT: f32 = 30.;
pub(crate) const CONTROL_RADIUS: f32 = 7.;

/// An action button of Settings, drawn like the droplists beside it.
pub(crate) fn settings_button(id: impl Into<ElementId>, p: Palette, cx: &App) -> Button {
    shape_settings_button(Button::new(id))
        .custom(droplist_settings_trigger_variant(p, cx))
        .bg(p.elevated)
}

/// The highlighted action of a group, with the same shape as [`settings_button`].
pub(crate) fn settings_primary_button(id: impl Into<ElementId>) -> Button {
    shape_settings_button(Button::new(id)).primary()
}

fn shape_settings_button(button: Button) -> Button {
    button
        .small()
        .h(px(CONTROL_HEIGHT))
        .px(px(12.))
        .gap(px(6.))
        .flex_shrink_0()
        .rounded(px(CONTROL_RADIUS))
        .text_size(rem_px(12.5))
}

/// A square [`settings_button`] that only shows an icon.
pub(crate) fn settings_icon_button(
    id: impl Into<ElementId>,
    glyph: &str,
    p: Palette,
    cx: &App,
) -> Button {
    settings_button(id, p, cx)
        .w(px(CONTROL_HEIGHT))
        .px_0()
        .icon(icon(glyph).size(px(14.)))
}

/// The frame of a text or number field: the same height and border as the droplists.
pub(crate) fn settings_field(invalid: bool, p: Palette) -> Div {
    div()
        .h(px(CONTROL_HEIGHT))
        .flex()
        .items_center()
        .rounded(px(CONTROL_RADIUS))
        .border_1()
        .border_color(if invalid { p.bad } else { p.line })
        .bg(p.bg)
        .hover(move |d| d.border_color(if invalid { p.bad } else { p.dim }))
        .in_focus(move |d| d.border_color(if invalid { p.bad } else { p.accent }))
}

/// Custom button variant for ClipX Droplist triggers using centralized `FloatingTokens`.
pub fn droplist_trigger_variant(p: Palette, cx: &App) -> ButtonCustomVariant {
    let ft = FloatingTokens::from_palette(p);
    ButtonCustomVariant::new(cx)
        .color(p.input_bg)
        .foreground(p.text)
        .hover(ft.item_hover_bg)
        .hover_foreground(p.text)
        .active(ft.item_pressed_bg)
}

/// Minimalist trigger variant for compact embedded selectors: transparent at rest, subtle rounded hover.
pub fn droplist_minimal_trigger_variant(p: Palette, cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(gpui::transparent_black())
        .foreground(p.text)
        .hover(p.hover)
        .hover_foreground(p.text)
        .active(p.selected)
}

/// Settings trigger variant with a permanent elevated rounded surface and subtle border
/// contrasting against Settings group cards (`p.rail`) across all built-in themes.
pub fn droplist_settings_trigger_variant(p: Palette, cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(p.line)
        .foreground(p.text)
        .hover(p.hover)
        .hover_foreground(p.text)
        .active(p.selected)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DroplistStyle {
    Standard,
    Minimal,
    Settings,
}

type DroplistApply = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

/// Shared ClipX Droplist rendered via `RenderOnce` so each instance maintains keyed open state
/// for smooth synchronized chevron rotation (respecting Reduce Motion) without changing caller APIs.
#[derive(IntoElement)]
pub struct ClipxDroplist {
    id: ElementId,
    label: String,
    options: Vec<String>,
    selected: Option<usize>,
    full_width: bool,
    disabled: bool,
    style: DroplistStyle,
    max_h: Pixels,
    p: Palette,
    apply: DroplistApply,
}

impl RenderOnce for ClipxDroplist {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open_key = SharedString::from(format!("droplist-open:{:?}", self.id));
        let chev_key = SharedString::from(format!("droplist-chev:{:?}", self.id));
        let open_state = window.use_keyed_state(open_key, cx, |_, _| false);
        let is_open = *open_state.read(cx);
        let reduce = cx
            .try_global::<AppController>()
            .is_some_and(|c| c.prefs.reduce);
        let ft = FloatingTokens::from_palette(self.p);
        let label_shared: SharedString = self.label.clone().into();
        let target_rad = if is_open { std::f32::consts::PI } else { 0.0 };

        let is_minimal = self.style == DroplistStyle::Minimal;
        let is_settings = self.style == DroplistStyle::Settings;
        let variant = match self.style {
            DroplistStyle::Standard => droplist_trigger_variant(self.p, cx),
            DroplistStyle::Minimal => droplist_minimal_trigger_variant(self.p, cx),
            DroplistStyle::Settings => droplist_settings_trigger_variant(self.p, cx),
        };
        let mut trigger = Button::new(self.id)
            .custom(variant)
            .small()
            .h(px(if is_minimal { 28. } else { CONTROL_HEIGHT }))
            .rounded(px(if is_minimal { 6. } else { CONTROL_RADIUS }))
            .border_1()
            .border_color(if is_open {
                self.p.accent
            } else if is_minimal {
                gpui::transparent_black()
            } else if is_settings {
                self.p.line
            } else {
                ft.popup_border
            })
            .px(px(if is_minimal { 8. } else { 10. }))
            .gap(px(if is_minimal { 6. } else { 8. }))
            .justify_between()
            .disabled(self.disabled)
            .font_family(primary_font(cx))
            .text_size(rem_px(12.5))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(is_minimal && !self.full_width, |d| d.text_right())
                    .when(!is_minimal || self.full_width, |d| d.text_left())
                    .text_color(if self.disabled {
                        self.p.text_disabled
                    } else if is_minimal {
                        self.p.text_secondary
                    } else {
                        self.p.text
                    })
                    .child(label_shared),
            )
            .child(
                div()
                    .w(px(14.))
                    .h(px(14.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        icon("chevron-down")
                            .size(px(13.))
                            .text_color(if self.disabled {
                                self.p.text_disabled
                            } else {
                                self.p.dim
                            })
                            .with_spring(
                                chev_key,
                                link_bar_spring(target_rad, reduce),
                                |i, rad| i.rotate(Radians(rad)),
                            ),
                    ),
            );
        if is_settings {
            trigger = trigger.bg(self.p.elevated);
        }
        if self.full_width {
            trigger = trigger.w_full();
        }
        let open_cb_state = open_state.clone();
        let options = self.options;
        let selected = self.selected;
        let label = self.label;
        let max_h = self.max_h;
        let apply = self.apply;
        trigger
            .dropdown_menu(move |mut menu, _, _| {
                menu = menu
                    .check_side(Side::Right)
                    .scrollable(true)
                    .max_h(max_h)
                    .min_w(px(140.));
                for (i, item) in options.iter().enumerate() {
                    let is_checked = match selected {
                        Some(sel) => sel == i,
                        None => item == &label,
                    };
                    let apply = apply.clone();
                    menu = menu.item(
                        PopupMenuItem::new(item.clone())
                            .checked(is_checked)
                            .on_click(move |_, w, cx| {
                                apply(i, w, cx);
                            }),
                    );
                }
                menu
            })
            .on_open_change(move |open, _, cx| {
                open_cb_state.update(cx, |s, cx| {
                    if *s != *open {
                        *s = *open;
                        cx.notify();
                    }
                });
            })
    }
}

/// Shared ClipX Droplist helper used across Settings, Custom Download, Batch Download,
/// and Terminal. Renders a theme-aware trigger with centered animated chevron and full hitbox,
/// opening a native GPUI `PopupMenu` (Wayland `extend_beyond_window`, edge flipping, click-outside
/// dismiss, keyboard navigation, and `Esc` closing only the droplist) with right-aligned
/// checkmarks and smooth scrollbar support for long lists.
#[allow(clippy::too_many_arguments)]
pub fn droplist<V: 'static>(
    id: impl Into<ElementId>,
    label: String,
    options: Vec<String>,
    selected: Option<usize>,
    full_width: bool,
    disabled: bool,
    max_h: Pixels,
    p: Palette,
    cx: &Context<V>,
    apply: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) + 'static,
) -> AnyElement {
    let weak = cx.weak_entity();
    let apply = Rc::new(apply);
    ClipxDroplist {
        id: id.into(),
        label,
        options,
        selected,
        full_width,
        disabled,
        style: DroplistStyle::Standard,
        max_h,
        p,
        apply: Rc::new(move |i, w, cx| {
            let _ = weak.update(cx, |v, cx| {
                apply(v, i, w, cx);
                cx.notify();
            });
        }),
    }
    .into_any_element()
}

/// Minimalist ClipX Droplist variant for compact embedded selectors (transparent at rest).
#[allow(clippy::too_many_arguments)]
pub fn droplist_minimal<V: 'static>(
    id: impl Into<ElementId>,
    label: String,
    options: Vec<String>,
    selected: Option<usize>,
    full_width: bool,
    disabled: bool,
    max_h: Pixels,
    p: Palette,
    cx: &Context<V>,
    apply: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) + 'static,
) -> AnyElement {
    let weak = cx.weak_entity();
    let apply = Rc::new(apply);
    ClipxDroplist {
        id: id.into(),
        label,
        options,
        selected,
        full_width,
        disabled,
        style: DroplistStyle::Minimal,
        max_h,
        p,
        apply: Rc::new(move |i, w, cx| {
            let _ = weak.update(cx, |v, cx| {
                apply(v, i, w, cx);
                cx.notify();
            });
        }),
    }
    .into_any_element()
}

/// Settings ClipX Droplist variant with permanent elevated rounded surface background,
/// subtle border, consistent height/padding, and crisp hover/open states across all themes.
#[allow(clippy::too_many_arguments)]
pub fn droplist_settings<V: 'static>(
    id: impl Into<ElementId>,
    label: String,
    options: Vec<String>,
    selected: Option<usize>,
    full_width: bool,
    disabled: bool,
    max_h: Pixels,
    p: Palette,
    cx: &Context<V>,
    apply: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) + 'static,
) -> AnyElement {
    let weak = cx.weak_entity();
    let apply = Rc::new(apply);
    ClipxDroplist {
        id: id.into(),
        label,
        options,
        selected,
        full_width,
        disabled,
        style: DroplistStyle::Settings,
        max_h,
        p,
        apply: Rc::new(move |i, w, cx| {
            let _ = weak.update(cx, |v, cx| {
                apply(v, i, w, cx);
                cx.notify();
            });
        }),
    }
    .into_any_element()
}

/// Interactive per-operation destination selector shared by the Smart, Custom, and Batch
/// New Download flows. Offers "Profile default" / "Custom folder", shows the effective
/// path, and lets the user change it or restore the profile default. It only reports the
/// user's intent through the callbacks; persisting nothing on its own.
#[allow(clippy::too_many_arguments)]
pub fn destination_picker<V: 'static>(
    id_prefix: &str,
    effective_path: String,
    warn: bool,
    is_custom: bool,
    p: Palette,
    cx: &Context<V>,
    on_default: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    on_pick: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let on_default = Rc::new(on_default);
    let on_pick = Rc::new(on_pick);
    let segment = |key: &'static str, active: bool, custom: bool| {
        let on_default = on_default.clone();
        let on_pick = on_pick.clone();
        row()
            .id(SharedString::from(format!("{id_prefix}-dest-{key}")))
            .flex_1()
            .min_w_0()
            .h(rem_px(30.))
            .px(px(8.))
            .gap(px(6.))
            .justify_center()
            .rounded(px(6.))
            .cursor_pointer()
            .border_1()
            .border_color(if active { p.accent } else { p.line })
            .bg(if active { p.selected } else { p.rail })
            .text_size(rem_px(12.))
            .text_color(if active { p.text } else { p.dim })
            .hover(|d| d.text_color(p.text))
            .on_click(cx.listener(move |v, _, w, cx| {
                if custom {
                    on_pick(v, w, cx);
                } else if !active {
                    on_default(v, w, cx);
                }
                cx.notify();
            }))
            .child(
                icon(if custom { "folder-open" } else { "user-round" })
                    .size(px(13.))
                    .flex_shrink_0(),
            )
            .child(div().truncate().child(i18n::t(key)))
    };
    let path_tip = effective_path.clone();
    let path_box = row()
        .id(SharedString::from(format!("{id_prefix}-dest-path")))
        .flex_1()
        .min_w_0()
        .h(rem_px(32.))
        .px_2()
        .gap(px(7.))
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(if warn { p.warn.opacity(0.7) } else { p.line })
        .bg(p.rail)
        .overflow_hidden()
        .tooltip(tooltip(path_tip))
        .child(
            icon(if warn { "triangle-alert" } else { "folder" })
                .size(px(13.))
                .flex_shrink_0()
                .text_color(if warn { p.warn } else { p.dim }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(mono_font(cx))
                .text_size(rem_px(11.5))
                .text_color(if warn { p.warn } else { p.text_secondary })
                .child(effective_path),
        );
    let change_pick = on_pick.clone();
    let restore_default = on_default.clone();
    col()
        .w_full()
        .flex_shrink_0()
        .gap(px(6.))
        .child(
            row()
                .w_full()
                .gap_2()
                .child(segment("dest-mode-profile", !is_custom, false))
                .child(segment("dest-mode-custom", is_custom, true)),
        )
        .child(
            row()
                .w_full()
                .gap_2()
                .items_center()
                .child(path_box)
                .child(with_tooltip(
                    format!("tip-{id_prefix}-dest-change"),
                    i18n::t("tip-choose-folder"),
                    Button::new(SharedString::from(format!("{id_prefix}-dest-change")))
                        .icon_box(32., 15.)
                        .outline()
                        .flex_shrink_0()
                        .rounded(px(6.))
                        .icon(icon("folder-open").size(px(15.)))
                        .on_click(cx.listener(move |v, _, w, cx| {
                            change_pick(v, w, cx);
                            cx.notify();
                        })),
                ))
                .when(is_custom, |d| {
                    d.child(with_tooltip(
                        format!("tip-{id_prefix}-dest-restore"),
                        i18n::t("tip-dest-restore"),
                        Button::new(SharedString::from(format!("{id_prefix}-dest-restore")))
                            .icon_box(32., 15.)
                            .outline()
                            .flex_shrink_0()
                            .rounded(px(6.))
                            .icon(icon("undo-2").size(px(15.)))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                restore_default(v, w, cx);
                                cx.notify();
                            })),
                    ))
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::split_tooltip_shortcut;

    #[::core::prelude::v1::test]
    fn splits_embedded_shortcuts_without_affecting_plain_tooltips() {
        assert_eq!(
            split_tooltip_shortcut("Settings  Ctrl+,"),
            ("Settings", Some("Ctrl+,"))
        );
        assert_eq!(
            split_tooltip_shortcut("Configurações  Ctrl+,"),
            ("Configurações", Some("Ctrl+,"))
        );
        assert_eq!(
            split_tooltip_shortcut("Toggle sidebar  Ctrl+B"),
            ("Toggle sidebar", Some("Ctrl+B"))
        );
        assert_eq!(
            split_tooltip_shortcut("Collapse sidebar (Ctrl+B)"),
            ("Collapse sidebar", Some("Ctrl+B"))
        );
        assert_eq!(
            split_tooltip_shortcut("Recolher barra lateral (Ctrl+B)"),
            ("Recolher barra lateral", Some("Ctrl+B"))
        );
        assert_eq!(
            split_tooltip_shortcut("Expand sidebar (Ctrl+Shift+L)"),
            ("Expand sidebar", Some("Ctrl+Shift+L"))
        );
        assert_eq!(
            split_tooltip_shortcut("Rename (F2)"),
            ("Rename", Some("F2"))
        );
        assert_eq!(
            split_tooltip_shortcut("Preview mode (simulated data)"),
            ("Preview mode (simulated data)", None)
        );
        assert_eq!(
            split_tooltip_shortcut("More options"),
            ("More options", None)
        );
        assert_eq!(split_tooltip_shortcut("Open file"), ("Open file", None));
    }

    #[::core::prelude::v1::test]
    fn settings_droplist_surface_contrasts_with_cards_in_all_themes() {
        for id in clipx_core::theme::ThemeId::ALL {
            let spec = id.spec().palette;
            assert_ne!(
                spec.elevated, spec.rail,
                "{id:?} Settings droplist bg must differ from card bg"
            );
            assert_ne!(
                spec.hover, spec.elevated,
                "{id:?} Settings droplist hover must differ from resting bg"
            );
            let fg_ratio = clipx_core::theme::contrast_ratio(spec.text, spec.elevated);
            assert!(
                fg_ratio >= 7.0,
                "{id:?} Settings droplist text/bg contrast too low: {fg_ratio:.2}"
            );
        }
    }
}
