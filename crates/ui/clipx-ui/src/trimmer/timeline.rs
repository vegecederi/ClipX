//! Custom timeline: ruler, filmstrip, waveform, selection, playhead and scrollbar.

use super::{Drag, TrimmerView, format_time};
use crate::design::{Palette, caption, col, mono_font, rem_px, row};
use clipx_core::i18n;
use clipx_trimmer::Request;
use gpui::{prelude::*, *};
use std::time::Duration;

const RULER: f32 = 22.;
/// Filmstrip and waveform heights: regular, then on short windows.
const FILM: [f32; 2] = [54., 40.];
const WAVE: [f32; 2] = [48., 32.];
/// Distance within which a marker is grabbed instead of the playhead.
const GRAB: f32 = 9.;
const MIN_SPAN: f64 = 1.;
const STEPS: [f64; 17] = [
    0.1, 0.2, 0.5, 1., 2., 5., 10., 15., 30., 60., 120., 300., 600., 900., 1800., 3600., 7200.,
];

/// Smallest ruler step at least `wanted` seconds long.
fn nice_step(wanted: f64) -> f64 {
    STEPS
        .into_iter()
        .find(|&step| step >= wanted)
        .unwrap_or_else(|| (wanted / 3600.).ceil() * 3600.)
}

impl TrimmerView {
    fn track_width(&self) -> f32 {
        f32::from(self.geometry.track.get().size.width)
    }

    /// Pixel offset of `time` inside a track of `width`.
    fn offset_of(&self, time: f64, width: f32) -> f32 {
        ((time - self.view_start) / self.view_span * f64::from(width)) as f32
    }

    fn time_at(&self, x: Pixels) -> f64 {
        let bounds = self.geometry.track.get();
        if bounds.size.width <= px(0.) {
            return 0.;
        }
        let fraction = f64::from((x - bounds.left()) / bounds.size.width);
        (self.view_start + fraction * self.view_span).clamp(0., self.duration())
    }

    fn scroll_to(&mut self, start: f64) {
        self.view_start = start.clamp(0., (self.duration() - self.view_span).max(0.));
    }

    /// Scales the visible span, keeping `anchor` where it is on screen.
    pub(super) fn zoom(&mut self, factor: f64, anchor: f64) {
        let duration = self.duration();
        if duration <= 0. {
            return;
        }
        let span = (self.view_span * factor).clamp(MIN_SPAN.min(duration), duration);
        let anchor = if (self.view_start..=self.view_start + self.view_span).contains(&anchor) {
            anchor
        } else {
            self.view_start + self.view_span / 2.
        };
        let start = anchor - (anchor - self.view_start) * span / self.view_span;
        self.view_span = span;
        self.scroll_to(start);
    }

    pub(super) fn fit(&mut self) {
        self.view_start = 0.;
        self.view_span = self.duration().max(MIN_SPAN.min(self.duration()));
    }

    /// Pages the view so the playhead stays visible.
    pub(super) fn follow_playhead(&mut self) {
        if self.drag.is_none()
            && (self.position < self.view_start || self.position > self.view_start + self.view_span)
        {
            self.scroll_to(self.position - self.view_span * 0.05);
        }
    }

    /// Filmstrip tiles as `(time shown, x, width)` for a track of `width`.
    fn tiles(&self, width: f32) -> (f64, Vec<(f64, f32)>) {
        let tile = FILM[usize::from(self.compact)] * 16. / 9.;
        let count = (width / tile).ceil().max(1.) as f64;
        let step = nice_step(self.view_span / count);
        let first = (self.view_start / step).floor() * step;
        let tiles = (0..)
            .map(|i| first + f64::from(i) * step)
            .take_while(|&t| t < self.view_start + self.view_span && t < self.duration())
            .map(|t| (t + step / 2., self.offset_of(t, width)))
            .collect();
        ((step / self.view_span) * f64::from(width), tiles)
    }

    /// Asks for the missing filmstrip pictures once the view has settled.
    pub(super) fn queue_thumbnails(&mut self, cx: &mut Context<Self>) {
        let width = self.track_width();
        if self.drag.is_some() || width <= 0. || !self.info().is_some_and(|i| i.has_video) {
            return;
        }
        let last = (self.duration() - 0.2).max(0.);
        let missing: Vec<u64> = self
            .tiles(width)
            .1
            .iter()
            .map(|&(time, _)| (time.min(last) * 1000.).round() as u64)
            .filter(|key| !self.thumbnails.contains_key(key))
            .collect();
        if missing == self.requested {
            return;
        }
        self.requested = missing.clone();
        if missing.is_empty() {
            return;
        }
        // Zooming and scrolling change the set many times a second.
        self.thumbnail_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(150))
                .await;
            let _ = this.update(cx, |v, _| v.send(Request::Thumbnails { times_ms: missing }));
        }));
    }

    fn nearest_thumbnail(&self, time: f64) -> Option<std::sync::Arc<RenderImage>> {
        let key = (time.max(0.) * 1000.) as u64;
        let before = self.thumbnails.range(..=key).next_back();
        let after = self.thumbnails.range(key..).next();
        [before, after]
            .into_iter()
            .flatten()
            .min_by_key(|(k, _)| k.abs_diff(key))
            .map(|(_, image)| image.clone())
    }

    /// Peak of the audio between two instants, from 0 to 1.
    fn level(&self, from: f64, to: f64) -> f32 {
        let first = (from / self.bucket_secs) as usize;
        let last = ((to / self.bucket_secs).ceil() as usize)
            .max(first + 1)
            .min(self.peaks.len());
        self.peaks
            .get(first..last)
            .and_then(|peaks| peaks.iter().max())
            .map_or(0., |&peak| f32::from(peak) / f32::from(self.loudest.max(1)))
    }

    fn pointer_down(&mut self, position: Point<Pixels>) {
        let width = self.track_width();
        let x = f32::from(position.x - self.geometry.track.get().left());
        let start = (x - self.offset_of(self.start, width)).abs();
        let end = (x - self.offset_of(self.end, width)).abs();
        let drag = if start <= GRAB && start <= end {
            Drag::Start
        } else if end <= GRAB {
            Drag::End
        } else {
            self.pause();
            Drag::Playhead
        };
        self.drag = Some(drag);
        self.drag_to(position);
    }

    fn drag_to(&mut self, position: Point<Pixels>) {
        let time = self.time_at(position.x);
        match self.drag {
            // Markers only move state: FFmpeg runs when they are released.
            Some(Drag::Start) => self.set_start(time),
            Some(Drag::End) => self.set_end(time),
            Some(Drag::Playhead) => {
                self.position = time;
                self.send(Request::Frame { time });
            }
            Some(Drag::Scroll(grab)) => {
                let bounds = self.geometry.scrollbar.get();
                if bounds.size.width > px(0.) {
                    let fraction = f64::from((position.x - bounds.left()) / bounds.size.width);
                    self.scroll_to(fraction * self.duration() - grab);
                }
            }
            Some(Drag::Volume) => self.drag_volume(position),
            None => {}
        }
    }

    fn pointer_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.drag.is_some() {
            if event.pressed_button != Some(MouseButton::Left) {
                self.pointer_up(cx);
                return;
            }
            self.drag_to(event.position);
        }
        let hover = self
            .geometry
            .track
            .get()
            .contains(&event.position)
            .then(|| self.time_at(event.position.x));
        if self.drag.is_some() || hover != self.hover {
            self.hover = hover;
            cx.notify();
        }
    }

    fn pointer_up(&mut self, cx: &mut Context<Self>) {
        match self.drag.take() {
            Some(Drag::Start) => self.settle(self.start, cx),
            Some(Drag::End) => self.settle(self.end, cx),
            Some(_) => cx.notify(),
            None => {}
        }
    }

    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        if self.info().is_none() {
            return;
        }
        let delta = event.delta.pixel_delta(px(18.));
        if event.modifiers.secondary(cx) {
            let factor = if delta.y > px(0.) { 0.8 } else { 1.25 };
            self.zoom(factor, self.time_at(event.position.x));
        } else {
            let travel = if delta.x == px(0.) { delta.y } else { delta.x };
            let width = self.track_width().max(1.);
            self.scroll_to(self.view_start - f64::from(f32::from(travel) / width) * self.view_span);
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Whole-file waveform of the audio stage, with the selection highlighted.
    pub(super) fn overview(&self, p: Palette) -> AnyElement {
        const BARS: usize = 120;
        let duration = self.duration().max(0.001);
        let bars = (0..BARS).map(|i| {
            let from = duration * i as f64 / BARS as f64;
            let to = duration * (i + 1) as f64 / BARS as f64;
            let selected = to > self.start && from < self.end;
            let color = if from < self.position && selected {
                p.accent
            } else if selected {
                p.accent.opacity(0.5)
            } else {
                p.line
            };
            div()
                .flex_1()
                .h(px(2. + 46. * self.level(from, to)))
                .rounded_full()
                .bg(color)
        });
        row()
            .w_full()
            .max_w(px(560.))
            .h(px(50.))
            .gap(px(2.))
            .items_center()
            .children(bars)
            .into_any_element()
    }

    pub(super) fn timeline(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let Some(info) = self.info() else {
            return div().flex_shrink_0().into_any_element();
        };
        let width = self.track_width();
        let film_height = FILM[usize::from(self.compact)];
        let wave = WAVE[usize::from(self.compact)];
        let film = if info.has_video { film_height } else { 0. };
        let height = RULER + film + wave;
        let view = cx.entity();
        let view_id = view.entity_id();
        let geometry = self.geometry.clone();

        let (tile_width, tiles) = self.tiles(width);
        let filmstrip = (info.has_video && width > 0.).then(|| {
            div()
                .absolute()
                .top(px(RULER))
                .left_0()
                .right_0()
                .h(px(film_height))
                .overflow_hidden()
                .bg(p.rail)
                .children(tiles.into_iter().filter_map(|(time, x)| {
                    self.nearest_thumbnail(time).map(|image| {
                        div()
                            .absolute()
                            .top_0()
                            .left(px(x))
                            .w(px(tile_width as f32))
                            .h_full()
                            .overflow_hidden()
                            .child(img(image).size_full().object_fit(ObjectFit::Cover))
                    })
                }))
        });

        // Ruler labels; ticks are painted.
        let step = nice_step(self.view_span * 80. / f64::from(width.max(80.)));
        let first = (self.view_start / step).ceil() * step;
        let labels = (0..)
            .map(|i| first + f64::from(i) * step)
            .take_while(|&t| t <= self.view_start + self.view_span && width > 0.)
            .map(|t| {
                let text = format_time(t);
                let text = if step >= 1. {
                    text.split('.').next().unwrap_or_default().to_owned()
                } else {
                    text
                };
                div()
                    .absolute()
                    .top(px(2.))
                    .left(px(self.offset_of(t, width) + 3.))
                    .font_family(mono_font(cx))
                    .text_size(rem_px(10.))
                    .text_color(p.dim)
                    .child(text)
            });

        // Waveform columns, sampled once per three pixels.
        let columns: Vec<f32> = (0..(width / 3.) as usize)
            .map(|i| {
                let at = |x: f32| self.view_start + f64::from(x / width) * self.view_span;
                self.level(at(i as f32 * 3.), at(i as f32 * 3. + 3.))
            })
            .collect();
        let start_x = self.offset_of(self.start, width);
        let end_x = self.offset_of(self.end, width);
        let head_x = self.offset_of(self.position, width);
        let tick_first = self.offset_of((self.view_start / step).floor() * step, width);
        let tick_gap = (step / 5. / self.view_span) as f32 * width;
        let start_hot = self.drag == Some(Drag::Start)
            || self
                .hover
                .is_some_and(|t| (self.offset_of(t, width) - start_x).abs() <= GRAB);
        let end_hot = self.drag == Some(Drag::End)
            || self
                .hover
                .is_some_and(|t| (self.offset_of(t, width) - end_x).abs() <= GRAB);

        let painter = canvas(
            move |bounds, window, _| {
                if geometry.track.get() != bounds {
                    geometry.track.set(bounds);
                    // Sizes are known one frame late; draw again with them.
                    let id = view_id;
                    window.on_next_frame(move |_, cx| cx.notify(id));
                }
            },
            move |bounds, _, window, _| {
                let quad = |x: f32, y: f32, w: f32, h: f32, color: Hsla, radius: f32| {
                    fill(
                        Bounds::new(
                            point(bounds.left() + px(x), bounds.top() + px(y)),
                            size(px(w), px(h)),
                        ),
                        color,
                    )
                    .corner_radii(px(radius))
                };
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    if tick_gap > 2. {
                        let mut x = tick_first;
                        let mut i = 0;
                        while x <= width {
                            let h = if i % 5 == 0 { 8. } else { 4. };
                            window.paint_quad(quad(x, RULER - h, 1., h, p.line, 0.));
                            x += tick_gap;
                            i += 1;
                        }
                    }
                    let middle = RULER + film + wave / 2.;
                    for (i, level) in columns.iter().enumerate() {
                        let h = 1. + (wave - 8.) * level;
                        let x = i as f32 * 3.;
                        let inside = x >= start_x && x <= end_x;
                        let color = if inside { p.accent } else { p.dim };
                        window.paint_quad(quad(x, middle - h / 2., 2., h, color, 1.));
                    }
                    let body = film + wave;
                    let shade = p.bg.opacity(0.68);
                    window.paint_quad(quad(0., RULER, start_x.max(0.), body, shade, 0.));
                    window.paint_quad(quad(end_x, RULER, (width - end_x).max(0.), body, shade, 0.));
                    let selected = end_x - start_x;
                    window.paint_quad(quad(start_x, RULER, selected, 2., p.accent, 0.));
                    window.paint_quad(quad(start_x, height - 2., selected, 2., p.accent, 0.));
                    for (x, hot, left) in [(start_x, start_hot, true), (end_x, end_hot, false)] {
                        let handle = if hot { 11. } else { 8. };
                        let origin = if left { x - handle } else { x };
                        window.paint_quad(quad(origin, RULER, handle, body, p.accent, 3.));
                        window.paint_quad(quad(
                            origin + handle / 2. - 1.,
                            RULER + body / 2. - 9.,
                            2.,
                            18.,
                            p.ink,
                            1.,
                        ));
                    }
                    window.paint_quad(quad(head_x - 1., 6., 2., height - 6., p.text, 0.));
                    window.paint_quad(quad(head_x - 5., 2., 10., 9., p.text, 4.));
                });

                // Window-wide listeners keep a drag alive outside the track.
                let moved = view.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        moved.update(cx, |v, cx| v.pointer_move(event, cx));
                    }
                });
                let released = view.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        released.update(cx, |v, cx| v.pointer_up(cx));
                    }
                });
            },
        )
        .absolute()
        .size_full();

        // Time bubble at the pointer, or at the marker being dragged.
        let bubble = match self.drag {
            Some(Drag::Start) => Some(self.start),
            Some(Drag::End) => Some(self.end),
            Some(Drag::Playhead) => Some(self.position),
            _ => self.hover,
        }
        .map(|time| {
            let x = (self.offset_of(time, width) - 34.).clamp(0., (width - 72.).max(0.));
            div()
                .absolute()
                .top_0()
                .left(px(x))
                .px(px(6.))
                .rounded(px(5.))
                .bg(p.tooltip_bg)
                .border_1()
                .border_color(p.line)
                .font_family(mono_font(cx))
                .text_size(rem_px(10.5))
                .child(format_time(time))
        });

        let track = div()
            .id("trim-track")
            .relative()
            .w_full()
            .h(px(height))
            .overflow_hidden()
            .when_else(
                start_hot || end_hot,
                |d| d.cursor_col_resize(),
                |d| d.cursor_pointer(),
            )
            .children(filmstrip)
            .child(painter)
            .children(labels)
            .children(bubble)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, event: &MouseDownEvent, w, cx| {
                    w.focus(&v.focus, cx);
                    v.pointer_down(event.position);
                    cx.notify();
                }),
            )
            .on_scroll(cx.listener(|v, event: &ScrollEvent, _, cx| v.wheel(event, cx)));

        let duration = self.duration().max(0.001);
        let (from, span) = (
            (self.view_start / duration) as f32,
            (self.view_span / duration) as f32,
        );
        let scroll_geometry = self.geometry.clone();
        let scrollbar = div()
            .id("trim-scrollbar")
            .relative()
            .flex_1()
            .h(px(12.))
            .flex()
            .items_center()
            .child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(p.scrollbar_track),
            )
            .child(
                div()
                    .absolute()
                    .top(px(3.))
                    .h(px(6.))
                    .left(relative(from))
                    .w(relative(span.max(0.02)))
                    .rounded_full()
                    .bg(p.scrollbar_thumb),
            )
            .child(
                canvas(
                    move |bounds, _, _| scroll_geometry.scrollbar.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, event: &MouseDownEvent, _, cx| {
                    let bounds = v.geometry.scrollbar.get();
                    let fraction =
                        f64::from((event.position.x - bounds.left()) / bounds.size.width);
                    let time = fraction * v.duration();
                    // Grab the thumb where it was clicked, or centre it on the click.
                    let inside = time >= v.view_start && time <= v.view_start + v.view_span;
                    let grab = if inside {
                        time - v.view_start
                    } else {
                        v.view_span / 2.
                    };
                    v.drag = Some(Drag::Scroll(grab));
                    v.drag_to(event.position);
                    cx.notify();
                }),
            );

        let zoom_button =
            |id: &'static str, glyph: &'static str, tip: &'static str, factor: Option<f64>| {
                self.icon_button(
                    id,
                    glyph,
                    tip,
                    true,
                    move |v, _, _| match factor {
                        Some(factor) => v.zoom(factor, v.position),
                        None => v.fit(),
                    },
                    cx,
                )
            };
        col()
            .w_full()
            .flex_shrink_0()
            .px_5()
            .gap(px(4.))
            .child(track)
            .child(
                row()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .child(scrollbar)
                    .when(!self.waveform_done, |d| {
                        d.child(caption(i18n::t("trim-analyzing"), p).text_size(rem_px(10.5)))
                    })
                    .child(zoom_button(
                        "trim-zoom-out",
                        "zoom-out",
                        "trim-zoom-out",
                        Some(2.),
                    ))
                    .child(zoom_button(
                        "trim-zoom-in",
                        "zoom-in",
                        "trim-zoom-in",
                        Some(0.5),
                    ))
                    .child(zoom_button("trim-fit", "maximize", "trim-fit", None)),
            )
            .into_any_element()
    }
}
