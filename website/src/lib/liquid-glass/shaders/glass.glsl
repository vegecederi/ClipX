// Shared reference GLSL ES 3.00 shaders (1:1 mathematical parity with glass.wgsl).
// Exported as constants for Vite raw import or split cleanly via marker tags in webgl.ts.

// === VERT ===
#version 300 es
precision highp float;
precision highp int;
void main() {
  vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}

// === SCENE ===
#version 300 es
precision highp float;
precision highp int;
uniform sampler2D page;
uniform vec4 sceneU;
out vec4 o;
void main() {
  vec2 p = gl_FragCoord.xy;
  vec2 uv = vec2(p.x / max(sceneU.x, 1.0), (p.y + sceneU.z) / max(sceneU.w, 1.0));
  o = vec4(textureLod(page, clamp(uv, vec2(0.001), vec2(0.999)), 0.0).rgb, 1.0);
}

// === LAYER3D ===
#version 300 es
precision highp float;
precision highp int;
uniform sampler2D layerTex;
uniform vec4 layerU[4];
out vec4 o;
void main() {
  vec3 p = vec3(gl_FragCoord.x, gl_FragCoord.y, 1.0);
  float w = dot(layerU[2].xyz, p);
  if (w <= 1e-5) {
    o = vec4(0.0);
    return;
  }
  vec2 uv = vec2(dot(layerU[0].xyz, p) / w, dot(layerU[1].xyz, p) / w);
  if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
    o = vec4(0.0);
    return;
  }
  if (layerU[3].z >= 0.0) {
    vec2 cd = vec2((uv.x - layerU[3].x) * layerU[3].w, uv.y - layerU[3].y);
    if (length(cd) > layerU[3].z) {
      o = vec4(0.0);
      return;
    }
  }
  vec4 tex = textureLod(layerTex, uv, 0.0);
  o = vec4(tex.rgb, tex.a * layerU[0].w);
}

// === BLUR ===
#version 300 es
precision highp float;
precision highp int;
uniform sampler2D src;
uniform vec4 blurU;
out vec4 o;
void main() {
  vec2 uv = gl_FragCoord.xy / max(blurU.zw, vec2(1.0));
  vec3 c = vec3(0.0);
  float w = 0.0;
  for (int i = -16; i <= 16; i++) {
    float x = float(i) / 16.0 * 2.5;
    float g = exp(-0.5 * x * x);
    vec2 sampleUv = clamp(uv + blurU.xy * x, vec2(0.001), vec2(0.999));
    c += textureLod(src, sampleUv, 0.0).rgb * g;
    w += g;
  }
  o = vec4(c / w, 1.0);
}

// === GLASS ===
#version 300 es
precision highp float;
precision highp int;
uniform sampler2D sceneTex;
uniform sampler2D softTex;
uniform sampler2D heavyTex;
uniform sampler2D lutTex;
uniform vec4 u[8];
uniform float outCanvasH;
out vec4 o;

float rbox(vec2 p, vec2 b, float r, float n) {
  float clampedR = min(r, min(b.x, b.y));
  vec2 q = abs(p) - b + clampedR;
  vec2 c = max(q, vec2(0.0));
  return pow(pow(c.x, n) + pow(c.y, n), 1.0 / n) + min(max(q.x, q.y), 0.0) - clampedR;
}

float shapeDist(vec2 p) {
  vec4 a = u[3];
  vec4 b = u[4];
  vec4 m = u[5];
  vec2 diff = p - a.xy;
  vec2 q = vec2(m.x * diff.x + m.y * diff.y, m.y * diff.x + m.z * diff.y);
  return rbox(q, a.zw, b.x, m.w);
}

vec4 table(float t, int row) {
  float x = sqrt(clamp(t, 0.0, 1.0)) * 255.0;
  int i = int(x);
  return mix(
    texelFetch(lutTex, ivec2(i, row), 0),
    texelFetch(lutTex, ivec2(min(i + 1, 255), row), 0),
    fract(x)
  );
}

vec3 behind(vec2 p, float frost) {
  vec2 uv = clamp(p / max(u[0].xy, vec2(1.0)), vec2(0.001), vec2(0.999));
  vec3 sharp = textureLod(sceneTex, uv, 0.0).rgb;
  vec3 soft = textureLod(softTex, uv, 0.0).rgb;
  vec3 heavy = textureLod(heavyTex, uv, 0.0).rgb;
  vec3 c = mix(sharp, soft, smoothstep(0.0, 1.5 * u[0].z, u[1].w));
  return mix(c, heavy, clamp(frost, 0.0, 1.0));
}

void main() {
  float progress = clamp(u[0].w, 0.0, 1.0);
  if (progress <= 0.002) {
    o = vec4(0.0);
    return;
  }

  float px = max(u[0].z, 1.0);
  // Top-left local pixel coordinates matching WebGPU viewport origin.
  vec2 localPx = vec2(gl_FragCoord.x, outCanvasH - gl_FragCoord.y);
  vec2 p = u[2].xy + localPx;
  float dRaw = shapeDist(p);

  float sd = max(shapeDist(p - vec2(0.0, 6.0 * px)), 0.0) / px;
  float shadowAlpha = progress * u[1].x * (0.22 * exp(-sd / 12.0) + 0.09 * exp(-sd / 3.5));
  vec3 shadowRgb = vec3(0.02, 0.035, 0.065);

  if (dRaw > 2.0 * px) {
    o = vec4(shadowRgb * shadowAlpha, shadowAlpha);
    return;
  }

  vec2 g = vec2(
    shapeDist(p + vec2(1.0, 0.0)) - shapeDist(p - vec2(1.0, 0.0)),
    shapeDist(p + vec2(0.0, 1.0)) - shapeDist(p - vec2(0.0, 1.0))
  ) * 0.5;
  float gl = max(length(g), 1e-4);
  vec2 n = g / gl;
  float d = dRaw / max(gl, 0.6);

  float bodyMask = clamp(0.5 - d, 0.0, 1.0) * progress;
  if (bodyMask <= 0.002) {
    o = vec4(shadowRgb * shadowAlpha, shadowAlpha);
    return;
  }

  float frost = clamp(u[4].y * progress, 0.0, 1.0);
  float bezel = max(u[4].z, 1.0);
  float inside = max(-d, 0.0);
  float tNorm = clamp(inside / bezel, 0.0, 1.0);

  vec4 bend = table(tNorm, 0);
  vec4 surf = table(tNorm, 1);
  float chroma = max(u[7].w, 0.0);

  vec3 col = vec3(0.0);
  vec3 sum = vec3(0.0);
  float dispG = bend.g;
  float dispR = mix(dispG, bend.r, chroma);
  float dispB = mix(dispG, bend.b, chroma);
  for (int i = 0; i < 7; i++) {
    float x = float(i) / 6.0;
    float s = x < 0.5 ? mix(dispR, dispG, x * 2.0) : mix(dispG, dispB, x * 2.0 - 1.0);
    vec3 w = max(vec3(1.0 - 2.0 * x, 1.0 - abs(2.0 * x - 1.0), 2.0 * x - 1.0), vec3(0.0));
    col += behind(p - n * s * bezel * progress, frost) * w;
    sum += w;
  }
  col /= sum;

  float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
  bool isDark = u[6].z > 0.5;
  col = clamp(mix(vec3(luma), col, 1.0 + u[7].z * (0.28 + frost)), vec3(0.0), vec3(1.0));

  vec3 themeTint = isDark ? vec3(0.088, 0.102, 0.135) : vec3(0.985, 0.992, 1.0);
  float contrastGuard = isDark
    ? smoothstep(0.42, 0.92, luma) * u[7].y
    : smoothstep(0.56, 0.12, luma) * u[7].y;
  float tintAlpha = clamp((u[7].x + 0.24 * frost + contrastGuard) * progress, 0.0, 0.80);
  col = mix(col, themeTint, tintAlpha);

  vec2 envUv = clamp((p + n * bezel * 1.2) / max(u[0].xy, vec2(1.0)), vec2(0.001), vec2(0.999));
  vec3 envRaw = textureLod(heavyTex, envUv, 0.0).rgb;
  vec3 env = isDark ? (envRaw * 0.94 + vec3(0.025, 0.035, 0.05)) : (envRaw * 1.04 + 0.025);
  col = mix(col, env, clamp(bend.a * u[1].y * progress, 0.0, 0.45));

  vec3 N = normalize(vec3(n * surf.x, max(surf.y, 0.08)));
  vec2 l = vec2(cos(u[1].z), sin(u[1].z));
  vec3 V = vec3(0.0, 0.0, 1.0);
  vec3 H1 = normalize(vec3(l * 0.9, 0.45) + V);
  vec3 H2 = normalize(vec3(-l * 0.9, 0.45) + V);
  float specBase = pow(max(dot(N, H1), 0.0), 68.0) + 0.45 * pow(max(dot(N, H2), 0.0), 68.0);

  vec2 ptrDelta = u[6].xy - p;
  float ptrDist = length(ptrDelta);
  float ptrProx = 1.0 - smoothstep(0.0, max(u[3].z * 1.4, 220.0 * px), ptrDist);
  vec3 Hc = normalize(vec3(clamp(ptrDelta / (190.0 * px), vec2(-0.9), vec2(0.9)), 0.65) + V);
  float specPtr = pow(max(dot(N, Hc), 0.0), 48.0) * ptrProx * 0.36;

  vec3 specTint = isDark ? vec3(0.80, 0.88, 1.0) : vec3(1.0);
  float rim = exp(-inside / (1.05 * px));
  float a = dot(n, l);
  float lit = a > 0.0 ? a * a : 0.6 * a * a;
  float rimStrength = isDark ? 0.26 : 0.36;
  col += specTint * (u[6].w * (specBase + specPtr) + rim * (0.10 + 0.28 * lit) * rimStrength) * progress;

  float edgeHair = exp(-pow(abs(d), 2.0) / (0.65 * px * px));
  vec3 edgeCol = isDark ? vec3(0.46, 0.55, 0.72) : vec3(0.58, 0.64, 0.74);
  col = mix(col, edgeCol, edgeHair * (isDark ? 0.22 : 0.16) * progress);

  float outAlpha = bodyMask + shadowAlpha * (1.0 - bodyMask);
  vec3 outRgb = col * bodyMask + shadowRgb * shadowAlpha * (1.0 - bodyMask);
  o = vec4(clamp(outRgb, vec3(0.0), vec3(1.0)), clamp(outAlpha, 0.0, 1.0));
}
