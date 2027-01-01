//! Smooth cross-window fade transition between themes.
//!
//! Interpolates every semantic `Palette` token and `gpui-component::Theme` token
//! uniformly in RGBA space from the previous theme to the target theme over 180 ms
//! using `ease_out_cubic`:
//! - Zero circular masks, expansion waves, displacement, or white/black flashes.
//! - Completely non-blocking (never intercepts input or overlays opaque layers).
//! - Instantaneous when `Reduce Motion` is enabled.
//! - Frees transient state and stops requesting animation frames immediately upon completion.

use super::*;
use gpui::canvas;
use std::time::Instant;

/// Fade transition duration within the 150–200 ms range.
pub const TRANSITION_DURATION: Duration = Duration::from_millis(180);

#[derive(Clone, Copy)]
pub struct ThemeTransition {
    pub prev_palette: Palette,
    pub target_palette: Palette,
    pub started_at: Instant,
    pub duration: Duration,
    pub seq: u64,
}

#[derive(Default)]
pub struct ActiveThemeTransition(pub Option<ThemeTransition>);
impl Global for ActiveThemeTransition {}

/// Smooth cubic ease-out curve in `[0.0, 1.0]`.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Returns the interpolated `Palette` for the current instant if a fade transition is active.
pub fn current_interpolated_palette(cx: &App) -> Option<Palette> {
    let tr = cx.try_global::<ActiveThemeTransition>().and_then(|t| t.0)?;
    let raw_t = (tr.started_at.elapsed().as_secs_f32() / tr.duration.as_secs_f32()).clamp(0.0, 1.0);
    if raw_t >= 1.0 {
        return None;
    }
    let eased = ease_out_cubic(raw_t);
    Some(lerp_palette(tr.prev_palette, tr.target_palette, eased))
}

/// Starts (or smoothly retargets on rapid switches) a uniform fade transition.
/// Clears immediately without animating when `reduce` is `true`.
pub fn begin_theme_transition(prev_p: Palette, new_p: Palette, reduce: bool, cx: &mut App) {
    if reduce {
        if cx
            .try_global::<ActiveThemeTransition>()
            .is_some_and(|t| t.0.is_some())
        {
            cx.set_global(ActiveThemeTransition(None));
        }
        return;
    }
    if prev_p.id == new_p.id && prev_p.accent == new_p.accent {
        return;
    }
    // Retarget seamlessly from the mid-flight palette on consecutive switches.
    let start_p = current_interpolated_palette(cx).unwrap_or(prev_p);
    let next_seq = cx
        .try_global::<ActiveThemeTransition>()
        .and_then(|t| t.0.map(|s| s.seq))
        .unwrap_or(0)
        .wrapping_add(1);
    cx.set_global(ActiveThemeTransition(Some(ThemeTransition {
        prev_palette: start_p,
        target_palette: new_p,
        started_at: Instant::now(),
        duration: TRANSITION_DURATION,
        seq: next_seq,
    })));
}

/// Returns a zero-paint, non-interactive animation driver while a fade transition
/// is active. Synchronizes `gpui-component` theme tokens with ClipX semantic tokens,
/// then clears transient state and stops requesting frames immediately on completion.
pub fn driver(cx: &App) -> Option<AnyElement> {
    let tr = cx.try_global::<ActiveThemeTransition>().and_then(|t| t.0)?;
    if tr.started_at.elapsed() >= tr.duration {
        return None;
    }
    Some(
        canvas(
            |_, _, _| {},
            move |_, _, w, cx| {
                let raw_t = (tr.started_at.elapsed().as_secs_f32() / tr.duration.as_secs_f32())
                    .clamp(0.0, 1.0);
                let seq = tr.seq;
                if raw_t >= 1.0 {
                    let target_p = tr.target_palette;
                    w.defer(cx, move |w, cx| {
                        let clear = cx
                            .try_global::<ActiveThemeTransition>()
                            .and_then(|t| t.0)
                            .is_some_and(|cur| cur.seq == seq);
                        if clear {
                            cx.set_global(ActiveThemeTransition(None));
                            sync_gpui_theme_colors(target_p, w.is_window_active(), cx);
                            cx.refresh_windows();
                        }
                    });
                    return;
                }
                let eased = ease_out_cubic(raw_t);
                let interp_p = lerp_palette(tr.prev_palette, tr.target_palette, eased);
                w.defer(cx, move |w, cx| {
                    let active = cx
                        .try_global::<ActiveThemeTransition>()
                        .and_then(|t| t.0)
                        .is_some_and(|cur| cur.seq == seq);
                    if active {
                        sync_gpui_theme_colors(interp_p, w.is_window_active(), cx);
                    }
                });
                w.request_animation_frame();
            },
        )
        .absolute()
        .size_0()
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
    fn lerp_palette_fades_smoothly_across_light_dark_and_custom_accents() {
        let dark = Palette::for_theme(ThemeId::DefaultDark, None);
        let light = Palette::for_theme(ThemeId::DefaultLight, None);
        let custom = Palette::for_theme(ThemeId::DefaultDark, Some(0xE06C75));
        assert_eq!(lerp_palette(dark, light, 0.0).bg, dark.bg);
        assert_eq!(lerp_palette(dark, light, 1.0).bg, light.bg);
        let mid = lerp_palette(dark, light, 0.5);
        assert_ne!(mid.bg, dark.bg);
        assert_ne!(mid.bg, light.bg);
        let mid_accent = lerp_palette(dark, custom, 0.5);
        assert_ne!(mid_accent.accent, dark.accent);
        assert_ne!(mid_accent.accent, custom.accent);
        assert!((150..=200).contains(&TRANSITION_DURATION.as_millis()));
    }
}
