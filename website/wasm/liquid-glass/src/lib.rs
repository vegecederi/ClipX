//! WebAssembly optical core: ray-traced refraction LUT + 240 Hz damped springs.
//!
//! Adapted from the authorized reference `vidro-liquido` engine (MIT License).
//! Exposes linear-memory pointers directly to JS with zero wasm-bindgen overhead.

pub mod optics;
use core::cell::UnsafeCell;
use optics::{Optics, LUT_LEN};

pub const MAX_SHAPES: usize = 8;
const HEADER: usize = 12;
const STRIDE: usize = 12;
pub const UNIFORM_LEN: usize = HEADER + MAX_SHAPES * STRIDE;

#[derive(Clone, Copy)]
struct Spring {
    x: f32,
    v: f32,
    to: f32,
}

impl Spring {
    const fn at(x: f32) -> Self {
        Spring { x, v: 0.0, to: x }
    }
    /// Semi-implicit Euler; `zeta` < 1 oscillates, 1 is critically damped.
    fn step(&mut self, omega: f32, zeta: f32, dt: f32) {
        self.v += (omega * omega * (self.to - self.x) - 2.0 * zeta * omega * self.v) * dt;
        self.x += self.v * dt;
    }
    fn settle(&mut self, eps: f32) -> bool {
        if (self.to - self.x).abs() < eps && self.v.abs() < eps * 10.0 {
            self.x = self.to;
            self.v = 0.0;
            return true;
        }
        false
    }
}

#[derive(Clone, Copy)]
struct Shape {
    x: Spring,
    y: Spring,
    hw: Spring,
    hh: Spring,
    r: Spring,
    scale: Spring,
    tint: Spring,
    frost: Spring,
    // Area-preserving shear tensor (zero-trace symmetric), only active if stretch > 0.
    da: Spring,
    db: Spring,
    bezel: f32,
    power: f32,
    stretch: f32,
}

const Z: Spring = Spring::at(0.0);
const EMPTY: Shape = Shape {
    x: Z,
    y: Z,
    hw: Z,
    hh: Z,
    r: Z,
    scale: Spring::at(1.0),
    tint: Z,
    frost: Z,
    da: Z,
    db: Z,
    bezel: 1.0,
    power: 2.0,
    stretch: 0.0,
};

struct State {
    shapes: [Shape; MAX_SHAPES],
    count: usize,
    bezel: f32,
    calm: bool,
    acc: f32,
    uniforms: [f32; UNIFORM_LEN],
    lut: [f32; LUT_LEN],
}

struct Global(UnsafeCell<State>);
// Instantiated on the main thread without shared memory / threads.
unsafe impl Sync for Global {}

static STATE: Global = Global(UnsafeCell::new(State {
    shapes: [EMPTY; MAX_SHAPES],
    count: 0,
    bezel: 26.0,
    calm: false,
    acc: 0.0,
    uniforms: [0.0; UNIFORM_LEN],
    lut: [0.0; LUT_LEN],
}));

fn st() -> &'static mut State {
    unsafe { &mut *STATE.0.get() }
}

fn shape(i: u32) -> &'static mut Shape {
    &mut st().shapes[(i as usize).min(MAX_SHAPES - 1)]
}

#[no_mangle]
pub extern "C" fn uniforms_ptr() -> *const f32 {
    st().uniforms.as_ptr()
}

#[no_mangle]
pub extern "C" fn uniforms_len() -> usize {
    UNIFORM_LEN
}

#[no_mangle]
pub extern "C" fn lut_ptr() -> *const f32 {
    st().lut.as_ptr()
}

#[no_mangle]
pub extern "C" fn lut_len() -> usize {
    LUT_LEN
}

#[no_mangle]
pub extern "C" fn max_shapes() -> usize {
    MAX_SHAPES
}

#[no_mangle]
pub extern "C" fn set_optics(ior: f32, dispersion: f32, thickness: f32, gap: f32) {
    optics::bake(
        &Optics {
            ior,
            dispersion,
            thickness,
            gap,
        },
        &mut st().lut,
    );
}

#[no_mangle]
pub extern "C" fn set_world(count: u32, bezel: f32, calm: u32) {
    let s = st();
    s.count = (count as usize).min(MAX_SHAPES);
    s.bezel = bezel;
    s.calm = calm != 0;
}

#[no_mangle]
pub extern "C" fn set_size(i: u32, w: f32, h: f32, r: f32) {
    let s = shape(i);
    s.hw.to = w * 0.5;
    s.hh.to = h * 0.5;
    s.r.to = r;
}

#[no_mangle]
pub extern "C" fn set_material(i: u32, frost: f32, bezel: f32, power: f32, stretch: f32) {
    let s = shape(i);
    s.frost.to = frost;
    s.bezel = bezel;
    s.power = power;
    s.stretch = stretch;
}

#[no_mangle]
pub extern "C" fn set_target(i: u32, x: f32, y: f32) {
    let s = shape(i);
    s.x.to = x;
    s.y.to = y;
}

#[no_mangle]
pub extern "C" fn set_scale(i: u32, k: f32) {
    shape(i).scale.to = k;
}

#[no_mangle]
pub extern "C" fn set_tint(i: u32, t: f32) {
    shape(i).tint.to = t;
}

/// Immediately jumps a shape to its target state (first frame / resize / reduced motion).
#[no_mangle]
pub extern "C" fn snap(i: u32) {
    let s = shape(i);
    for p in [
        &mut s.x,
        &mut s.y,
        &mut s.hw,
        &mut s.hh,
        &mut s.r,
        &mut s.scale,
        &mut s.tint,
        &mut s.frost,
    ] {
        *p = Spring::at(p.to);
    }
    s.da = Z;
    s.db = Z;
}

#[no_mangle]
pub extern "C" fn pos_x(i: u32) -> f32 {
    shape(i).x.x
}

#[no_mangle]
pub extern "C" fn pos_y(i: u32) -> f32 {
    shape(i).y.x
}

/// Advances the simulation at 240 Hz and writes packed GPU uniforms.
/// Returns 1 while any spring is still moving, 0 when completely settled.
#[no_mangle]
pub extern "C" fn step(dt: f32, dpr: f32) -> u32 {
    const H: f32 = 1.0 / 240.0;
    let s = st();
    s.acc += dt.clamp(0.0, 0.05);
    let bounce = |z: f32| if s.calm { 1.0 } else { z };
    while s.acc >= H {
        s.acc -= H;
        for g in &mut s.shapes[..s.count] {
            g.x.step(26.0, bounce(0.72), H);
            g.y.step(26.0, bounce(0.72), H);
            g.hw.step(22.0, bounce(0.84), H);
            g.hh.step(22.0, bounce(0.84), H);
            g.r.step(22.0, 1.0, H);
            g.scale.step(24.0, bounce(0.55), H);
            g.tint.step(14.0, 1.0, H);
            g.frost.step(14.0, 1.0, H);
            if g.stretch > 0.0 && !s.calm {
                let (vx, vy) = (g.x.v, g.y.v);
                let speed = (vx * vx + vy * vy).sqrt();
                let amt = if speed < 1.0 {
                    0.0
                } else {
                    0.3 * g.stretch * (1.0 - (-speed / 1800.0).exp())
                };
                let inv = if speed < 1.0 { 0.0 } else { 1.0 / (speed * speed) };
                g.da.to = amt * (vx * vx - vy * vy) * inv;
                g.db.to = amt * 2.0 * vx * vy * inv;
                g.da.step(30.0, 0.32, H);
                g.db.step(30.0, 0.32, H);
            } else {
                g.da = Z;
                g.db = Z;
            }
        }
    }

    let mut active = false;
    s.uniforms[3] = s.count as f32;
    for (i, g) in s.shapes[..s.count].iter_mut().enumerate() {
        for (p, eps) in [
            (&mut g.x, 0.02),
            (&mut g.y, 0.02),
            (&mut g.hw, 0.02),
            (&mut g.hh, 0.02),
            (&mut g.r, 0.02),
            (&mut g.scale, 3e-4),
            (&mut g.tint, 2e-3),
            (&mut g.frost, 2e-3),
            (&mut g.da, 3e-4),
            (&mut g.db, 3e-4),
        ] {
            active |= !p.settle(eps);
        }
        let (hw, hh) = (g.hw.x.max(1.0), g.hh.x.max(1.0));
        let r = g.r.x.clamp(1.0, hw.min(hh));
        let bezel = (s.bezel * g.bezel).min(r);
        let (a, b) = (g.da.x.clamp(-0.45, 0.45), g.db.x.clamp(-0.45, 0.45));
        let k = 1.0 / ((1.0 - a * a - b * b) * g.scale.x.max(0.1));
        s.uniforms[HEADER + i * STRIDE..][..STRIDE].copy_from_slice(&[
            g.x.x * dpr,
            g.y.x * dpr,
            hw * dpr,
            hh * dpr,
            r * dpr,
            g.frost.x,
            bezel * dpr,
            g.tint.x,
            (1.0 - a) * k,
            -b * k,
            (1.0 + a) * k,
            g.power,
        ]);
    }
    active as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_and_writes_uniforms() {
        set_optics(1.52, 0.03, 1.0, 0.35);
        set_world(1, 24.0, 0);
        set_size(0, 200.0, 60.0, 30.0);
        set_material(0, 0.2, 1.0, 2.0, 0.0);
        set_target(0, 100.0, 40.0);
        snap(0);
        assert_eq!(step(1.0 / 60.0, 1.0), 0);
        let u = &st().uniforms;
        assert_eq!(u[HEADER], 100.0);
        assert_eq!(u[HEADER + 1], 40.0);
        assert_eq!(u[HEADER + 2], 100.0);
        assert_eq!(u[HEADER + 3], 30.0);
        assert_eq!(u[HEADER + 4], 30.0);
    }
}
