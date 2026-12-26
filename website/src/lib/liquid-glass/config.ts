export type GlassSurfaceKind = 'dock' | 'menu' | 'button' | 'pill';
export type GlassThemeMode = 'light' | 'dark';

/** Global physical parameters passed to the Rust/WASM Snell + Cauchy + Fresnel ray-tracer. */
export interface PhysicalOpticsParams {
  /** Refractive index at the d-line (587.6 nm). Glass ~1.52. */
  ior: number;
  /** Principal dispersion nF - nC (Cauchy equation). */
  dispersion: number;
  /** Relative curved slab thickness. */
  thickness: number;
  /** Air gap behind bottom glass face to DOM backdrop plane. */
  gap: number;
  /** Base bezel width (CSS px). */
  bezelPx: number;
  /** Soft blur pass radius (CSS px). */
  softBlurPx: number;
  /** Heavy blur pass radius (CSS px). */
  heavyBlurPx: number;
}

export interface SurfaceMaterialParams {
  /** Blend factor between sharp/soft scene and heavy blur (0 = crystal clear, 1 = frosted). */
  frost: number;
  /** Relative multiplier on global bezelPx. */
  bezelScale: number;
  /** Superellipse SDF exponent (2.0 = standard rounded rect/capsule, >2.0 = squircle). */
  cornerPower: number;
  /** Corner radius (CSS px); clamped to exact capsule when >= min(halfW, halfH). */
  cornerRadius: number;
  /** Subtle neutral contact shadow multiplier. */
  shadowStrength: number;
  /** Physical Fresnel environment reflection weight. */
  reflectStrength: number;
  /** Specular glint strength (directional + cursor-reactive). */
  specStrength: number;
  /** Base neutral theme tint mix before contrast safeguard. */
  baseTintMix: number;
  /** Adaptive local tint boost when opposite-luminance content passes behind text. */
  adaptiveContrast: number;
  /** Saturation polish for refracted colors. */
  saturationBoost: number;
  /** Scales the Cauchy R/B spread from the WASM LUT (0 = achromatic, 1 = full). */
  chromaticScale: number;
  /** Extra padding around DOM rect for outer contact shadow (CSS px). */
  bleed: number;
}

export const GLOBAL_OPTICS: PhysicalOpticsParams = {
  // Grounded in original vidro-liquido ray-tracing defaults (crown glass slab).
  ior: 1.52,
  dispersion: 0.03,
  thickness: 1.0,
  gap: 0.35,
  bezelPx: 29,
  softBlurPx: 1.8,
  heavyBlurPx: 7.5,
};

const LIGHT_SURFACES: Record<GlassSurfaceKind, SurfaceMaterialParams> = {
  dock: {
    frost: 0.34,
    bezelScale: 1.0,
    cornerPower: 2.0,
    cornerRadius: 999,
    shadowStrength: 0.0,
    reflectStrength: 0.14,
    specStrength: 0.0,
    baseTintMix: 0.04,
    adaptiveContrast: 0.42,
    saturationBoost: 0.22,
    chromaticScale: 0.42,
    bleed: 6,
  },
  menu: {
    frost: 0.38,
    bezelScale: 0.85,
    cornerPower: 2.2,
    cornerRadius: 14,
    shadowStrength: 0.18,
    reflectStrength: 0.1,
    specStrength: 0.0,
    baseTintMix: 0.44,
    adaptiveContrast: 0.36,
    saturationBoost: 0.14,
    chromaticScale: 0.28,
    bleed: 14,
  },
  button: {
    frost: 0.18,
    bezelScale: 0.72,
    cornerPower: 2.0,
    cornerRadius: 12,
    shadowStrength: 0.0,
    reflectStrength: 0.1,
    specStrength: 0.0,
    baseTintMix: 0.08,
    adaptiveContrast: 0.24,
    saturationBoost: 0.16,
    chromaticScale: 0.22,
    bleed: 4,
  },
  pill: {
    frost: 0.16,
    bezelScale: 0.62,
    cornerPower: 2.1,
    cornerRadius: 11,
    shadowStrength: 0.0,
    reflectStrength: 0.1,
    specStrength: 0.0,
    baseTintMix: 0.1,
    adaptiveContrast: 0.24,
    saturationBoost: 0.16,
    chromaticScale: 0.2,
    bleed: 4,
  },
};

const DARK_OVERRIDES: Record<GlassSurfaceKind, Partial<SurfaceMaterialParams>> = {
  dock: {
    frost: 0.36,
    shadowStrength: 0.0,
    reflectStrength: 0.1,
    specStrength: 0.0,
    baseTintMix: 0.06,
    adaptiveContrast: 0.44,
    chromaticScale: 0.34,
  },
  menu: {
    frost: 0.42,
    shadowStrength: 0.28,
    reflectStrength: 0.08,
    specStrength: 0.0,
    baseTintMix: 0.46,
    adaptiveContrast: 0.38,
    chromaticScale: 0.22,
  },
  button: {
    frost: 0.2,
    shadowStrength: 0.0,
    reflectStrength: 0.08,
    specStrength: 0.0,
    baseTintMix: 0.14,
    adaptiveContrast: 0.26,
    chromaticScale: 0.18,
  },
  pill: {
    frost: 0.18,
    shadowStrength: 0.0,
    reflectStrength: 0.08,
    specStrength: 0.0,
    baseTintMix: 0.18,
    adaptiveContrast: 0.26,
    chromaticScale: 0.16,
  },
};

export function resolveSurfaceMaterial(
  kind: GlassSurfaceKind,
  theme: GlassThemeMode,
  isLowTier: boolean,
): SurfaceMaterialParams {
  const base = LIGHT_SURFACES[kind];
  const merged: SurfaceMaterialParams =
    theme === 'dark' ? { ...base, ...DARK_OVERRIDES[kind] } : { ...base };

  if (isLowTier) {
    return {
      ...merged,
      chromaticScale: Math.min(merged.chromaticScale, 0.12),
    };
  }
  return merged;
}

export const GLASS_ENGINE_LIMITS = {
  maxDprHigh: 1.5,
  maxDprLow: 1.0,
  backdropMaxWidth: 1440,
  backdropMaxHeight: 2200,
  dockProgressMs: 280,
} as const;
