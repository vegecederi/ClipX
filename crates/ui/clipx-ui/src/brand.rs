//! ClipX brand mark. GPUI rasterizes SVG assets once and ignores SMIL, so the animated
//! intro (`assets/icons/app/clipx-intro.svg`) is replayed here: each of its four shapes
//! is tinted as its own layer and driven with the same delays, durations and easing.

use super::*;
use std::borrow::Cow;
use std::time::Duration;

pub(crate) const INTRO_SVG: &str = include_str!("../../../../assets/icons/app/clipx-intro.svg");

/// `(fill, begin seconds, translate start in viewBox units)`, in document order.
const LAYERS: [(u32, f32, (f32, f32)); 4] = [
    (0x38b6e5, 0.0, (-12.0, 0.0)),
    (0x8065e8, 0.08, (10.0, -10.0)),
    (0x30c6a0, 0.16, (10.0, 10.0)),
    (0xf7ad45, 0.38, (0.0, -12.0)),
];
const FADE_SECS: f32 = 0.55;
const MOVE_SECS: f32 = 0.8;
const TOTAL_SECS: f32 = 0.38 + MOVE_SECS;
const VIEW_BOX: f32 = 256.0;
const LAYER_PREFIX: &str = "brand/intro-";

fn path_data(index: usize) -> Option<&'static str> {
    let rest = INTRO_SVG.split("<path ").nth(index + 1)?;
    let rest = &rest[rest.find(" d=\"")? + 4..];
    Some(&rest[..rest.find('"')?])
}

/// Single-shape SVG extracted from the intro file, served through `Assets`.
pub(crate) fn layer_asset(path: &str) -> Option<Cow<'static, [u8]>> {
    let index: usize = path
        .strip_prefix(LAYER_PREFIX)?
        .strip_suffix(".svg")?
        .parse()
        .ok()?;
    let data = path_data(index)?;
    Some(Cow::Owned(
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 256 256\"><path d=\"{data}\"/></svg>"
        )
        .into_bytes(),
    ))
}

/// CSS/SMIL `cubic-bezier(.16, 1, .3, 1)`.
fn ease_out(x: f32) -> f32 {
    let curve = |t: f32, a: f32, b: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if curve(mid, 0.16, 0.3) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve((lo + hi) * 0.5, 1.0, 1.0)
}

/// The colored ClipX mark playing its intro once; static when Reduce Motion is on.
pub(crate) fn animated_logo(size: f32, reduce: bool) -> Div {
    let scale = size / VIEW_BOX;
    div()
        .relative()
        .size(px(size))
        .flex_shrink_0()
        .children(
            LAYERS
                .iter()
                .enumerate()
                .map(|(i, &(fill, begin, (dx, dy)))| {
                    let layer = svg()
                        .path(format!("{LAYER_PREFIX}{i}.svg"))
                        .absolute()
                        .top_0()
                        .left_0()
                        .size(px(size))
                        .text_color(rgb(fill));
                    if reduce {
                        return layer.into_any_element();
                    }
                    layer
                        .with_animation(
                            ("clipx-intro", i),
                            Animation::new(Duration::from_secs_f32(TOTAL_SECS)),
                            move |layer, delta| {
                                let elapsed = delta * TOTAL_SECS - begin;
                                let opacity = (elapsed / FADE_SECS).clamp(0.0, 1.0);
                                let left = 1.0 - ease_out((elapsed / MOVE_SECS).clamp(0.0, 1.0));
                                layer.opacity(opacity).with_transformation(
                                    Transformation::translate(point(
                                        px(dx * scale * left),
                                        px(dy * scale * left),
                                    )),
                                )
                            },
                        )
                        .into_any_element()
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn every_intro_layer_is_extracted_from_the_animated_asset() {
        for (i, (fill, ..)) in LAYERS.iter().enumerate() {
            assert!(path_data(i).is_some_and(|d| d.starts_with('M')));
            assert!(INTRO_SVG.contains(&format!("#{fill:06x}")));
            assert!(layer_asset(&format!("{LAYER_PREFIX}{i}.svg")).is_some());
        }
        assert!(path_data(LAYERS.len()).is_none());
    }
}
