//! Optical ray-tracing through the curved edge of molded glass.
//!
//! Adapted from the authorized reference `vidro-liquido` engine (MIT License).
//! The observer looks straight down (incident ray = -z). Each ray enters through
//! the curved Squircle face, refracts via Snell's law, exits through the flat
//! bottom face, and traverses an air gap to the backdrop plane. All lengths are
//! relative to bezel width so one lookup table serves surfaces of any size.

pub const LUT_N: usize = 256;
/// Two RGBA rows: [shiftR, shiftG, shiftB, reflectance] and [nx, nz, height, 0].
pub const LUT_LEN: usize = LUT_N * 2 * 4;

#[derive(Clone, Copy)]
pub struct Optics {
    /// Refractive index at the d-line (587.6 nm).
    pub ior: f32,
    /// Principal dispersion, nF - nC.
    pub dispersion: f32,
    pub thickness: f32,
    pub gap: f32,
}

/// Convex Squircle profile: returns (height, derivative) at t (0 = edge, 1 = plateau).
pub fn profile(t: f32) -> (f32, f32) {
    let u = 1.0 - t.clamp(1e-5, 1.0);
    let k = 1.0 - u.powi(4);
    (k.powf(0.25), u.powi(3) * k.powf(-0.75))
}

/// Cauchy equation parameterized by n_d and principal dispersion nF - nC.
pub fn index_at(o: &Optics, nm: f32) -> f32 {
    let inv = |l: f32| 1.0 / (l * l);
    let n = o.ior + o.dispersion * (inv(nm) - inv(587.6)) / (inv(486.1) - inv(656.3));
    n.max(1.0)
}

/// Exact unpolarized Fresnel reflectance; returns 1.0 under total internal reflection.
pub fn fresnel(n1: f32, n2: f32, sin_i: f32) -> f32 {
    let sin_t = n1 / n2 * sin_i;
    if sin_t >= 1.0 {
        return 1.0;
    }
    let ci = (1.0 - sin_i * sin_i).max(0.0).sqrt();
    let ct = (1.0 - sin_t * sin_t).sqrt();
    let s = (n1 * ci - n2 * ct) / (n1 * ci + n2 * ct);
    let p = (n1 * ct - n2 * ci) / (n1 * ct + n2 * ci);
    0.5 * (s * s + p * p)
}

/// Lateral shift (toward interior) and combined two-interface reflectance at t.
pub fn trace(o: &Optics, n: f32, t: f32) -> (f32, f32) {
    let (h, dh) = profile(t);
    let theta = (dh * o.thickness).atan();
    let sin_i = theta.sin();
    let bend = theta - (sin_i / n).asin();
    let inside = h * o.thickness * bend.tan();

    let sin_out = n * bend.sin();
    let r1 = fresnel(1.0, n, sin_i);
    let r2 = fresnel(n, 1.0, bend.sin());
    // Under total internal reflection nothing transmits (r2 = 1). Clamp sine only
    // so displacement stays finite; reflectance masks that sample in the shader.
    let s = sin_out.min(0.94);
    let air = o.gap * s / (1.0 - s * s).sqrt();
    (inside + air, 1.0 - (1.0 - r1) * (1.0 - r2))
}

pub fn bake(o: &Optics, out: &mut [f32]) {
    let n = [650.0, 550.0, 450.0].map(|l| index_at(o, l));
    for i in 0..LUT_N {
        // Quadratic mapping concentrates LUT samples near the curved edge.
        let u = i as f32 / (LUT_N - 1) as f32;
        let t = u * u;
        let (h, dh) = profile(t);
        let theta = (dh * o.thickness).atan();
        let a = i * 4;
        for c in 0..3 {
            out[a + c] = trace(o, n[c], t).0;
        }
        out[a + 3] = trace(o, n[1], t).1;
        let b = (LUT_N + i) * 4;
        out[b] = theta.sin();
        out[b + 1] = theta.cos();
        out[b + 2] = h;
        out[b + 3] = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GLASS: Optics = Optics {
        ior: 1.52,
        dispersion: 0.03,
        thickness: 1.0,
        gap: 0.2,
    };

    #[test]
    fn plateau_does_not_deviate() {
        let (d, r) = trace(&GLASS, 1.52, 1.0);
        assert!(d.abs() < 1e-4);
        // Two air/glass interfaces at normal incidence: ~4.26% each.
        assert!((r - 0.0834).abs() < 0.002, "{r}");
    }

    #[test]
    fn ior_one_is_invisible() {
        for i in 0..100 {
            let (d, r) = trace(&GLASS, 1.0, i as f32 / 99.0);
            assert!(d.abs() < 1e-3 && r < 1e-3, "{i}: {d} {r}");
        }
    }

    #[test]
    fn total_internal_reflection_past_critical_angle() {
        let critical = 1.0 / 1.52_f32;
        assert!(fresnel(1.52, 1.0, critical + 0.01) == 1.0);
        assert!(fresnel(1.52, 1.0, critical - 0.05) < 1.0);
    }

    #[test]
    fn blue_bends_more_than_red() {
        let (r, b) = (index_at(&GLASS, 650.0), index_at(&GLASS, 450.0));
        assert!(b > r);
        assert!(trace(&GLASS, b, 0.2).0 > trace(&GLASS, r, 0.2).0);
    }

    #[test]
    fn table_is_finite() {
        for ior in [1.0, 1.33, 1.52, 2.42] {
            let mut lut = [0.0; LUT_LEN];
            bake(
                &Optics {
                    ior,
                    dispersion: 0.12,
                    thickness: 2.0,
                    gap: 1.0,
                },
                &mut lut,
            );
            assert!(lut.iter().all(|v| v.is_finite()));
        }
    }
}
