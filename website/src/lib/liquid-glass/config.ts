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
  ior: 1.42,
  dispersion: 0.011,
  thickness: 0.8,
  gap: 0.22,
  bezelPx: 22,
  softBlurPx: 1.65,
  heavyBlurPx: 13.0,
};

const LIGHT_SURFACES: Record<GlassSurfaceKind, SurfaceMaterialParams> = {
  dock: {
    frost: 0.27,
    bezelScale: 0.92,
    cornerPower: 2.0,
    cornerRadius: 34,
    shadowStrength: 0.13,
    reflectStrength: 0.075,
    specStrength: 0.16,
    baseTintMix: 0.34,
    adaptiveContrast: 0.54,
    saturationBoost: 0.18,
    chromaticScale: 0.28,
    bleed: 18,
  },
  menu: {
    frost: 0.32,
    bezelScale: 0.8,
    cornerPower: 2.2,
    cornerRadius: 14,
    shadowStrength: 0.16,
    reflectStrength: 0.065,
    specStrength: 0.15,
    baseTintMix: 0.58,
    adaptiveContrast: 0.4,
    saturationBoost: 0.14,
    chromaticScale: 0.2,
    bleed: 20,
  },
  button: {
    frost: 0.18,
    bezelScale: 0.65,
    cornerPower: 2.0,
    cornerRadius: 12,
    shadowStrength: 0.07,
    reflectStrength: 0.06,
    specStrength: 0.14,
    baseTintMix: 0.38,
    adaptiveContrast: 0.3,
    saturationBoost: 0.14,
    chromaticScale: 0.14,
    bleed: 10,
  },
  pill: {
    frost: 0.16,
    bezelScale: 0.56,
    cornerPower: 2.1,
    cornerRadius: 11,
    shadowStrength: 0.06,
    reflectStrength: 0.055,
    specStrength: 0.12,
    baseTintMix: 0.42,
    adaptiveContrast: 0.3,
    saturationBoost: 0.14,
    chromaticScale: 0.12,
    bleed: 9,
  },
};

const DARK_OVERRIDES: Record<GlassSurfaceKind, Partial<SurfaceMaterialParams>> = {
  dock: {
    frost: 0.3,
    shadowStrength: 0.3,
    reflectStrength: 0.065,
    specStrength: 0.13,
    baseTintMix: 0.38,
    adaptiveContrast: 0.52,
  },
  menu: {
    frost: 0.36,
    shadowStrength: 0.36,
    reflectStrength: 0.055,
    specStrength: 0.12,
    baseTintMix: 0.56,
    adaptiveContrast: 0.42,
  },
  button: {
    frost: 0.2,
    shadowStrength: 0.18,
    reflectStrength: 0.055,
    specStrength: 0.12,
    baseTintMix: 0.42,
    adaptiveContrast: 0.32,
  },
  pill: {
    frost: 0.18,
    shadowStrength: 0.16,
    reflectStrength: 0.05,
    specStrength: 0.11,
    baseTintMix: 0.46,
    adaptiveContrast: 0.32,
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
