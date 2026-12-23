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
pub const DEFAULT_DARK_ACCENT: u32 = 0xaac4ff;
pub const DEFAULT_LIGHT_ACCENT: u32 = 0x355ece;

pub fn default_accent_hex(light: bool) -> &'static str {
    if light { "#355ECE" } else { "#AAC4FF" }
}

pub struct AccentOverride(pub Option<u32>);
impl Global for AccentOverride {}

fn srgb_to_linear(channel: u8) -> f32 {
    let c = channel as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes an accessible foreground color (`ink`) for any `#RRGGBB` accent color.
pub fn contrasting_ink(rgb_hex: u32) -> Hsla {
    let r = ((rgb_hex >> 16) & 0xff) as u8;
    let g = ((rgb_hex >> 8) & 0xff) as u8;
    let b = (rgb_hex & 0xff) as u8;
    let luminance =
        0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b);
    if luminance > 0.36 {
        rgb(0x111622).into()
    } else {
        rgb(0xffffff).into()
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub rail: Hsla,
    pub console_bg: Hsla,
    pub line: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub text: Hsla,
    pub dim: Hsla,
    pub muted_icon: Hsla,
    pub badge_bg: Hsla,
    pub badge_text: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_pressed: Hsla,
    #[allow(dead_code)]
    pub accent_disabled: Hsla,
    pub ink: Hsla,
    pub ok: Hsla,
    pub bad: Hsla,
}
impl Palette {
    pub fn for_app(cx: &App) -> Self {
        let light = !Theme::global(cx).is_dark();
        let override_rgb = cx.try_global::<AccentOverride>().and_then(|a| a.0);
        Self::with_accent(light, override_rgb)
    }
    pub fn with_accent(light: bool, custom_rgb: Option<u32>) -> Self {
        let [
            bg,
            rail,
            console_bg,
            line,
            hover,
            selected,
            text,
            dim,
            muted_icon,
            badge_bg,
            badge_text,
            default_accent,
            default_ink,
            ok,
            bad,
        ] = if light {
            [
                0xffffff,
                0xf6f7fa,
                0xf1f3f7,
                0xe2e4ea,
                0xebeef4,
                0xdfe4ed,
                0x20232a,
                0x626976,
                0x7c8391,
                0xe4e8f0,
                0x4b5260,
                DEFAULT_LIGHT_ACCENT,
                0xffffff,
                0x137555,
                0xb33940,
            ]
        } else {
            [
                0x17181b,
                0x121316,
                0x0e0f12,
                0x2c2e34,
                0x24262c,
                0x303239,
                0xedeef2,
                0xa1a6b1,
                0x6d727e,
                0x22242a,
                0xb4b9c5,
                DEFAULT_DARK_ACCENT,
                0x14213b,
                0x80d8b0,
                0xff938f,
            ]
        }
        .map(|c| rgb(c).into());
        let (accent, ink) = match custom_rgb {
            Some(c) => (rgb(c).into(), contrasting_ink(c)),
            None => (default_accent, default_ink),
        };
        let accent_hover = accent.opacity(0.90);
        let accent_pressed = accent.opacity(0.78);
        let accent_disabled = accent.opacity(0.45);
        Self {
            bg,
            rail,
            console_bg,
            line,
            hover,
            selected,
            text,
            dim,
            muted_icon,
            badge_bg,
            badge_text,
            accent,
            accent_hover,
            accent_pressed,
            accent_disabled,
            ink,
            ok,
            bad,
        }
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
    tip: SharedString,
    danger: bool,
    p: Palette,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover_bg = if danger { p.bad.opacity(0.88) } else { p.hover };
    let active_bg = if danger { p.bad } else { p.selected };
    let hover_fg: Hsla = if danger { rgb(0xffffff).into() } else { p.text };
    div()
        .id(id)
        .size(px(28.))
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
        .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, w, cx| {
            cx.stop_propagation();
            action(w, cx);
        })
        .child(icon(glyph).size(px(14.)))
}

#[allow(dead_code)]
pub fn title(w: &Window, p: Palette, radii: Corners<Pixels>) -> impl IntoElement {
    title_with_close(w, p, radii, close)
}

/// Main window titlebar with the expanding Settings pill placed immediately
/// before the window controls. Expands to the left on hover while keeping the
/// gear icon pinned on the right so window controls never shift.
#[allow(clippy::too_many_arguments)]
pub fn title_with_settings(
    w: &Window,
    p: Palette,
    radii: Corners<Pixels>,
    settings_hovered: bool,
    reduce: bool,
    on_settings_hover: impl Fn(bool, &mut Window, &mut App) + 'static,
    on_settings_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let max = w.is_maximized();
    let settings_label = clipx_core::i18n::t("nav-settings");
    let target_w = if settings_hovered { 112. } else { 0. };
    let label_el = div()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_end()
        .whitespace_nowrap()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text)
        .with_spring(
            "tb-settings-expand",
            section_spring(target_w, reduce),
            |d, w| {
                let frac = (w / 112.).clamp(0., 1.);
                d.max_w(px(w.max(0.)))
                    .pl(px(if w > 8. { 8. * frac } else { 0. }))
                    .opacity(frac)
            },
        )
        .child(settings_label);
    let settings_btn = row()
        .id("tb-settings-btn")
        .h(px(28.))
        .min_w(px(28.))
        .px(px(2.))
        .gap(px(0.))
        .rounded_full()
        .flex_shrink_0()
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .bg(if settings_hovered {
            p.hover
        } else {
            gpui::transparent_black()
        })
        .hover(|d| d.bg(p.hover))
        .active(|d| d.bg(p.selected))
        .focus(|d| d.border_1().border_color(p.accent))
        .on_hover(move |hovered, w, cx| on_settings_hover(*hovered, w, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, w, cx| {
            cx.stop_propagation();
            on_settings_click(w, cx);
        })
        .child(label_el)
        .child(
            div()
                .size(px(24.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .text_color(if settings_hovered { p.text } else { p.dim })
                .child(icon("settings").size(px(14.))),
        );

    let bar =
        TitleBar::new()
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
                        row()
                            .gap(px(4.))
                            .child(
                                caption(app_version_short(), p)
                                    .text_size(px(11.))
                                    .border_1()
                                    .border_color(p.line)
                                    .rounded(px(4.))
                                    .px(px(5.))
                                    .bg(p.rail),
                            )
                            .child(
                                caption(APP_CHANNEL, p)
                                    .text_size(px(11.))
                                    .border_1()
                                    .border_color(p.line)
                                    .rounded(px(4.))
                                    .px(px(5.))
                                    .bg(p.rail),
                            ),
                    ),
            )
            .child(row().gap(px(6.)).pr_2().child(settings_btn).when(
                cfg!(target_os = "linux"),
                |r| {
                    r.child(win_btn(
                        "min",
                        "minus",
                        clipx_core::i18n::t("tip-minimize").into(),
                        false,
                        p,
                        |w, _| w.minimize_window(),
                    ))
                    .child(win_btn(
                        "max",
                        if max { "copy" } else { "square" },
                        clipx_core::i18n::t(if max { "tip-restore" } else { "tip-maximize" })
                            .into(),
                        false,
                        p,
                        |w, _| w.zoom_window(),
                    ))
                    .child(win_btn(
                        "close",
                        "x",
                        clipx_core::i18n::t("tip-close").into(),
                        true,
                        p,
                        close,
                    ))
                },
            ));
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
                    .gap(px(6.))
                    .pr_2()
                    .child(win_btn(
                        "min",
                        "minus",
                        clipx_core::i18n::t("tip-minimize").into(),
                        false,
                        p,
                        |w, _| w.minimize_window(),
                    ))
                    .child(win_btn(
                        "max",
                        if max { "copy" } else { "square" },
                        clipx_core::i18n::t(if max { "tip-restore" } else { "tip-maximize" })
                            .into(),
                        false,
                        p,
                        |w, _| w.zoom_window(),
                    ))
                    .child(win_btn(
                        "close",
                        "x",
                        clipx_core::i18n::t("tip-close").into(),
                        true,
                        p,
                        on_close,
                    )),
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
                    row()
                        .gap(px(4.))
                        .child(
                            caption(app_version_short(), p)
                                .text_size(px(11.))
                                .border_1()
                                .border_color(p.line)
                                .rounded(px(4.))
                                .px(px(5.))
                                .bg(p.rail),
                        )
                        .child(
                            caption(APP_CHANNEL, p)
                                .text_size(px(11.))
                                .border_1()
                                .border_color(p.line)
                                .rounded(px(4.))
                                .px(px(5.))
                                .bg(p.rail),
                        ),
                ),
        )
        .when(cfg!(target_os = "linux"), |bar| {
            bar.child(
                row()
                    .gap(px(6.))
                    .pr_2()
                    .child(win_btn(
                        "min",
                        "minus",
                        clipx_core::i18n::t("tip-minimize").into(),
                        false,
                        p,
                        |w, _| w.minimize_window(),
                    ))
                    .child(win_btn(
                        "max",
                        if max { "copy" } else { "square" },
                        clipx_core::i18n::t(if max { "tip-restore" } else { "tip-maximize" })
                            .into(),
                        false,
                        p,
                        |w, _| w.zoom_window(),
                    ))
                    .child(win_btn(
                        "close",
                        "x",
                        clipx_core::i18n::t("tip-close").into(),
                        true,
                        p,
                        on_close,
                    )),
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
