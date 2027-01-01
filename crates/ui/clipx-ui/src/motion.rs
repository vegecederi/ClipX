//! The one place that decides what Reduce Motion does *not* stop.
//!
//! Decorative motion (transitions, springs, slides, scaling, the logo intro) goes through
//! GPUI's `with_animation` / `with_spring`, which freezes under `App::reduce_motion`.
//! Essential motion, the looping feedback of an operation in progress, is drawn with the
//! helpers below, which keep running regardless of that preference.

use super::*;
use std::{sync::LazyLock, time::Instant};

static EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

/// An element repainted every frame with its position in a repeating cycle (`0.0..1.0`).
/// It only animates while it is part of the tree, so render it only while work is running.
pub(crate) struct EssentialLoop<E> {
    period: Duration,
    element: Option<E>,
    animate: Box<dyn Fn(E, f32) -> E>,
}

pub(crate) fn essential_loop<E: IntoElement + 'static>(
    period: Duration,
    element: E,
    animate: impl Fn(E, f32) -> E + 'static,
) -> EssentialLoop<E> {
    EssentialLoop {
        period,
        element: Some(element),
        animate: Box::new(animate),
    }
}

/// A rotating icon: the standard spinner for loading and processing states.
pub(crate) fn spinner(icon: gpui_component::Icon, period: Duration) -> AnyElement {
    essential_loop(period, icon, |icon, t| {
        icon.rotate(Radians(t * std::f32::consts::TAU))
    })
    .into_any_element()
}

fn phase(elapsed: Duration, period: Duration) -> f32 {
    (elapsed.as_secs_f64() / period.as_secs_f64()).fract() as f32
}

impl<E: IntoElement + 'static> Element for EssentialLoop<E> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let t = phase(EPOCH.elapsed(), self.period);
        let element = self
            .element
            .take()
            .expect("layout requested once per frame");
        let mut child = (self.animate)(element, t).into_any_element();
        window.request_animation_frame();
        (child.request_layout(window, cx), child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn phase_wraps_every_period() {
        let period = Duration::from_millis(800);
        assert!((phase(Duration::from_millis(200), period) - 0.25).abs() < 1e-6);
        assert!((phase(Duration::from_millis(1000), period) - 0.25).abs() < 1e-6);
    }
}
