//! GPU-accelerated Circular Reveal paired with smooth color-token interpolation.
//!
//! Because GPUI 0.3 restricts `Window::render_to_image` to test builds and clips
//! `ContentMask<Pixels>` exclusively to axis-aligned rectangles (`stencil_ops: None`),
//! two full widget subtrees cannot be snapshot-composited through a circular mask in
//! production without modifying GPUI/wgpu. To deliver a genuinely smooth, flicker-free
//! transition where 100% of texts, icons, thumbnails, slots, and controls stay crisp:
//! - Every semantic `Palette` token and `gpui-component::Theme` token interpolates
//!   smoothly in RGBA space from `prev_palette` -> `target_palette` using `ease_out_cubic`.
//! - Simultaneously, a non-occluding GPU-accelerated expanding circular wavefront ring
//!   + subtle trailing radial band originates from the Settings Theme selector (or the
//!     content center on other windows), synchronized to the exact same 420 ms curve.
//! - On completion (or immediately under Reduce Motion), the exact target palette is
//!   committed, temporary state is freed, and frame requests stop completely.

use super::*;
use gpui::{PathBuilder, canvas};
use std::time::Instant;

/// Default reveal duration within the requested 350–500 ms window.
pub const REVEAL_DURATION: Duration = Duration::from_millis(420);

/// Circle approximation constant for 4-segment cubic Bézier curves.
const KAPPA: f32 = 0.552_284_8;

#[derive(Clone, Copy, Debug)]
pub enum RevealWindowKind {
    Main { sidebar_w: f32 },
    Settings,
    Secondary,
}

#[derive(Clone, Copy)]
pub struct ThemeReveal {
    pub prev_palette: Palette,
    pub target_palette: Palette,
    pub started_at: Instant,
    pub duration: Duration,
    pub seq: u64,
}

#[derive(Default)]
pub struct ActiveThemeReveal(pub Option<ThemeReveal>);
impl Global for ActiveThemeReveal {}

/// Stores the latest laid-out bounds of the `Theme` selector inside Settings so
/// the Circular Reveal originates directly from the control the user clicked.
#[derive(Default)]
pub struct ThemeSelectorAnchor(pub Option<Bounds<Pixels>>);
impl Global for ThemeSelectorAnchor {}

/// Smooth cubic ease-out curve in `[0.0, 1.0]`.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Computes the Euclidean distance from `origin` to the farthest corner of `bounds`.
pub fn max_cover_radius(bounds: Bounds<Pixels>, origin: Point<Pixels>) -> f32 {
    let left = f32::from(bounds.left());
    let right = f32::from(bounds.right());
    let top = f32::from(bounds.top());
    let bottom = f32::from(bounds.bottom());
    let ox = f32::from(origin.x);
    let oy = f32::from(origin.y);
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
    corners
        .into_iter()
        .map(|(cx, cy)| (cx - ox).hypot(cy - oy))
        .fold(0.0_f32, f32::max)
        + 2.0
}

/// Returns the interpolated `Palette` for the current instant if a reveal is active.
pub fn current_interpolated_palette(cx: &App) -> Option<Palette> {
    let reveal = cx.try_global::<ActiveThemeReveal>().and_then(|r| r.0)?;
    let raw_t =
        (reveal.started_at.elapsed().as_secs_f32() / reveal.duration.as_secs_f32()).clamp(0.0, 1.0);
    if raw_t >= 1.0 {
        return None;
    }
    let eased = ease_out_cubic(raw_t);
    Some(lerp_palette(
        reveal.prev_palette,
        reveal.target_palette,
        eased,
    ))
}

/// Starts (or seamlessly retargets on rapid switches) a synchronized Circular Reveal
/// + smooth color-token transition. Instantaneous when `reduce` is true.
pub fn begin_theme_reveal(prev_p: Palette, new_p: Palette, reduce: bool, cx: &mut App) {
    if reduce {
        if cx
            .try_global::<ActiveThemeReveal>()
            .is_some_and(|r| r.0.is_some())
        {
            cx.set_global(ActiveThemeReveal(None));
        }
        return;
    }
    if prev_p.id == new_p.id {
        return;
    }
    // Retarget smoothly from the mid-flight palette on consecutive switches.
    let start_p = current_interpolated_palette(cx).unwrap_or(prev_p);
    let next_seq = cx
        .try_global::<ActiveThemeReveal>()
        .and_then(|r| r.0.map(|s| s.seq))
        .unwrap_or(0)
        .wrapping_add(1);
    cx.set_global(ActiveThemeReveal(Some(ThemeReveal {
        prev_palette: start_p,
        target_palette: new_p,
        started_at: Instant::now(),
        duration: REVEAL_DURATION,
        seq: next_seq,
    })));
}

/// Records the bounds of the Theme selector control inside the Settings window.
pub fn track_theme_selector_anchor(child: AnyElement) -> Div {
    div().relative().child(child).child(
        canvas(
            |bounds, _, cx| {
                cx.set_global(ThemeSelectorAnchor(Some(bounds)));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full(),
    )
}

fn push_circle_contour(path: &mut PathBuilder, cx: f32, cy: f32, r: f32) {
    let k = r * KAPPA;
    path.move_to(point(px(cx + r), px(cy)));
    path.cubic_bezier_to(
        point(px(cx), px(cy + r)),
        point(px(cx + r), px(cy + k)),
        point(px(cx + k), px(cy + r)),
    );
    path.cubic_bezier_to(
        point(px(cx - r), px(cy)),
        point(px(cx - k), px(cy + r)),
        point(px(cx - r), px(cy + k)),
    );
    path.cubic_bezier_to(
        point(px(cx), px(cy - r)),
        point(px(cx - r), px(cy - k)),
        point(px(cx - k), px(cy - r)),
    );
    path.cubic_bezier_to(
        point(px(cx + r), px(cy)),
        point(px(cx + k), px(cy - r)),
        point(px(cx + r), px(cy - k)),
    );
    path.close();
}

/// Returns a non-interactive, non-occluding overlay element while a Circular Reveal
/// is active, driving synchronized palette/theme interpolation and clearing cleanly
/// once finished (zero residual layer or animation loop).
pub fn overlay(kind: RevealWindowKind, cx: &App) -> Option<AnyElement> {
    let reveal = cx.try_global::<ActiveThemeReveal>().and_then(|r| r.0)?;
    let elapsed = reveal.started_at.elapsed();
    if elapsed >= reveal.duration {
        return None;
    }
    let selector_anchor = match kind {
        RevealWindowKind::Settings => cx.try_global::<ThemeSelectorAnchor>().and_then(|a| a.0),
        _ => None,
    };
    Some(
        div()
            .absolute()
            .inset_0()
            .size_full()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, w, cx| {
                        let raw_t = (reveal.started_at.elapsed().as_secs_f32()
                            / reveal.duration.as_secs_f32())
                        .clamp(0.0, 1.0);
                        let seq = reveal.seq;
                        if raw_t >= 1.0 {
                            let target_p = reveal.target_palette;
                            w.defer(cx, move |w, cx| {
                                let clear = cx
                                    .try_global::<ActiveThemeReveal>()
                                    .and_then(|r| r.0)
                                    .is_some_and(|cur| cur.seq == seq);
                                if clear {
                                    cx.set_global(ActiveThemeReveal(None));
                                    sync_gpui_theme_colors(target_p, w.is_window_active(), cx);
                                    cx.refresh_windows();
                                }
                            });
                            return;
                        }
                        let eased = ease_out_cubic(raw_t);
                        let fade = 1.0 - eased;
                        let interp_p =
                            lerp_palette(reveal.prev_palette, reveal.target_palette, eased);
                        // Keep gpui-component widgets (buttons, inputs, popovers, scrollbars)
                        // interpolating in lockstep with ClipX semantic tokens.
                        if matches!(
                            kind,
                            RevealWindowKind::Settings | RevealWindowKind::Main { .. }
                        ) {
                            w.defer(cx, move |w, cx| {
                                let active = cx
                                    .try_global::<ActiveThemeReveal>()
                                    .and_then(|r| r.0)
                                    .is_some_and(|cur| cur.seq == seq);
                                if active {
                                    sync_gpui_theme_colors(interp_p, w.is_window_active(), cx);
                                }
                            });
                        }

                        let origin = match kind {
                            RevealWindowKind::Settings => selector_anchor
                                .map(|b| b.center())
                                .unwrap_or_else(|| bounds.center()),
                            RevealWindowKind::Main { sidebar_w } => {
                                let width = f32::from(bounds.size.width);
                                let left = f32::from(bounds.left());
                                let sw = sidebar_w.clamp(0.0, width);
                                point(px(left + sw + (width - sw) * 0.5), bounds.center().y)
                            }
                            RevealWindowKind::Secondary => bounds.center(),
                        };
                        let max_r = max_cover_radius(bounds, origin);
                        let r = (max_r * eased).max(1.0);
                        let ox = f32::from(origin.x);
                        let oy = f32::from(origin.y);

                        // Subtle translucent expanding ring band keeps 100% of texts, icons,
                        // thumbnails, slots, and controls completely crisp and visible.
                        let band_width = (44.0 * fade).max(0.0);
                        if band_width > 0.5 && r > band_width {
                            let mut band = PathBuilder::fill();
                            push_circle_contour(&mut band, ox, oy, r);
                            push_circle_contour(&mut band, ox, oy, (r - band_width).max(0.5));
                            if let Ok(path) = band.build() {
                                w.paint_path(path, reveal.prev_palette.bg.opacity(0.14 * fade));
                            }
                        }

                        // Crisp tapering accent wavefront ring synchronized with color lerp.
                        let ring_alpha = 0.65 * fade;
                        if ring_alpha > 0.01 {
                            let stroke_w = 1.0 + 2.0 * fade;
                            let mut ring = PathBuilder::stroke(px(stroke_w));
                            push_circle_contour(&mut ring, ox, oy, r);
                            if let Ok(path) = ring.build() {
                                w.paint_path(
                                    path,
                                    reveal.target_palette.accent.opacity(ring_alpha),
                                );
                            }
                        }

                        w.request_animation_frame();
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn ease_out_cubic_is_monotonic_and_bounded() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(-0.5), 0.0);
        assert_eq!(ease_out_cubic(1.5), 1.0);
        assert!(ease_out_cubic(0.25) > 0.25);
        assert!(ease_out_cubic(0.5) > ease_out_cubic(0.25));
        assert!(ease_out_cubic(0.75) > ease_out_cubic(0.5));
    }

    #[::core::prelude::v1::test]
    fn max_cover_radius_reaches_farthest_corner() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1000.), px(600.)));
        let r_corner = max_cover_radius(bounds, point(px(0.), px(0.)));
        assert!(r_corner >= 1000.0_f32.hypot(600.0));
        let r_center = max_cover_radius(bounds, point(px(500.), px(300.)));
        assert!(r_center >= 500.0_f32.hypot(300.0));
        assert!(r_corner > r_center);
    }

    #[::core::prelude::v1::test]
    fn lerp_palette_interpolates_smoothly_between_endpoints() {
        let a = Palette::for_theme(ThemeId::DefaultDark, None);
        let b = Palette::for_theme(ThemeId::DefaultLight, None);
        assert_eq!(lerp_palette(a, b, 0.0).bg, a.bg);
        assert_eq!(lerp_palette(a, b, 1.0).bg, b.bg);
        let mid = lerp_palette(a, b, 0.5);
        assert_ne!(mid.bg, a.bg);
        assert_ne!(mid.bg, b.bg);
    }
}
