use crate::design::*;
use clipx_core::State;
use gpui::{prelude::*, *};
use std::{path::Path, time::Duration};

/// Shared pill progress bar height used across Downloads, Converter, and Compressor.
pub(crate) const PROGRESS_BAR_HEIGHT: f32 = 6.0;

/// Relative width of the indeterminate pill during unmeasurable Processing.
pub(crate) const INDETERMINATE_WIDTH: f32 = 0.28;

/// Returns the neutral contrasting track color for progress bars across all themes.
pub(crate) fn progress_track_color(p: Palette) -> Hsla {
    p.line_active.opacity(if p.is_dark { 0.52 } else { 0.58 })
}

/// Computes the normalized left offset of the indeterminate pill strictly within
/// `[0.0, 1.0 - INDETERMINATE_WIDTH]` so GPUI's rectangular content mask never slices its caps.
pub(crate) fn indeterminate_pill_left(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let phase = if t < 0.5 { t * 2.0 } else { (1.0 - t) * 2.0 };
    gpui::ease_in_out(phase) * (1.0 - INDETERMINATE_WIDTH)
}

/// Shared determinate rounded pill progress bar (used by Converter and Compressor).
pub(crate) fn compact_progress_bar(fraction: f32, color: Hsla, p: Palette) -> Div {
    let clamped = fraction.clamp(0.0, 1.0);
    let fill = if clamped >= 1.0 {
        Some(div().h_full().w_full().rounded_full().bg(color))
    } else if clamped > 0.0 {
        Some(
            div()
                .h_full()
                .min_w(px(PROGRESS_BAR_HEIGHT))
                .w(relative(clamped))
                .rounded_full()
                .bg(color),
        )
    } else {
        None
    };
    div()
        .relative()
        .w_full()
        .h(px(PROGRESS_BAR_HEIGHT))
        .rounded_full()
        .overflow_hidden()
        .bg(progress_track_color(p))
        .when_some(fill, |d, el| d.child(el))
}

/// The glyph of a download's state, the same on every slot and card.
pub(crate) fn state_glyph(state: State) -> &'static str {
    match state {
        State::Queued => "clock",
        State::Downloading => "arrow-down",
        State::Processing => "cog",
        State::Paused => "pause",
        State::Completed => "check",
        State::Failed | State::Interrupted => "circle-alert",
        State::Cancelled => "circle-x",
    }
}

/// A small state icon; `spin` is the turn time of one that shows work under way.
pub(crate) fn status_indicator(glyph: &str, color: Hsla, spin: Option<Duration>) -> AnyElement {
    let glyph = icon(glyph).size(px(12.)).text_color(color);
    match spin {
        Some(period) => crate::motion::spinner(glyph, period),
        None => glyph.into_any_element(),
    }
}

/// The download progress bar: a travelling pill while the amount is unknown, else a fill
/// that moves on a spring when `spring` is set.
pub(crate) fn state_progress_bar(
    id: impl Into<ElementId>,
    fraction: Option<f32>,
    spring: bool,
    color: Hsla,
    p: Palette,
) -> Div {
    let pill = || {
        div()
            .h_full()
            .min_w(px(PROGRESS_BAR_HEIGHT))
            .rounded_full()
            .bg(color)
    };
    let fill: Option<AnyElement> = match fraction.map(|f| f.clamp(0.0, 1.0)) {
        None => Some(
            crate::motion::essential_loop(
                Duration::from_millis(1600),
                pill().absolute().top_0().w(relative(INDETERMINATE_WIDTH)),
                |d, t| d.left(relative(indeterminate_pill_left(t))),
            )
            .into_any_element(),
        ),
        Some(done) if done >= 1.0 => Some(pill().w_full().into_any_element()),
        Some(done) if spring => Some(
            pill()
                .with_spring(id.into(), link_bar_spring(done, false), |d, t| {
                    d.w(relative(t.clamp(0.0, 1.0)))
                })
                .into_any_element(),
        ),
        Some(done) if done > 0.0 => Some(pill().w(relative(done)).into_any_element()),
        Some(_) => None,
    };
    div()
        .relative()
        .w_full()
        .h(px(PROGRESS_BAR_HEIGHT))
        .rounded_full()
        .overflow_hidden()
        .bg(progress_track_color(p))
        .when_some(fill, |d, fill| d.child(fill))
}

/// Size presets for ClipX's unified full-bleed media slot component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaSlotSize {
    /// Featured metadata presentation card (Custom Download configure step).
    Feature,
    /// Primary media list slots (Downloads, Completed, Converter, Compressor).
    Regular,
    /// Compact media cards (Batch Download items, Review card, Properties header).
    Compact,
    /// History timeline slots.
    History,
    /// Dense playlist video selector rows (Custom Download, Batch Download, Playlist Popover).
    Dense,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MediaSlotStyle {
    pub outer_height: f32,
    pub thumb_size: f32,
    pub radius: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub action_pad_r: f32,
    pub placeholder_icon_size: f32,
    pub sel_inset_y: f32,
}

impl MediaSlotSize {
    pub(crate) fn style(self) -> MediaSlotStyle {
        // Rows grow with a larger UI font so their text lines are never clipped; the
        // thumbnail keeps filling the row. Smaller fonts keep the standard geometry.
        let base = self.base_style();
        let grow = base.outer_height * (ui_scale().max(1.0) - 1.0);
        MediaSlotStyle {
            outer_height: base.outer_height + grow,
            thumb_size: base.thumb_size + grow,
            ..base
        }
    }

    const fn base_style(self) -> MediaSlotStyle {
        match self {
            Self::Feature => MediaSlotStyle {
                outer_height: 112.0,
                thumb_size: 110.0,
                radius: 10.0,
                pad_x: 16.0,
                pad_y: 10.0,
                action_pad_r: 14.0,
                placeholder_icon_size: 28.0,
                sel_inset_y: 12.0,
            },
            Self::Regular => MediaSlotStyle {
                outer_height: 98.0,
                thumb_size: 96.0,
                radius: 10.0,
                pad_x: 14.0,
                pad_y: 8.0,
                action_pad_r: 12.0,
                placeholder_icon_size: 24.0,
                sel_inset_y: 10.0,
            },
            Self::Compact => MediaSlotStyle {
                outer_height: 78.0,
                thumb_size: 76.0,
                radius: 8.0,
                pad_x: 12.0,
                pad_y: 6.0,
                action_pad_r: 12.0,
                placeholder_icon_size: 20.0,
                sel_inset_y: 8.0,
            },
            Self::History => MediaSlotStyle {
                outer_height: 72.0,
                thumb_size: 70.0,
                radius: 10.0,
                pad_x: 14.0,
                pad_y: 6.0,
                action_pad_r: 12.0,
                placeholder_icon_size: 20.0,
                sel_inset_y: 10.0,
            },
            Self::Dense => MediaSlotStyle {
                outer_height: 54.0,
                thumb_size: 52.0,
                radius: 8.0,
                pad_x: 10.0,
                pad_y: 4.0,
                action_pad_r: 10.0,
                placeholder_icon_size: 16.0,
                sel_inset_y: 6.0,
            },
        }
    }
}

fn full_bleed_frame(style: MediaSlotStyle, p: Palette) -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .h_full()
        .w(px(style.thumb_size))
        .flex_shrink_0()
        .rounded(px(0.))
        .overflow_hidden()
        .bg(p.hover)
        .text_color(p.dim)
}

fn full_bleed_image(path: &Path, _style: MediaSlotStyle) -> Img {
    img(path.to_owned())
        .size_full()
        .rounded(px(0.))
        .object_fit(ObjectFit::Cover)
}

/// Renders a sharp-cornered square 1:1 thumbnail flush with the rectangular media slot.
pub(crate) fn full_bleed_thumbnail(
    path: &Path,
    fallback_glyph: &'static str,
    style: MediaSlotStyle,
    p: Palette,
) -> AnyElement {
    full_bleed_frame(style, p)
        .when_else(
            path.as_os_str().is_empty(),
            |d| d.child(icon(fallback_glyph).size(px(style.placeholder_icon_size))),
            |d| d.child(full_bleed_image(path, style)),
        )
        .into_any_element()
}

/// Shared full-bleed thumbnail with optional animated grayscale `Deleted` state overlay.
#[allow(clippy::too_many_arguments)]
pub(crate) fn full_bleed_availability_thumbnail(
    anim_id: (&'static str, usize),
    path: &Path,
    fallback_glyph: &'static str,
    deleted: bool,
    style: MediaSlotStyle,
    reduce: bool,
    p: Palette,
) -> AnyElement {
    let owned = path.to_path_buf();
    let icon_sz = style.placeholder_icon_size;
    let deleted_icon_sz = (icon_sz * 0.85).clamp(14.0, 20.0);
    full_bleed_frame(style, p)
        .with_spring(
            anim_id,
            section_spring(if deleted { 1. } else { 0. }, reduce),
            move |d, t| {
                let t = t.clamp(0., 1.);
                let opacity = 1. - 0.65 * t;
                let gray = opacity * t;
                let color = opacity * (1. - t) / (1. - gray);
                d.when(!owned.as_os_str().is_empty() && t < 1., |d| {
                    d.child(full_bleed_image(&owned, style).opacity(color))
                })
                .when(!owned.as_os_str().is_empty() && t > 0., |d| {
                    d.child(
                        full_bleed_image(&owned, style)
                            .absolute()
                            .inset_0()
                            .grayscale(true)
                            .opacity(gray),
                    )
                })
                .when(owned.as_os_str().is_empty() && t < 1., |d| {
                    d.child(
                        div()
                            .opacity(1. - t)
                            .child(icon(fallback_glyph).size(px(icon_sz))),
                    )
                })
                .when(t > 0., |d| {
                    d.child(
                        row()
                            .absolute()
                            .inset_0()
                            .justify_center()
                            .opacity(t)
                            .child(icon("file-x").size(px(deleted_icon_sz)).text_color(p.text)),
                    )
                })
            },
        )
        .into_any_element()
}

/// Combines a slot thumbnail with an optional centered overlay action while filling 100%
/// of the slot's inner height without any top or bottom gap at any DPI scale factor.
pub(crate) fn thumbnail_with_overlay(
    thumb: AnyElement,
    style: MediaSlotStyle,
    overlay: Option<AnyElement>,
) -> AnyElement {
    div()
        .relative()
        .h_full()
        .w(px(style.thumb_size))
        .flex_shrink_0()
        .child(thumb)
        .when_some(overlay, |d, el| d.child(el))
        .into_any_element()
}

/// Transparent centered Open File / Play icon overlay rendered over a media slot thumbnail.
/// Fades smoothly (~150 ms, respecting Reduce Motion) with no fill, background, border,
/// circular container, hover surface, scale, glow, or displacement. While `loading` is true,
/// replaces the icon with a minimalist circular spinner and ignores duplicate clicks.
#[allow(clippy::too_many_arguments)]
pub(crate) fn thumbnail_play_overlay(
    btn_id: impl Into<ElementId>,
    anim_id: (&'static str, usize),
    glyph: &'static str,
    tooltip_label: String,
    style: MediaSlotStyle,
    visible: bool,
    loading: bool,
    reduce: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let hit_sz = (style.thumb_size * 0.68).clamp(40.0, 68.0);
    let icon_sz = (style.thumb_size * 0.30).clamp(18.0, 28.0);
    let shown = visible || loading;
    let glyph_el: AnyElement = if loading {
        let spinner = icon("loader-circle")
            .size(px(icon_sz))
            .text_color(gpui::white());
        crate::motion::spinner(spinner, std::time::Duration::from_millis(800))
    } else {
        icon(glyph)
            .size(px(icon_sz))
            .text_color(gpui::white())
            .into_any_element()
    };
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id(btn_id)
                .size(px(hit_sz))
                .flex()
                .items_center()
                .justify_center()
                .when(!loading, |d| {
                    d.cursor_pointer()
                        .tooltip(crate::widgets::tooltip(tooltip_label))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |ev, w, cx| {
                    cx.stop_propagation();
                    if !loading {
                        on_click(ev, w, cx);
                    }
                })
                .with_spring(
                    anim_id,
                    link_bar_spring(if shown { 1. } else { 0. }, reduce),
                    move |d, t| d.opacity(t.clamp(0., 1.)),
                )
                .child(glyph_el),
        )
        .into_any_element()
}

/// Full-bleed continuous media list row without outer margins, gaps, or outer rounding.
/// Preserves the exact inner slot height, sharp rectangular thumbnail corners,
/// and inner content padding. The continuous rectangular selection bar sits along the
/// thumbnail-to-info seam so it never clips or covers the thumbnail.
pub(crate) fn media_slot_list_row_interactive(
    id: impl Into<ElementId>,
    style: MediaSlotStyle,
    selected: bool,
    interactive: bool,
    p: Palette,
) -> Stateful<Div> {
    row()
        .id(id)
        .relative()
        .items_stretch()
        .w_full()
        .flex_shrink_0()
        .h(px(style.outer_height))
        .overflow_hidden()
        .border_b_1()
        .border_color(p.line.opacity(0.55))
        .bg(if selected {
            p.selected
        } else {
            gpui::transparent_black()
        })
        .when(interactive, |d| d.cursor_pointer())
        .when(interactive && !selected, |d| d.hover(|d| d.bg(p.hover)))
        .focus(|d| d.bg(p.selected))
        .when(selected, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(style.thumb_size))
                    .top_0()
                    .bottom_0()
                    .w(px(3.))
                    .bg(p.accent),
            )
        })
}

pub(crate) fn media_slot_list_row(
    id: impl Into<ElementId>,
    style: MediaSlotStyle,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    media_slot_list_row_interactive(id, style, selected, true, p)
}

/// Shared rounded media slot container for standalone single-item preview cards. Places the
/// selection accent indicator along the thumbnail-to-info seam so it never covers the thumbnail.
pub(crate) fn media_slot_card_interactive(
    id: impl Into<ElementId>,
    style: MediaSlotStyle,
    selected: bool,
    interactive: bool,
    p: Palette,
) -> Stateful<Div> {
    row()
        .id(id)
        .relative()
        .items_stretch()
        .w_full()
        .flex_shrink_0()
        .h(px(style.outer_height))
        .rounded(px(style.radius))
        .overflow_hidden()
        .border_1()
        .border_color(if selected {
            p.accent.opacity(0.78)
        } else {
            p.line
        })
        .bg(if selected { p.selected } else { p.rail })
        .when(interactive, |d| d.cursor_pointer())
        .when(interactive && !selected, |d| {
            d.hover(|d| d.bg(p.hover).border_color(p.line_active.opacity(0.65)))
        })
        .focus(|d| d.border_color(p.accent))
        .when(selected, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(style.thumb_size))
                    .top(px(style.sel_inset_y))
                    .bottom(px(style.sel_inset_y))
                    .w(px(3.))
                    .rounded_r(px(2.))
                    .bg(p.accent),
            )
        })
}

pub(crate) fn media_slot_card(
    id: impl Into<ElementId>,
    style: MediaSlotStyle,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    media_slot_card_interactive(id, style, selected, true, p)
}

/// Standardized padded right-side content region next to a full-bleed thumbnail.
pub(crate) fn media_slot_content(
    style: MediaSlotStyle,
    info: impl IntoElement,
    actions: Option<AnyElement>,
) -> Div {
    row()
        .flex_1()
        .min_w_0()
        .h_full()
        .pl(px(style.pad_x))
        .pr(px(style.action_pad_r))
        .py(px(style.pad_y))
        .gap_3()
        .items_center()
        .child(info)
        .when_some(actions, |d, act| d.child(act))
}

/// Zero-margin full-width slot wrapper for continuous media lists.
pub(crate) fn media_slot_wrapper(slot: impl IntoElement) -> Div {
    div().w_full().child(slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn all_media_slot_sizes_keep_exact_square_thumbnails_without_inner_rounding() {
        for preset in [
            MediaSlotSize::Feature,
            MediaSlotSize::Regular,
            MediaSlotSize::Compact,
            MediaSlotSize::History,
            MediaSlotSize::Dense,
        ] {
            let s = preset.style();
            assert_eq!(
                s.thumb_size,
                s.outer_height - 2.0,
                "square 1:1 in {preset:?}"
            );
            assert!(s.pad_x >= 10.0, "horizontal padding in {preset:?}");
            assert!(s.pad_y >= 4.0, "vertical padding in {preset:?}");
            assert!(
                s.sel_inset_y * 2.0 < s.thumb_size,
                "seam bar fits in {preset:?}"
            );
            let hit = (s.thumb_size * 0.68).clamp(40.0, 68.0);
            let ic = (s.thumb_size * 0.30).clamp(18.0, 28.0);
            assert!(
                hit <= s.thumb_size && ic < hit,
                "overlay proportions fit in {preset:?}"
            );
        }
    }

    #[::core::prelude::v1::test]
    fn filled_play_icon_asset_is_embedded_and_solid() {
        let bytes = Assets
            .load("icons/play-filled.svg")
            .expect("Assets::load must succeed")
            .expect("icons/play-filled.svg must be embedded");
        let svg = std::str::from_utf8(&bytes).expect("play-filled.svg must be valid UTF-8");
        assert!(svg.contains("fill=\"currentColor\""));
        assert!(svg.contains("M5 5a2 2 0 0 1 3.008-1.728"));
    }

    #[::core::prelude::v1::test]
    fn filled_star_icon_asset_is_embedded_and_solid() {
        let bytes = Assets
            .load("icons/star-filled.svg")
            .expect("Assets::load must succeed")
            .expect("icons/star-filled.svg must be embedded");
        let svg = std::str::from_utf8(&bytes).expect("star-filled.svg must be valid UTF-8");
        assert!(svg.contains("fill=\"currentColor\""));
        assert!(svg.contains("M11.525 2.295"));
    }

    #[::core::prelude::v1::test]
    fn indeterminate_pill_stays_inside_rounded_track_bounds() {
        let max_left = 1.0 - INDETERMINATE_WIDTH;
        assert!((indeterminate_pill_left(0.0) - 0.0).abs() < 1e-6);
        assert!((indeterminate_pill_left(0.5) - max_left).abs() < 1e-6);
        assert!((indeterminate_pill_left(1.0) - 0.0).abs() < 1e-6);
        for step in 0..=100 {
            let t = step as f32 / 100.0;
            let left = indeterminate_pill_left(t);
            assert!(
                left >= -1e-6 && left + INDETERMINATE_WIDTH <= 1.0 + 1e-6,
                "indeterminate pill escaped track at t={t}: left={left}"
            );
            let sym = indeterminate_pill_left(1.0 - t);
            assert!(
                (left - sym).abs() < 1e-5,
                "expected symmetric ping-pong at t={t}: {left} vs {sym}"
            );
        }
    }

    #[::core::prelude::v1::test]
    fn slot_surface_and_track_tokens_resolve_for_all_builtin_themes() {
        for theme_id in ThemeId::ALL {
            let p = Palette::for_theme(theme_id, None);
            assert_ne!(p.rail, p.bg, "slot surface distinct in {theme_id:?}");
            assert_ne!(p.hover, p.rail, "hover distinct in {theme_id:?}");
            assert_ne!(p.selected, p.rail, "selected distinct in {theme_id:?}");
            let track = progress_track_color(p);
            assert!(
                track.a > 0.45 && track.a < 0.70,
                "track alpha in {theme_id:?}"
            );
        }
    }
}
