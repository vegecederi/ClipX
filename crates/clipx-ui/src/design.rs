use super::*;
use std::borrow::Cow;
pub const UI_FONT: &str = "JetBrains Mono";
pub const META_FONT: &str = "Adwaita Mono";
pub const BODY: f32 = 14.;
pub const SECONDARY: f32 = 12.;
pub const RAIL_W: f32 = 222.;
pub const RAIL_SMALL: f32 = 62.;
pub fn load_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Bold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/AdwaitaMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/AdwaitaMono-Bold.ttf")),
    ];
    cx.text_system()
        .add_fonts(fonts)
        .expect("Load bundled fonts");
    for family in [UI_FONT, META_FONT] {
        let id = cx.text_system().resolve_font(&font(family));
        assert!(
            cx.text_system()
                .get_font_for_id(id)
                .is_some_and(|f| f.family.as_ref() == family),
            "Bundled font could not be resolved: {family}"
        );
        eprintln!("ClipX font resolved: {family}");
    }
}
pub fn spring(target: f32, reduce: bool) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(1200., 69.3, 1.))
        .to(target)
        .with_epsilon(0.005)
        .playback(if reduce {
            SpringPlayback::Completed
        } else {
            SpringPlayback::Running
        })
}
/// Critically-damped ~190ms spring for collapsible sections and smooth state reversals.
pub fn section_spring(target: f32, reduce: bool) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(520., 45.6, 1.))
        .to(target)
        .with_epsilon(0.004)
        .playback(if reduce {
            SpringPlayback::Completed
        } else {
            SpringPlayback::Running
        })
}
/// Critically-damped ~150ms spring for toggling the Downloads link bar.
pub fn link_bar_spring(target: f32, reduce: bool) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(780., 55.8, 1.))
        .to(target)
        .with_epsilon(0.004)
        .playback(if reduce {
            SpringPlayback::Completed
        } else {
            SpringPlayback::Running
        })
}
pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if path == "simple.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../assets/simple.svg"
            ))));
        }
        if path == "full.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../assets/full.svg"
            ))));
        }
        let embedded: Option<&'static [u8]> = match path {
            "icons/platforms/youtube.svg" => Some(include_bytes!(
                "../../../assets/icons/platforms/youtube.svg"
            )),
            "icons/platforms/youtube-music.svg" => Some(include_bytes!(
                "../../../assets/icons/platforms/youtube-music.svg"
            )),
            "icons/platforms/instagram.svg" => Some(include_bytes!(
                "../../../assets/icons/platforms/instagram.svg"
            )),
            "icons/platforms/x.svg" => {
                Some(include_bytes!("../../../assets/icons/platforms/x.svg"))
            }
            "icons/platforms/tiktok.svg" => {
                Some(include_bytes!("../../../assets/icons/platforms/tiktok.svg"))
            }
            "icons/platforms/facebook.svg" => Some(include_bytes!(
                "../../../assets/icons/platforms/facebook.svg"
            )),
            "icons/platforms/twitch.svg" => {
                Some(include_bytes!("../../../assets/icons/platforms/twitch.svg"))
            }
            "icons/platforms/reddit.svg" => {
                Some(include_bytes!("../../../assets/icons/platforms/reddit.svg"))
            }
            "icons/platforms/vimeo.svg" => {
                Some(include_bytes!("../../../assets/icons/platforms/vimeo.svg"))
            }
            "icons/platforms/soundcloud.svg" => Some(include_bytes!(
                "../../../assets/icons/platforms/soundcloud.svg"
            )),
            "icons/platforms/dailymotion.svg" => Some(include_bytes!(
                "../../../assets/icons/platforms/dailymotion.svg"
            )),
            _ => None,
        };
        if let Some(bytes) = embedded {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit_assets::AllAssets.load(path)
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        gpui_kit_assets::AllAssets.list(path)
    }
}
pub use clipx_core::theme::{ThemeId, ThemePreference, mix_rgb};

pub struct ActiveTheme(pub ThemeId);
impl Global for ActiveTheme {}

pub struct AccentOverride(pub Option<u32>);
impl Global for AccentOverride {}

pub fn active_theme_id(cx: &App) -> ThemeId {
    if let Some(active) = cx.try_global::<ActiveTheme>() {
        return active.0;
    }
    if Theme::global(cx).is_dark() {
        ThemeId::DefaultDark
    } else {
        ThemeId::DefaultLight
    }
}

pub fn default_accent_hex(theme_id: ThemeId) -> &'static str {
    theme_id.default_accent_hex()
}

/// Computes an accessible foreground color (`ink`) for any `#RRGGBB` accent color.
#[cfg(test)]
pub fn contrasting_ink(rgb_hex: u32) -> Hsla {
    let luminance = clipx_core::theme::relative_luminance(rgb_hex);
    if luminance > 0.36 {
        rgb(0x111622).into()
    } else {
        rgb(0xffffff).into()
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub id: ThemeId,
    pub is_dark: bool,
    // Surfaces
    pub bg: Hsla,
    pub rail: Hsla,
    pub console_bg: Hsla,
    pub elevated: Hsla,
    pub input_bg: Hsla,
    pub popover_bg: Hsla,
    pub tooltip_bg: Hsla,
    pub scrim: Hsla,
    // Borders & scrollbars
    pub line: Hsla,
    pub line_subtle: Hsla,
    pub line_active: Hsla,
    pub scrollbar_track: Hsla,
    pub scrollbar_thumb: Hsla,
    pub scrollbar_thumb_hover: Hsla,
    // Interactive states
    pub hover: Hsla,
    pub selected: Hsla,
    // Typography
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub dim: Hsla,
    pub text_disabled: Hsla,
    pub muted_icon: Hsla,
    pub placeholder: Hsla,
    // Badges
    pub badge_bg: Hsla,
    pub badge_text: Hsla,
    // Accent & primary action
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_pressed: Hsla,
    #[allow(dead_code)]
    pub accent_disabled: Hsla,
    pub ink: Hsla,
    // Semantic status colors
    pub ok: Hsla,
    pub warn: Hsla,
    pub bad: Hsla,
    pub info: Hsla,
    pub downloading: Hsla,
    pub queued: Hsla,
    pub paused: Hsla,
    pub completed: Hsla,
    pub failed: Hsla,
    pub deleted: Hsla,
    pub on_danger: Hsla,
}
impl Palette {
    pub fn for_app(cx: &App) -> Self {
        let theme_id = active_theme_id(cx);
        let override_rgb = cx.try_global::<AccentOverride>().and_then(|a| a.0);
        Self::for_theme(theme_id, override_rgb)
    }

    pub fn for_theme(theme_id: ThemeId, custom_rgb: Option<u32>) -> Self {
        let spec = theme_id.spec();
        let s = spec.palette;
        let is_dark = spec.appearance.is_dark();
        let (accent_u32, ink_u32) = match custom_rgb {
            Some(c) => {
                let lum = clipx_core::theme::relative_luminance(c);
                let ink = if lum > 0.36 { 0x111622 } else { 0xffffff };
                (c, ink)
            }
            None => (s.accent, s.accent_ink),
        };
        let accent: Hsla = rgb(accent_u32).into();
        let ink: Hsla = rgb(ink_u32).into();
        // Opaque hover/pressed tones remain visibly distinct even when layered over `p.accent`.
        let accent_hover: Hsla = rgb(mix_rgb(accent_u32, ink_u32, 0.14)).into();
        let accent_pressed: Hsla = rgb(mix_rgb(accent_u32, ink_u32, 0.24)).into();
        let accent_disabled = accent.opacity(0.42);
        let text: Hsla = rgb(s.text).into();
        Self {
            id: theme_id,
            is_dark,
            bg: rgb(s.bg).into(),
            rail: rgb(s.rail).into(),
            console_bg: rgb(s.console_bg).into(),
            elevated: rgb(s.elevated).into(),
            input_bg: rgb(s.input_bg).into(),
            popover_bg: rgb(s.popover_bg).into(),
            tooltip_bg: rgb(s.tooltip_bg).into(),
            scrim: rgb(0x000000)
                .opacity(if is_dark { 0.52 } else { 0.30 })
                .into(),
            line: rgb(s.line).into(),
            line_subtle: rgb(s.line_subtle).into(),
            line_active: rgb(s.line_active).into(),
            scrollbar_track: gpui::transparent_black(),
            scrollbar_thumb: rgb(s.scrollbar_thumb).into(),
            scrollbar_thumb_hover: rgb(s.scrollbar_thumb_hover).into(),
            hover: rgb(s.hover).into(),
            selected: rgb(s.selected).into(),
            text,
            text_secondary: rgb(s.text_secondary).into(),
            dim: rgb(s.dim).into(),
            text_disabled: text.opacity(0.45),
            muted_icon: rgb(s.muted_icon).into(),
            placeholder: rgb(s.placeholder).into(),
            badge_bg: rgb(s.badge_bg).into(),
            badge_text: rgb(s.badge_text).into(),
            accent,
            accent_hover,
            accent_pressed,
            accent_disabled,
            ink,
            ok: rgb(s.ok).into(),
            warn: rgb(s.warn).into(),
            bad: rgb(s.bad).into(),
            info: rgb(s.info).into(),
            downloading: rgb(s.downloading).into(),
            queued: rgb(s.queued).into(),
            paused: rgb(s.paused).into(),
            completed: rgb(s.completed).into(),
            failed: rgb(s.failed).into(),
            deleted: rgb(s.deleted).into(),
            on_danger: rgb(s.on_danger).into(),
        }
    }

    #[cfg(test)]
    pub fn with_accent(light: bool, custom_rgb: Option<u32>) -> Self {
        let id = if light {
            ThemeId::DefaultLight
        } else {
            ThemeId::DefaultDark
        };
        Self::for_theme(id, custom_rgb)
    }
}

#[allow(dead_code)]
pub fn info_tip(
    id: impl Into<ElementId>,
    tip: impl Into<SharedString>,
    p: Palette,
) -> impl IntoElement {
    let tip: SharedString = tip.into();
    div()
        .id(id)
        .size(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .flex_shrink_0()
        .text_color(p.muted_icon)
        .hover(|d| d.text_color(p.text))
        .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
        .child(icon("info").size(px(13.)))
}

pub fn state_label(state: clipx_core::State) -> String {
    use clipx_core::{State, i18n};
    match state {
        State::Queued => i18n::t("status-queued"),
        State::Downloading => i18n::t("status-downloading"),
        State::Processing => i18n::t("status-processing"),
        State::Paused => i18n::t("status-paused"),
        State::Completed => i18n::t("status-completed"),
        State::Failed | State::Interrupted => i18n::t("status-failed"),
        State::Cancelled => i18n::t("status-cancelled"),
    }
}

#[derive(IntoElement)]
pub struct MenuTrigger {
    inner: Stateful<Div>,
    selected: bool,
}
impl MenuTrigger {
    pub fn new(inner: Stateful<Div>) -> Self {
        Self {
            inner,
            selected: false,
        }
    }
}
impl Styled for MenuTrigger {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}
impl InteractiveElement for MenuTrigger {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.inner.interactivity()
    }
}
impl gpui_component::Selectable for MenuTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    fn is_selected(&self) -> bool {
        self.selected
    }
}
impl DropdownMenu for MenuTrigger {}
impl RenderOnce for MenuTrigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.inner
    }
}
pub fn selection_indicator(p: Palette) -> Div {
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .flex()
        .items_center()
        .child(div().h(px(22.)).w(px(3.)).rounded(px(2.)).bg(p.accent))
}

pub fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}
pub fn col() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}
pub fn icon(name: &str) -> Icon {
    Icon::default().path(format!("icons/{name}.svg"))
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Interpolates a purple -> indigo -> sky-blue gradient color for `t` in `[0.0, 1.0]`.
pub fn smart_gradient_color(t: f32, light: bool) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    let (r0, g0, b0, r1, g1, b1) = if light {
        // Deeper purple -> vibrant royal blue for strong legibility on light backgrounds
        (0x6D, 0x28, 0xD9, 0x02, 0x84, 0xC7)
    } else {
        // Luminous violet -> bright sky blue for crisp legibility on dark backgrounds
        (0xA7, 0x8B, 0xFA, 0x38, 0xBD, 0xF8)
    };
    let r = lerp_u8(r0, r1, t);
    let g = lerp_u8(g0, g1, t);
    let b = lerp_u8(b0, b1, t);
    rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32)).into()
}

/// Renders a true per-character purple-to-blue gradient label with an optional
/// animated shimmer phase (active only when `active && !reduce`).
pub fn smart_gradient_label(label: &str, light: bool, phase: f32) -> Div {
    let chars: Vec<char> = label.chars().collect();
    let denom = chars.len().saturating_sub(1).max(1) as f32;
    let mut d = div().flex().items_center().whitespace_nowrap();
    for (i, ch) in chars.into_iter().enumerate() {
        let base_t = i as f32 / denom;
        let t = ((base_t + phase) % 1.0).abs();
        let t = if t > 0.5 {
            1.0 - (t - 0.5) * 2.0
        } else {
            t * 2.0
        };
        let color = smart_gradient_color(if phase == 0.0 { base_t } else { t }, light);
        d = d.child(div().text_color(color).child(ch.to_string()));
    }
    d
}

/// Renders the Smart Download zap icon inside a subtle purple-to-blue gradient
/// glow container. Uses GPUI `linear_gradient` + `BoxShadow` and animates smoothly
/// only when `active && !reduce`.
pub fn smart_glow_zap(
    id: impl Into<ElementId>,
    light: bool,
    active: bool,
    reduce: bool,
) -> AnyElement {
    let c_purple = smart_gradient_color(0.0, light);
    let c_blue = smart_gradient_color(1.0, light);
    let badge = div()
        .size(px(18.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .bg(linear_gradient(
            135.0,
            linear_color_stop(c_purple.opacity(0.22), 0.0),
            linear_color_stop(c_blue.opacity(0.22), 1.0),
        ))
        .shadow(vec![BoxShadow {
            color: c_purple.opacity(if active { 0.55 } else { 0.30 }),
            offset: point(px(0.), px(0.)),
            blur_radius: px(if active { 7. } else { 4. }),
            spread_radius: px(0.),
            inset: false,
        }])
        .child(icon("zap").xsmall().text_color(c_blue));
    if active && !reduce {
        badge
            .with_animation(
                id.into(),
                Animation::new(Duration::from_millis(1800)).repeat(),
                |el, delta| {
                    let pulse = 0.72 + 0.28 * (delta * std::f32::consts::TAU).sin().abs();
                    el.opacity(pulse)
                },
            )
            .into_any_element()
    } else {
        badge.into_any_element()
    }
}
pub fn tool(id: impl Into<ElementId>, name: &str, tip: impl Into<SharedString>) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(icon(name))
        .tooltip(tip)
}
pub fn caption(s: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .font_family(META_FONT)
        .text_size(px(SECONDARY))
        .text_color(p.dim)
        .truncate()
        .child(s.into())
}

/// Shared fixed page header used by every tab in the main ClipX window.
/// Matches the Sidebar background (`p.rail`) in both Light and Dark themes
/// with a subtle bottom horizontal divider so scrolled content never overlaps it.
pub fn page_header(title: impl Into<SharedString>, p: Palette, actions: Vec<AnyElement>) -> Div {
    row()
        .w_full()
        .h(px(56.))
        .flex_shrink_0()
        .px_5()
        .gap_3()
        .items_center()
        .bg(p.rail)
        .border_b_1()
        .border_color(p.line)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(19.))
                .text_color(p.text)
                .child(title.into()),
        )
        .when(!actions.is_empty(), |d| {
            d.child(
                row()
                    .flex_shrink_0()
                    .items_center()
                    .gap_1()
                    .children(actions),
            )
        })
}

/// Shared conditional bottom action bar for tool pages (Converter, Compressor).
/// Right-aligned action container with subtle top divider matching the Sidebar surface.
pub fn tool_action_bar(p: Palette) -> Div {
    row()
        .w_full()
        .flex_shrink_0()
        .flex_wrap()
        .justify_end()
        .px_5()
        .py_3()
        .gap_2()
        .border_t_1()
        .border_color(p.line)
        .bg(p.rail)
        .items_center()
}
pub fn primary(
    id: &'static str,
    label: impl Into<SharedString>,
    name: &str,
    p: Palette,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    row()
        .id(id)
        .justify_center()
        .rounded(px(if id == "new" { 20. } else { 6. }))
        .px_3()
        .h(px(36.))
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .focus(|d| d.border_1().border_color(p.text))
        .bg(p.accent)
        .text_color(p.ink)
        .font_weight(FontWeight::SEMIBOLD)
        .when(id != "new", |d| {
            d.hover(|d| d.bg(p.accent_hover))
                .active(|d| d.bg(p.accent_pressed))
        })
        .child(icon(name))
        .child(label)
}
fn win_btn(
    id: &'static str,
    glyph: &str,
    danger: bool,
    p: Palette,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover_bg = if danger { p.bad.opacity(0.88) } else { p.hover };
    let active_bg = if danger { p.bad } else { p.selected };
    let hover_fg: Hsla = if danger { p.on_danger } else { p.text };
    div()
        .id(id)
        .size(px(24.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .text_color(p.dim)
        .bg(gpui::transparent_black())
        .hover(move |d| d.bg(hover_bg).text_color(hover_fg))
        .active(move |d| d.bg(active_bg).text_color(hover_fg))
        .focus(|d| d.border_1().border_color(p.accent))
        .on_mouse_down(MouseButton::Left, |_, w, cx| {
            w.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_, w, cx| {
            cx.stop_propagation();
            action(w, cx);
        })
        .child(icon(glyph).size(px(12.)))
}

#[allow(dead_code)]
pub fn title(w: &Window, p: Palette, radii: Corners<Pixels>) -> impl IntoElement {
    title_with_close(w, p, radii, close)
}

/// Main window titlebar with compact square icon-only Notifications and Settings
/// buttons placed immediately before the window controls.
pub fn title_with_actions(
    w: &Window,
    p: Palette,
    radii: Corners<Pixels>,
    notifications_el: AnyElement,
    on_settings_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let max = w.is_maximized();
    let settings_btn = div()
        .id("tb-settings-btn")
        .size(px(26.))
        .rounded(px(6.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .text_color(p.dim)
        .hover(|d| d.bg(p.hover).text_color(p.text))
        .active(|d| d.bg(p.selected).text_color(p.text))
        .focus(|d| d.border_1().border_color(p.accent))
        .tooltip(|w, cx| {
            gpui_component::tooltip::Tooltip::new(clipx_core::i18n::t("tip-titlebar-settings"))
                .build(w, cx)
        })
        .on_mouse_down(MouseButton::Left, |_, w, cx| {
            w.prevent_default();
            cx.stop_propagation();
        })
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, w, cx| {
            cx.stop_propagation();
            on_settings_click(w, cx);
        })
        .child(icon("settings").size(px(14.)));

    let bar = TitleBar::new()
        .bg(p.rail)
        .border_color(p.line)
        .rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
        .pl(px(7.))
        .window_controls(!cfg!(target_os = "linux"))
        .child(
            row()
                .gap(px(6.))
                .child(svg().path("simple.svg").size(px(20.)).text_color(p.text))
                .child(div().font_weight(FontWeight::BOLD).child(APP_NAME))
                .child(
                    caption(app_version_short(), p)
                        .text_size(px(11.))
                        .border_1()
                        .border_color(p.line)
                        .rounded(px(4.))
                        .px(px(5.))
                        .bg(p.rail),
                ),
        )
        .child(
            row()
                .gap(px(4.))
                .pr_2()
                .child(notifications_el)
                .child(settings_btn)
                .when(cfg!(target_os = "linux"), |r| {
                    r.child(win_btn("min", "minus", false, p, |w, _| {
                        w.minimize_window()
                    }))
                    .child(win_btn(
                        "max",
                        if max { "copy" } else { "square" },
                        false,
                        p,
                        |w, _| w.zoom_window(),
                    ))
                    .child(win_btn("close", "x", true, p, close))
                }),
        );
    div()
        .w_full()
        .when(cfg!(target_os = "windows"), |d| {
            d.on_mouse_up(MouseButton::Right, |_, _, _| {
                clipx_platform::show_native_window_menu_at_cursor();
            })
        })
        .child(bar)
}

/// Minimal titlebar for secondary windows (Settings): keeps only the window
/// controls on the right, preserving drag, double-click maximize, and the
/// native system menu without logo, title, or version badges.
pub fn minimal_title_with_close(
    w: &Window,
    p: Palette,
    radii: Corners<Pixels>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let max = w.is_maximized();
    let bar = TitleBar::new()
        .bg(p.rail)
        .border_color(p.line)
        .rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
        .window_controls(!cfg!(target_os = "linux"))
        .child(div().flex_1())
        .when(cfg!(target_os = "linux"), |bar| {
            bar.child(
                row()
                    .gap(px(4.))
                    .pr_2()
                    .child(win_btn("min", "minus", false, p, |w, _| {
                        w.minimize_window()
                    }))
                    .child(win_btn(
                        "max",
                        if max { "copy" } else { "square" },
                        false,
                        p,
                        |w, _| w.zoom_window(),
                    ))
                    .child(win_btn("close", "x", true, p, on_close)),
            )
        });
    div()
        .w_full()
        .when(cfg!(target_os = "windows"), |d| {
            d.on_mouse_up(MouseButton::Right, |_, _, _| {
                clipx_platform::show_native_window_menu_at_cursor();
            })
        })
        .child(bar)
}

pub fn title_with_close(
    w: &Window,
    p: Palette,
    radii: Corners<Pixels>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let max = w.is_maximized();
    let bar = TitleBar::new()
        .bg(p.rail)
        .border_color(p.line)
        .rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
        .pl(px(7.))
        .window_controls(!cfg!(target_os = "linux"))
        .child(
            row()
                .gap(px(6.))
                .child(svg().path("simple.svg").size(px(20.)).text_color(p.text))
                .child(div().font_weight(FontWeight::BOLD).child(APP_NAME))
                .child(
                    caption(app_version_short(), p)
                        .text_size(px(11.))
                        .border_1()
                        .border_color(p.line)
                        .rounded(px(4.))
                        .px(px(5.))
                        .bg(p.rail),
                ),
        )
        .when(cfg!(target_os = "linux"), |bar| {
            bar.child(
                row()
                    .gap(px(4.))
                    .pr_2()
                    .child(win_btn("min", "minus", false, p, |w, _| {
                        w.minimize_window()
                    }))
                    .child(win_btn(
                        "max",
                        if max { "copy" } else { "square" },
                        false,
                        p,
                        |w, _| w.zoom_window(),
                    ))
                    .child(win_btn("close", "x", true, p, on_close)),
            )
        });
    div()
        .w_full()
        .when(cfg!(target_os = "windows"), |d| {
            d.on_mouse_up(MouseButton::Right, |_, _, _| {
                clipx_platform::show_native_window_menu_at_cursor();
            })
        })
        .child(bar)
}
