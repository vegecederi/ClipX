// Next-Generation Physical Liquid Glass Shaders (WGSL)
// Adapted from authorized reference `vidro-liquido` (MIT License):
// - Multi-pass pipeline: scene -> soft separable 33-tap blur -> heavy separable 33-tap blur -> glass
// - Squircle/superellipse SDF with analytic gradient
// - 256x2 rgba32float ray-traced LUT (Snell's Law, Cauchy dispersion, Fresnel, TIR)
// - 7-wavelength spectral refraction across 650-450 nm
// - Adaptive luminance tint & premultiplied transparency for HTML overlay composition

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4f(p * 2. - 1., 0., 1.);
}

// ---------- Scene Slice Pass ----------
@group(0) @binding(0) var<uniform> sceneU: vec4f; // x: sceneW, y: sceneH, z: scrollY_px, w: docH_px
@group(0) @binding(1) var sceneSmp: sampler;
@group(0) @binding(2) var scenePage: texture_2d<f32>;

@fragment
fn fs_scene(@builtin(position) c: vec4f) -> @location(0) vec4f {
  let uv = vec2f(c.x / max(sceneU.x, 1.), (c.y + sceneU.z) / max(sceneU.w, 1.));
  return vec4f(textureSampleLevel(scenePage, sceneSmp, clamp(uv, vec2f(0.001), vec2f(0.999)), 0.).rgb, 1.);
}

// ---------- Exact 3D Projected Image Layer Pass (inverse homography) ----------
// layerU[0]: invRow0.xyz, opacity
// layerU[1]: invRow1.xyz, 0
// layerU[2]: invRow2.xyz, 0
// layerU[3]: cx_uv, cy_uv, r_norm_h (<0 disables clip), aspect (w/h)
@group(0) @binding(0) var<uniform> layerU: array<vec4f, 4>;
@group(0) @binding(1) var layerSmp: sampler;
@group(0) @binding(2) var layerTex: texture_2d<f32>;

@fragment
fn fs_layer3d(@builtin(position) c: vec4f) -> @location(0) vec4f {
  let p = vec3f(c.x, c.y, 1.);
  let w = dot(layerU[2].xyz, p);
  if (w <= 1e-5) {
    return vec4f(0.);
  }
  let uv = vec2f(dot(layerU[0].xyz, p) / w, dot(layerU[1].xyz, p) / w);
  if (uv.x < 0. || uv.x > 1. || uv.y < 0. || uv.y > 1.) {
    return vec4f(0.);
  }
  if (layerU[3].z >= 0.) {
    let cd = vec2f((uv.x - layerU[3].x) * layerU[3].w, uv.y - layerU[3].y);
    if (length(cd) > layerU[3].z) {
      return vec4f(0.);
    }
  }
  let tex = textureSampleLevel(layerTex, layerSmp, uv, 0.);
  return vec4f(tex.rgb, tex.a * layerU[0].w);
}

// ---------- Separable Gaussian Blur Pass (33-tap) ----------
@group(0) @binding(0) var<uniform> blurU: vec4f; // xy: step uv, zw: dst size
@group(0) @binding(1) var blurSmp: sampler;
@group(0) @binding(2) var blurSrc: texture_2d<f32>;

@fragment
fn fs_blur(@builtin(position) p: vec4f) -> @location(0) vec4f {
  let uv = p.xy / max(blurU.zw, vec2f(1.));
  var c = vec3f(0.);
  var w = 0.;
  for (var i = -16; i <= 16; i++) {
    let x = f32(i) / 16. * 2.5;
    let g = exp(-.5 * x * x);
    let sampleUv = clamp(uv + blurU.xy * x, vec2f(0.001), vec2f(0.999));
    c += textureSampleLevel(blurSrc, blurSmp, sampleUv, 0.).rgb * g;
    w += g;
  }
  return vec4f(c / w, 1.);
}

// ---------- Physical Glass Pass (per surface, LUT + 7-wavelength Cauchy) ----------
// u[0]: x=sceneW, y=sceneH, z=dpr, w=progress (0..1)
// u[1]: x=shadowStrength, y=reflectStrength, z=lightAngleRad, w=softBlurPx
// u[2]: x=surfOriginX_px, y=surfOriginY_px, z=surfCanvasW_px, w=surfCanvasH_px
// u[3]: a = [centerX_px, centerY_px, halfW_px, halfH_px] (from WASM)
// u[4]: b = [radius_px, frost, bezel_px, tint (-1 dark .. +1 light)] (from WASM)
// u[5]: m = [m00, m01, m11, cornerPower] (from WASM)
// u[6]: x=pointerX_px, y=pointerY_px, z=isDark (0/1), w=specStrength
// u[7]: x=baseTintMix, y=adaptiveContrast, z=saturationBoost, w=chromaticScale
@group(0) @binding(0) var<uniform> u: array<vec4f, 8>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var sceneTex: texture_2d<f32>;
@group(0) @binding(3) var softTex: texture_2d<f32>;
@group(0) @binding(4) var heavyTex: texture_2d<f32>;
@group(0) @binding(5) var lutTex: texture_2d<f32>;

fn rbox(p: vec2f, b: vec2f, r: f32, n: f32) -> f32 {
  let clampedR = min(r, min(b.x, b.y));
  let q = abs(p) - b + clampedR;
  let c = max(q, vec2f(0.));
  return pow(pow(c.x, n) + pow(c.y, n), 1. / n) + min(max(q.x, q.y), 0.) - clampedR;
}

fn shapeDist(p: vec2f) -> f32 {
  let a = u[3];
  let b = u[4];
  let m = u[5];
  let o = p - a.xy;
  let q = vec2f(m.x * o.x + m.y * o.y, m.y * o.x + m.z * o.y);
  return rbox(q, a.zw, b.x, m.w);
}

fn table(t: f32, row: i32) -> vec4f {
  let x = sqrt(clamp(t, 0., 1.)) * 255.;
  let i = i32(x);
  return mix(
    textureLoad(lutTex, vec2i(i, row), 0),
    textureLoad(lutTex, vec2i(min(i + 1, 255), row), 0),
    fract(x),
  );
}

fn behind(p: vec2f, frost: f32) -> vec3f {
  let uv = clamp(p / max(u[0].xy, vec2f(1.)), vec2f(0.001), vec2f(0.999));
  let sharp = textureSampleLevel(sceneTex, smp, uv, 0.).rgb;
  let soft = textureSampleLevel(softTex, smp, uv, 0.).rgb;
  let heavy = textureSampleLevel(heavyTex, smp, uv, 0.).rgb;
  let c = mix(sharp, soft, smoothstep(0., 1.5 * u[0].z, u[1].w));
  return mix(c, heavy, clamp(frost, 0., 1.));
}

@fragment
fn fs_glass(@builtin(position) fragPos: vec4f) -> @location(0) vec4f {
  let progress = clamp(u[0].w, 0., 1.);
  if (progress <= 0.002) {
    return vec4f(0.);
  }

  let px = max(u[0].z, 1.);
  let p = u[2].xy + fragPos.xy;
  let dRaw = shapeDist(p);

  // Subtle neutral contact shadow outside the SDF boundary
  let sd = max(shapeDist(p - vec2f(0., 6. * px)), 0.) / px;
  let shadowAlpha = progress * u[1].x * (.22 * exp(-sd / 12.) + .09 * exp(-sd / 3.5));
  let shadowRgb = vec3f(0.02, 0.035, 0.065);

  if (dRaw > 2. * px) {
    return vec4f(shadowRgb * shadowAlpha, shadowAlpha);
  }

  let ex = vec2f(1., 0.);
  let ey = vec2f(0., 1.);
  let g = vec2f(shapeDist(p + ex) - shapeDist(p - ex), shapeDist(p + ey) - shapeDist(p - ey)) * .5;
  let gl = max(length(g), 1e-4);
  let n = g / gl;
  let d = dRaw / max(gl, .6);

  let bodyMask = clamp(.5 - d, 0., 1.) * progress;
  if (bodyMask <= 0.002) {
    return vec4f(shadowRgb * shadowAlpha, shadowAlpha);
  }

  let frost = clamp(u[4].y * progress, 0., 1.);
  let bezel = max(u[4].z, 1.);
  let inside = max(-d, 0.);
  let tNorm = clamp(inside / bezel, 0., 1.);

  let bend = table(tNorm, 0);
  let surf = table(tNorm, 1);
  let chroma = max(u[7].w, 0.);

  // Physical refraction: 7 wavelengths between 650 nm and 450 nm driven by the Rust LUT
  var col = vec3f(0.);
  var sum = vec3f(0.);
  let dispG = bend.g;
  let dispR = mix(dispG, bend.r, chroma);
  let dispB = mix(dispG, bend.b, chroma);
  for (var i = 0; i < 7; i++) {
    let x = f32(i) / 6.;
    let s = select(mix(dispG, dispB, x * 2. - 1.), mix(dispR, dispG, x * 2.), x < .5);
    let w = max(vec3f(1. - 2. * x, 1. - abs(2. * x - 1.), 2. * x - 1.), vec3f(0.));
    col += behind(p - n * s * bezel * progress, frost) * w;
    sum += w;
  }
  col /= sum;

  // Preserve crisp color richness while keeping light/dark typography legible
  let luma = dot(col, vec3f(.2126, .7152, .0722));
  let isDark = u[6].z > 0.5;
  col = clamp(mix(vec3f(luma), col, 1. + u[7].z * (0.28 + frost)), vec3f(0.), vec3f(1.));

  // Subtle adaptive glass tint steered by the WASM hysteresis spring (u[4].w)
  let themeTint = select(vec3f(0.985, 0.992, 1.0), vec3f(0.088, 0.102, 0.135), isDark);
  let contrastGuard = select(
    smoothstep(0.56, 0.12, luma) * u[7].y,
    smoothstep(0.42, 0.92, luma) * u[7].y,
    isDark,
  );
  let tintAlpha = clamp((u[7].x + 0.24 * frost + contrastGuard) * progress, 0., 0.80);
  col = mix(col, themeTint, tintAlpha);

  // Fresnel reflection of environment driven by physical reflectance bend.a (includes TIR)
  let envUv = clamp((p + n * bezel * 1.2) / max(u[0].xy, vec2f(1.)), vec2f(0.001), vec2f(0.999));
  let envRaw = textureSampleLevel(heavyTex, smp, envUv, 0.).rgb;
  let env = select(envRaw * 1.04 + 0.025, envRaw * 0.94 + vec3f(0.025, 0.035, 0.05), isDark);
  col = mix(col, env, clamp(bend.a * u[1].y * progress, 0., 0.45));

  // Physical surface normal from LUT [sin(theta), cos(theta)]
  let N = normalize(vec3f(n * surf.x, max(surf.y, 0.08)));
  let l = vec2f(cos(u[1].z), sin(u[1].z));
  let V = vec3f(0., 0., 1.);
  let H1 = normalize(vec3f(l * .9, .45) + V);
  let H2 = normalize(vec3f(-l * .9, .45) + V);
  let specBase = pow(max(dot(N, H1), 0.), 68.) + .45 * pow(max(dot(N, H2), 0.), 68.);

  // Gentle cursor-reactive specular glint weighted by proximity
  let ptrDelta = u[6].xy - p;
  let ptrDist = length(ptrDelta);
  let ptrProx = 1. - smoothstep(0., max(u[3].z * 1.4, 220. * px), ptrDist);
  let Hc = normalize(vec3f(clamp(ptrDelta / (190. * px), vec2f(-0.9), vec2f(0.9)), 0.65) + V);
  let specPtr = pow(max(dot(N, Hc), 0.), 48.) * ptrProx * 0.36;

  let specTint = select(vec3f(1.), vec3f(0.80, 0.88, 1.0), isDark);
  let rim = exp(-inside / (1.05 * px));
  let a = dot(n, l);
  let lit = select(.6 * a * a, a * a, a > 0.);
  let rimStrength = select(0.36, 0.26, isDark);
  col += specTint * (u[6].w * (specBase + specPtr) + rim * (.10 + .28 * lit) * rimStrength) * progress;

  // Delicate outer hairline edge definition for crisp separation on same-tone canvas
  let edgeHair = exp(-pow(abs(d), 2.) / (0.65 * px * px));
  let edgeCol = select(vec3f(0.58, 0.64, 0.74), vec3f(0.46, 0.55, 0.72), isDark);
  col = mix(col, edgeCol, edgeHair * select(0.16, 0.22, isDark) * progress);

  let outAlpha = bodyMask + shadowAlpha * (1. - bodyMask);
  let outRgb = col * bodyMask + shadowRgb * shadowAlpha * (1. - bodyMask);
  return vec4f(clamp(outRgb, vec3f(0.), vec3f(1.)), clamp(outAlpha, 0., 1.));
}
