use super::*;
use std::borrow::Cow;
pub const UI_FONT: &str = clipx_core::DEFAULT_PRIMARY_FONT;
pub const META_FONT: &str = clipx_core::DEFAULT_SECONDARY_FONT;
pub const BODY: f32 = 14.;
pub const SECONDARY: f32 = 12.;
pub const RAIL_W: f32 = 222.;
pub const RAIL_SMALL: f32 = 62.;

#[derive(Clone, Debug)]
pub struct ActiveFonts {
    pub primary: SharedString,
    pub secondary: SharedString,
    pub mono: SharedString,
}

impl Global for ActiveFonts {}

impl Default for ActiveFonts {
    fn default() -> Self {
        Self {
            primary: clipx_core::DEFAULT_PRIMARY_FONT.into(),
            secondary: clipx_core::DEFAULT_SECONDARY_FONT.into(),
            mono: clipx_core::MONO_FONT.into(),
        }
    }
}

pub fn primary_font(cx: &App) -> SharedString {
    cx.try_global::<ActiveFonts>()
        .map(|f| f.primary.clone())
        .unwrap_or_else(|| clipx_core::DEFAULT_PRIMARY_FONT.into())
}

pub fn secondary_font(cx: &App) -> SharedString {
    cx.try_global::<ActiveFonts>()
        .map(|f| f.secondary.clone())
        .unwrap_or_else(|| clipx_core::DEFAULT_SECONDARY_FONT.into())
}

pub fn mono_font(cx: &App) -> SharedString {
    cx.try_global::<ActiveFonts>()
        .map(|f| f.mono.clone())
        .unwrap_or_else(|| clipx_core::MONO_FONT.into())
}

pub fn set_active_fonts(primary: &str, secondary: &str, cx: &mut App) {
    let p = clipx_core::normalize_font_family(primary, clipx_core::DEFAULT_PRIMARY_FONT);
    let s = clipx_core::normalize_font_family(secondary, clipx_core::DEFAULT_SECONDARY_FONT);
    let unchanged = cx
        .try_global::<ActiveFonts>()
        .is_some_and(|cur| cur.primary.as_ref() == p && cur.secondary.as_ref() == s);
    let theme_in_sync = !cx.has_global::<Theme>()
        || (Theme::global(cx).font_family.as_ref() == p
            && Theme::global(cx).mono_font_family.as_ref() == clipx_core::MONO_FONT);
    if unchanged && theme_in_sync {
        return;
    }
    let active = ActiveFonts {
        primary: p.into(),
        secondary: s.into(),
        mono: clipx_core::MONO_FONT.into(),
    };
    cx.set_global(active.clone());
    if cx.has_global::<Theme>() {
        Theme::update(cx, |t| {
            t.font_family = active.primary;
            t.mono_font_family = active.mono;
        });
    }
    cx.refresh_windows();
}

pub fn load_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/jetbrains-mono/JetBrainsMono-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/adwaita-mono/AdwaitaMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/adwaita-mono/AdwaitaMono-Bold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/noto-sans/NotoSans-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/noto-sans/NotoSans-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/noto-sans/NotoSans-Bold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/inter/Inter-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/inter/Inter-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/inter/Inter-Bold.ttf")),
    ];
    cx.text_system()
        .add_fonts(fonts)
        .expect("Load bundled fonts");
    for &family in clipx_core::AVAILABLE_FONTS {
        let id = cx.text_system().resolve_font(&font(family));
        assert!(
            cx.text_system()
                .get_font_for_id(id)
                .is_some_and(|f| f.family.as_ref() == family),
            "Bundled font could not be resolved: {family}"
        );
        tracing::debug!("ClipX font resolved: {family}");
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
                "../../../assets/icons/app/simple.svg"
            ))));
        }
        if path == "full.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../assets/icons/app/full.svg"
            ))));
        }
        if path == "clipx.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../assets/icons/app/clipx.svg"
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
    pub action_hover: Hsla,
    pub action_active: Hsla,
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

/// Centralized visual tokens for ClipX floating components (Context Menus, Tooltips, Droplists).
/// All values are derived from the active Theme Engine `Palette` so light and dark themes
/// stay consistent without any theme-specific hardcoded colors.
#[derive(Clone)]
#[allow(dead_code)]
pub struct FloatingTokens {
    pub popup_bg: Hsla,
    pub popup_border: Hsla,
    pub popup_shadow: Vec<BoxShadow>,
    pub popup_radius: Pixels,
    pub tooltip_radius: Pixels,
    pub popup_padding: Pixels,
    pub item_radius: Pixels,
    pub item_hover_bg: Hsla,
    pub item_pressed_bg: Hsla,
    pub item_selected_bg: Hsla,
    pub disabled_fg: Hsla,
    pub destructive_fg: Hsla,
    pub separator_color: Hsla,
    pub kbd_bg: Hsla,
}

impl FloatingTokens {
    pub fn from_palette(p: Palette) -> Self {
        let shadow_alpha = if p.is_dark { 0.42 } else { 0.14 };
        Self {
            popup_bg: p.popover_bg,
            popup_border: p.line,
            popup_shadow: vec![BoxShadow {
                offset: point(px(0.), px(6.)),
                blur_radius: px(16.),
                spread_radius: px(-2.),
                inset: false,
                color: gpui::black().opacity(shadow_alpha),
            }],
            popup_radius: px(10.),
            tooltip_radius: px(8.),
            popup_padding: px(4.),
            item_radius: px(6.),
            item_hover_bg: p.action_hover,
            item_pressed_bg: p.action_active,
            item_selected_bg: p.selected,
            disabled_fg: p.text_disabled,
            destructive_fg: p.bad,
            separator_color: p.line.opacity(0.75),
            kbd_bg: p.badge_bg,
        }
    }
}
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_hsla(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let ra: gpui::Rgba = a.into();
    let rb: gpui::Rgba = b.into();
    gpui::Rgba {
        r: lerp_f32(ra.r, rb.r, t),
        g: lerp_f32(ra.g, rb.g, t),
        b: lerp_f32(ra.b, rb.b, t),
        a: lerp_f32(ra.a, rb.a, t),
    }
    .into()
}

/// Linearly interpolates every chromatic token between two resolved palettes.
pub fn lerp_palette(a: Palette, b: Palette, t: f32) -> Palette {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    Palette {
        id: b.id,
        is_dark: if t < 0.5 { a.is_dark } else { b.is_dark },
        bg: lerp_hsla(a.bg, b.bg, t),
        rail: lerp_hsla(a.rail, b.rail, t),
        console_bg: lerp_hsla(a.console_bg, b.console_bg, t),
        elevated: lerp_hsla(a.elevated, b.elevated, t),
        input_bg: lerp_hsla(a.input_bg, b.input_bg, t),
        popover_bg: lerp_hsla(a.popover_bg, b.popover_bg, t),
        tooltip_bg: lerp_hsla(a.tooltip_bg, b.tooltip_bg, t),
        scrim: lerp_hsla(a.scrim, b.scrim, t),
        line: lerp_hsla(a.line, b.line, t),
        line_subtle: lerp_hsla(a.line_subtle, b.line_subtle, t),
        line_active: lerp_hsla(a.line_active, b.line_active, t),
        scrollbar_track: lerp_hsla(a.scrollbar_track, b.scrollbar_track, t),
        scrollbar_thumb: lerp_hsla(a.scrollbar_thumb, b.scrollbar_thumb, t),
        scrollbar_thumb_hover: lerp_hsla(a.scrollbar_thumb_hover, b.scrollbar_thumb_hover, t),
        hover: lerp_hsla(a.hover, b.hover, t),
        selected: lerp_hsla(a.selected, b.selected, t),
        action_hover: lerp_hsla(a.action_hover, b.action_hover, t),
        action_active: lerp_hsla(a.action_active, b.action_active, t),
        text: lerp_hsla(a.text, b.text, t),
        text_secondary: lerp_hsla(a.text_secondary, b.text_secondary, t),
        dim: lerp_hsla(a.dim, b.dim, t),
        text_disabled: lerp_hsla(a.text_disabled, b.text_disabled, t),
        muted_icon: lerp_hsla(a.muted_icon, b.muted_icon, t),
        placeholder: lerp_hsla(a.placeholder, b.placeholder, t),
        badge_bg: lerp_hsla(a.badge_bg, b.badge_bg, t),
        badge_text: lerp_hsla(a.badge_text, b.badge_text, t),
        accent: lerp_hsla(a.accent, b.accent, t),
        accent_hover: lerp_hsla(a.accent_hover, b.accent_hover, t),
        accent_pressed: lerp_hsla(a.accent_pressed, b.accent_pressed, t),
        accent_disabled: lerp_hsla(a.accent_disabled, b.accent_disabled, t),
        ink: lerp_hsla(a.ink, b.ink, t),
        ok: lerp_hsla(a.ok, b.ok, t),
        warn: lerp_hsla(a.warn, b.warn, t),
        bad: lerp_hsla(a.bad, b.bad, t),
        info: lerp_hsla(a.info, b.info, t),
        downloading: lerp_hsla(a.downloading, b.downloading, t),
        queued: lerp_hsla(a.queued, b.queued, t),
        paused: lerp_hsla(a.paused, b.paused, t),
        completed: lerp_hsla(a.completed, b.completed, t),
        failed: lerp_hsla(a.failed, b.failed, t),
        deleted: lerp_hsla(a.deleted, b.deleted, t),
        on_danger: lerp_hsla(a.on_danger, b.on_danger, t),
    }
}

impl Palette {
    pub fn for_app(cx: &App) -> Self {
        if let Some(p) = theme_reveal::current_interpolated_palette(cx) {
            return p;
        }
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
        // Distinct hover/active fill for action buttons inside hovered/selected media slots.
        let (action_hover_t, action_active_t) = if is_dark { (0.14, 0.22) } else { (0.10, 0.18) };
        let action_hover: Hsla = rgb(mix_rgb(s.selected, s.text, action_hover_t)).into();
        let action_active: Hsla = rgb(mix_rgb(s.selected, s.text, action_active_t)).into();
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
            action_hover,
            action_active,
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
        .tooltip(crate::widgets::tooltip(tip))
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

/// Button variant for action icons inside media slots so hover remains clearly
/// distinguishable on both hovered unselected slots and selected slots in all themes.
pub fn slot_action_variant(p: Palette, cx: &App) -> gpui_component::button::ButtonCustomVariant {
    gpui_component::button::ButtonCustomVariant::new(cx)
        .foreground(p.dim)
        .hover_foreground(p.text)
        .hover(p.action_hover)
        .active(p.action_active)
}

/// Plain icon-only ghost button with zero tooltip — wrap with `widgets::with_tooltip`
/// or `widgets::with_action_tooltip` so all ClipX tooltips share `ClipxTooltip`.
pub fn tool_plain(id: impl Into<ElementId>, name: &str) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .rounded(px(6.))
        .icon(icon(name))
}

pub fn caption(s: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_size(px(SECONDARY))
        .text_color(p.dim)
        .truncate()
        .child(s.into())
}

/// Shared fixed minimalist page header used by every tab in the main ClipX window.
/// Blends seamlessly into the content area background (`p.bg`) without a bottom
/// divider, shadow, or decorative separator while keeping content strictly below it
/// during scrolling. Places an optional leading control immediately after the title
/// and anchors action controls on the right edge.
pub fn page_header_with_leading(
    title: impl Into<SharedString>,
    leading: Option<AnyElement>,
    p: Palette,
    actions: Vec<AnyElement>,
) -> Div {
    row()
        .w_full()
        .h(px(56.))
        .flex_shrink_0()
        .px_5()
        .pt(px(14.))
        .pb(px(10.))
        .gap_3()
        .items_center()
        .bg(p.bg)
        .child(
            div()
                .min_w_0()
                .truncate()
                .whitespace_nowrap()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(20.))
                .line_height(px(26.))
                .text_color(p.text)
                .child(title.into()),
        )
        .when_some(leading, |d, el| {
            d.child(div().ml_1().flex_shrink_0().child(el))
        })
        .child(div().flex_1().min_w_0())
        .when(!actions.is_empty(), |d| {
            d.child(
                row()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(6.))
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
/// Returns the authentic brand color for known media platforms so logos keep
/// their original identity instead of being recolored by the theme accent.
/// Monochrome brands (`X`, `TikTok`) follow `p.text` for contrast across light/dark themes.
pub fn platform_logo_color(icon_path: &str, p: Palette) -> Hsla {
    match icon_path {
        "icons/platforms/youtube.svg" | "icons/platforms/youtube-music.svg" => rgb(0xFF0000).into(),
        "icons/platforms/instagram.svg" => rgb(0xE1306C).into(),
        "icons/platforms/facebook.svg" => rgb(0x1877F2).into(),
        "icons/platforms/twitch.svg" => rgb(0x9146FF).into(),
        "icons/platforms/reddit.svg" => rgb(0xFF4500).into(),
        "icons/platforms/vimeo.svg" => rgb(0x1AB7EA).into(),
        "icons/platforms/soundcloud.svg" => rgb(0xFF5500).into(),
        "icons/platforms/dailymotion.svg" => rgb(0x00AAFF).into(),
        "icons/platforms/x.svg" | "icons/platforms/tiktok.svg" => p.text,
        _ => p.dim,
    }
}

/// Renders a discrete rounded container holding a platform's official logo (in its
/// authentic brand color) or the generic link icon when unrecognized.
pub fn platform_logo_badge(
    icon_path: Option<&'static str>,
    box_size: f32,
    icon_size: f32,
    p: Palette,
) -> Div {
    let inner = match icon_path {
        Some(path) => Icon::default()
            .path(path)
            .size(px(icon_size))
            .text_color(platform_logo_color(path, p)),
        None => icon("link").size(px(icon_size - 2.)).text_color(p.dim),
    };
    div()
        .size(px(box_size))
        .flex_shrink_0()
        .rounded(px(9.))
        .bg(p.rail)
        .border_1()
        .border_color(p.line)
        .flex()
        .items_center()
        .justify_center()
        .child(inner)
}

/// Clean flat progress bar (fully rounded, no gradients or glow) supporting
/// real determinate progress (`Some(0.0..=1.0)`) or indeterminate motion.
pub fn clipx_progress_bar(
    id: impl Into<SharedString>,
    fraction: Option<f32>,
    p: Palette,
    reduce: bool,
) -> Div {
    let id = id.into();
    let fill: AnyElement = match fraction {
        Some(frac) => div()
            .absolute()
            .top(px(0.))
            .bottom(px(0.))
            .left(px(0.))
            .w(relative(frac.clamp(0.0, 1.0)))
            .rounded_full()
            .bg(p.accent)
            .into_any_element(),
        None if !reduce => div()
            .absolute()
            .top(px(0.))
            .bottom(px(0.))
            .w(relative(0.32))
            .rounded_full()
            .bg(p.accent)
            .with_animation(
                id,
                Animation::new(Duration::from_millis(1250)).repeat(),
                |el, t| el.left(relative(-0.32 + 1.32 * t)),
            )
            .into_any_element(),
        None => div()
            .absolute()
            .top(px(0.))
            .bottom(px(0.))
            .left(relative(0.34))
            .w(relative(0.32))
            .rounded_full()
            .bg(p.accent)
            .into_any_element(),
    };
    div()
        .w_full()
        .h(px(4.))
        .rounded_full()
        .bg(p.line.opacity(0.65))
        .overflow_hidden()
        .relative()
        .child(fill)
}

/// Unified action button style used across all primary and secondary titlebars.
/// Window controls (`min`, `max`, `close`) are compact `24×24` circles; the
/// Settings action button is a matching `24×24` rounded square (`6px` radius).
fn titlebar_action_btn(
    id: &'static str,
    glyph: &str,
    tooltip_key: Option<&'static str>,
    circular: bool,
    p: Palette,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover_bg = p.action_hover;
    let active_bg = p.action_active;
    let hover_fg: Hsla = p.text;
    div()
        .id(id)
        .w(px(24.))
        .h(px(24.))
        .when(circular, |d| d.rounded_full())
        .when(!circular, |d| d.rounded(px(6.)))
        .flex_shrink_0()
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
        .when_some(tooltip_key, |d, key| {
            if key == "tip-titlebar-settings" {
                d.tooltip(crate::widgets::tooltip_with_action(
                    clipx_core::i18n::t(key),
                    &crate::Preferences,
                    Some("ClipX"),
                ))
            } else {
                d.tooltip(move |w, cx| {
                    crate::widgets::ClipxTooltip::new(clipx_core::i18n::t(key)).build(w, cx)
                })
            }
        })
        .on_mouse_down(MouseButton::Left, |_, w, cx| {
            w.prevent_default();
            cx.stop_propagation();
        })
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, w, cx| {
            cx.stop_propagation();
            action(w, cx);
        })
        .child(icon(glyph).size(px(13.)))
}

fn win_btn(
    id: &'static str,
    glyph: &str,
    p: Palette,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    titlebar_action_btn(id, glyph, None, true, p, action)
}

/// Resolves the active outer corner radii for a ClipX window frame.
/// Returns square corners when maximized, fullscreen, or server-decorated, and
/// mirrors `gpui_component::WindowBorder`'s per-edge tiling radii otherwise.
pub(crate) fn effective_window_radii(
    maximized_or_fullscreen: bool,
    radii: Corners<Pixels>,
) -> Corners<Pixels> {
    if maximized_or_fullscreen {
        Corners::default()
    } else {
        radii
    }
}

pub(crate) fn window_frame_radii(w: &Window, cx: &App) -> Corners<Pixels> {
    effective_window_radii(
        w.is_maximized() || w.is_fullscreen(),
        gpui_component::window_corner_radii(w, cx),
    )
}

/// Converts a GPUI `Hsla` color to an opaque `0xRRGGBB` value.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn hsla_to_rgb_u32(c: Hsla) -> u32 {
    let r = gpui::Rgba::from(c);
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (ch(r.r) << 16) | (ch(r.g) << 8) | ch(r.b)
}

/// Resolves the Theme Engine frame border color (`0xRRGGBB`) for active and
/// inactive windows. Inactive borders blend `p.line` at 60% over `p.bg` so the
/// opaque Windows 11 `DWMWA_BORDER_COLOR` matches the top edge seamlessly.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn effective_window_border_rgb(active: bool, p: Palette) -> u32 {
    let line = hsla_to_rgb_u32(p.line);
    if active {
        line
    } else {
        mix_rgb(hsla_to_rgb_u32(p.bg), line, 0.6)
    }
}

/// Shared frame border `Hsla` matching `Theme::window_border`.
pub(crate) fn window_frame_border_color(active: bool, p: Palette) -> Hsla {
    if active { p.line } else { p.line.opacity(0.6) }
}

/// Centralized Windows frame border integration shared by every ClipX window.
/// On Windows, `gpui_platform_windows` inherits `Decorations::Server` (so
/// `gpui_component::WindowBorder` skips drawing all edges) and preserves
/// `rgrc[0].top = saved_top` in `WM_NCCALCSIZE`, removing the OS top border.
/// When windowed on Windows, this draws a 1px theme-matched top border inside
/// the client edge and syncs `DWMWA_BORDER_COLOR` on Windows 11 so all four
/// edges match in both active and inactive states. Complete no-op on Linux.
pub(crate) fn with_windows_window_frame<E: Styled>(el: E, w: &Window, p: Palette) -> E {
    #[cfg(target_os = "windows")]
    {
        let active = w.is_window_active();
        let border_rgb = effective_window_border_rgb(active, p);
        if let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(w)
            && let raw_window_handle::RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            let window_key = w.window_handle().window_id().as_u64();
            clipx_platform::set_window_border_color(window_key, win32.hwnd.get(), border_rgb);
        }
        if !w.is_maximized() && !w.is_fullscreen() {
            return el.border_t_1().border_color(rgb(border_rgb));
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (w, p);
    el
}

/// Shared circular window control cluster (`min`, `max`/`restore`, `close`)
/// reused across main, secondary, and integrated-header titlebars.
pub(crate) fn window_controls_row(
    w: &Window,
    p: Palette,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    let max = w.is_maximized();
    row()
        .gap(px(4.))
        .pr_2()
        .items_center()
        .child(win_btn("min", "minus", p, |w, _| w.minimize_window()))
        .child(win_btn(
            "max",
            if max { "copy" } else { "square" },
            p,
            |w, _| w.zoom_window(),
        ))
        .child(win_btn("close", "x", p, on_close))
}

#[allow(dead_code)]
pub fn title(w: &Window, p: Palette, radii: Corners<Pixels>) -> impl IntoElement {
    title_with_close(w, p, radii, close)
}

/// Main window titlebar with unified Settings and window control buttons.
pub fn title_with_actions(
    w: &Window,
    p: Palette,
    radii: Corners<Pixels>,
    on_settings_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let max = w.is_maximized();
    let settings_btn = titlebar_action_btn(
        "tb-settings-btn",
        "settings",
        Some("tip-titlebar-settings"),
        false,
        p,
        on_settings_click,
    );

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
                .items_center()
                .child(svg().path("simple.svg").size(px(20.)).text_color(p.text))
                .child(div().font_weight(FontWeight::BOLD).child(APP_NAME)),
        )
        .child(
            row()
                .gap(px(4.))
                .pr_2()
                .items_center()
                .child(settings_btn)
                .when(cfg!(target_os = "linux"), |r| {
                    r.child(win_btn("min", "minus", p, |w, _| w.minimize_window()))
                        .child(win_btn(
                            "max",
                            if max { "copy" } else { "square" },
                            p,
                            |w, _| w.zoom_window(),
                        ))
                        .child(win_btn("close", "x", p, close))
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
                    .items_center()
                    .child(win_btn("min", "minus", p, |w, _| w.minimize_window()))
                    .child(win_btn(
                        "max",
                        if max { "copy" } else { "square" },
                        p,
                        |w, _| w.zoom_window(),
                    ))
                    .child(win_btn("close", "x", p, on_close)),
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
                .items_center()
                .child(svg().path("simple.svg").size(px(20.)).text_color(p.text))
                .child(div().font_weight(FontWeight::BOLD).child(APP_NAME)),
        )
        .when(cfg!(target_os = "linux"), |bar| {
            bar.child(
                row()
                    .gap(px(4.))
                    .pr_2()
                    .items_center()
                    .child(win_btn("min", "minus", p, |w, _| w.minimize_window()))
                    .child(win_btn(
                        "max",
                        if max { "copy" } else { "square" },
                        p,
                        |w, _| w.zoom_window(),
                    ))
                    .child(win_btn("close", "x", p, on_close)),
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

#[cfg(test)]
mod asset_tests {
    use super::*;

    /// Collects every static SVG path referenced via `icon("...")`, `tool("...", "...")`,
    /// `tool_plain("...", "...")`, or `"icons/....svg"` across `crates/clipx-ui/src/`
    /// and verifies each resolves through `Assets::load` (catching missing assets and
    /// wrong icon names before release).
    #[::core::prelude::v1::test]
    fn all_referenced_ui_assets_exist_in_assets_source() {
        let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let entries = std::fs::read_dir(&src_dir).expect("read clipx-ui/src");
        let mut refs = std::collections::BTreeSet::new();

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("read rs file");
            for line in text.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("//") {
                    continue;
                }
                for marker in ["icon(\"", "tool_plain(\"", "tool(\""] {
                    let mut rest = trimmed;
                    while let Some(pos) = rest.find(marker) {
                        let after = &rest[pos + marker.len()..];
                        if marker == "icon(\"" {
                            if let Some(end) = after.find('"') {
                                let name = &after[..end];
                                if !name.is_empty() && !name.contains('{') {
                                    refs.insert(format!("icons/{name}.svg"));
                                }
                                rest = &after[end + 1..];
                            } else {
                                break;
                            }
                        } else if let Some(comma) = after.find(", \"") {
                            let after_comma = &after[comma + 3..];
                            if let Some(end) = after_comma.find('"') {
                                let name = &after_comma[..end];
                                if !name.is_empty() && !name.contains('{') {
                                    refs.insert(format!("icons/{name}.svg"));
                                }
                                rest = &after_comma[end + 1..];
                            } else {
                                break;
                            }
                        } else {
                            rest = after;
                        }
                    }
                }
                let mut rest = trimmed;
                while let Some(pos) = rest.find("\"icons/") {
                    let after = &rest[pos + 1..];
                    if let Some(end) = after.find(".svg\"") {
                        let icon_path = &after[..end + 4];
                        if !icon_path.contains('{') {
                            refs.insert(icon_path.to_string());
                        }
                        rest = &after[end + 5..];
                    } else {
                        break;
                    }
                }
            }
        }

        assert!(
            !refs.is_empty(),
            "expected to discover icon references in clipx-ui/src"
        );
        let mut missing = Vec::new();
        for icon_path in &refs {
            match Assets.load(icon_path) {
                Ok(Some(_)) => {}
                _ => missing.push(icon_path.clone()),
            }
        }
        assert!(
            missing.is_empty(),
            "Missing UI assets referenced in crates/clipx-ui/src: {missing:?}"
        );
    }

    #[::core::prelude::v1::test]
    fn platform_logo_colors_preserve_brand_identity() {
        let dark = Palette::for_theme(ThemeId::DefaultDark, Some(0x112233));
        let light = Palette::for_theme(ThemeId::DefaultLight, Some(0x445566));
        let accent_dark: Hsla = rgb(0x112233).into();
        let yt: Hsla = rgb(0xFF0000).into();
        let twitch: Hsla = rgb(0x9146FF).into();
        assert_eq!(platform_logo_color("icons/platforms/youtube.svg", dark), yt);
        assert_ne!(
            platform_logo_color("icons/platforms/youtube.svg", dark),
            accent_dark
        );
        assert_eq!(
            platform_logo_color("icons/platforms/twitch.svg", light),
            twitch
        );
        // Monochrome brands follow foreground text color for light/dark readability.
        assert_eq!(
            platform_logo_color("icons/platforms/x.svg", dark),
            dark.text
        );
        assert_eq!(
            platform_logo_color("icons/platforms/tiktok.svg", light),
            light.text
        );
    }

    #[::core::prelude::v1::test]
    fn effective_window_radii_respects_maximized_and_tiled_edges() {
        let tiled = Corners {
            top_left: px(0.),
            top_right: px(9.),
            bottom_left: px(0.),
            bottom_right: px(9.),
        };
        assert_eq!(effective_window_radii(false, tiled), tiled);
        assert_eq!(effective_window_radii(true, tiled), Corners::default());
        assert_eq!(
            effective_window_radii(false, Corners::all(px(9.))),
            Corners::all(px(9.))
        );
    }

    #[::core::prelude::v1::test]
    fn effective_window_border_matches_theme_active_and_inactive() {
        for id in ThemeId::ALL {
            let p = Palette::for_theme(id, None);
            let spec = id.spec().palette;
            assert_eq!(effective_window_border_rgb(true, p), spec.line);
            assert_eq!(
                effective_window_border_rgb(false, p),
                mix_rgb(spec.bg, spec.line, 0.6)
            );
            assert_ne!(
                effective_window_border_rgb(true, p),
                effective_window_border_rgb(false, p),
                "{id:?} active and inactive border colors must differ"
            );
        }
    }

    #[::core::prelude::v1::test]
    fn tooltip_tokens_follow_theme_engine_for_all_builtin_themes() {
        for id in ThemeId::ALL {
            let p = Palette::for_theme(id, None);
            let ft = FloatingTokens::from_palette(p);
            let spec = id.spec().palette;
            assert_eq!(p.tooltip_bg, Hsla::from(rgb(spec.tooltip_bg)));
            assert_eq!(ft.kbd_bg, Hsla::from(rgb(spec.badge_bg)));
            assert_eq!(ft.popup_border, Hsla::from(rgb(spec.line)));
            // Tooltip surface must match the theme appearance (no dark tooltips on light themes).
            let tip_lum = clipx_core::theme::relative_luminance(spec.tooltip_bg);
            if id.is_dark() {
                assert!(
                    tip_lum < 0.25,
                    "{id:?} dark tooltip_bg too bright: {tip_lum:.2}"
                );
            } else {
                assert!(
                    tip_lum > 0.70,
                    "{id:?} light tooltip_bg too dark: {tip_lum:.2}"
                );
            }
        }
    }
}
