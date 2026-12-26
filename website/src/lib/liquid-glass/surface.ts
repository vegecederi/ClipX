import {
  GLASS_ENGINE_LIMITS,
  resolveSurfaceMaterial,
  type GlassSurfaceKind,
  type GlassThemeMode,
  type SurfaceMaterialParams,
} from './config';

export interface GlassSurfaceEntry {
  shapeIndex: number;
  el: HTMLElement;
  kind: GlassSurfaceKind;
  canvas: HTMLCanvasElement;
  ctx2d: CanvasRenderingContext2D;
  material: SurfaceMaterialParams;
  progress: number;
  targetProgress: number;
  /** Hysteresis ink polarity: +1 = dark ink over bright glass, -1 = light ink over dark glass. */
  inkPolarity: number;
}

export function readCurrentThemeMode(): GlassThemeMode {
  return document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
}

export function parseSurfaceKind(raw: string | undefined): GlassSurfaceKind | null {
  if (raw === 'dock' || raw === 'menu' || raw === 'button' || raw === 'pill') {
    return raw;
  }
  return null;
}

export function applyCanvasBleed(canvas: HTMLCanvasElement, bleed: number): void {
  canvas.style.top = `${-bleed}px`;
  canvas.style.left = `${-bleed}px`;
  canvas.style.width = `calc(100% + ${bleed * 2}px)`;
  canvas.style.height = `calc(100% + ${bleed * 2}px)`;
}

export function createSurfaceEntry(
  el: HTMLElement,
  kind: GlassSurfaceKind,
  theme: GlassThemeMode,
  isLowTier: boolean,
  shapeIndex: number,
): GlassSurfaceEntry | null {
  const canvas = document.createElement('canvas');
  canvas.className = 'lg-surface-canvas';
  canvas.setAttribute('aria-hidden', 'true');
  const ctx2d = canvas.getContext('2d');
  if (!ctx2d) return null;

  const material = resolveSurfaceMaterial(kind, theme, isLowTier);
  const initialProgress = computeTargetProgress(el, kind);
  applyCanvasBleed(canvas, material.bleed);
  el.prepend(canvas);

  return {
    shapeIndex,
    el,
    kind,
    canvas,
    ctx2d,
    material,
    progress: initialProgress,
    targetProgress: initialProgress,
    inkPolarity: theme === 'dark' ? -1 : 1,
  };
}

export function computeTargetProgress(el: HTMLElement, kind: GlassSurfaceKind): number {
  if (kind === 'dock') {
    const header = el.closest<HTMLElement>('[data-site-header]');
    return header?.dataset.scrolled === 'true' ? 1 : 0;
  }
  return el.hidden ? 0 : 1;
}

export function advanceSurfaceProgress(entry: GlassSurfaceEntry, dtSec: number): boolean {
  const nextTarget = computeTargetProgress(entry.el, entry.kind);
  entry.targetProgress = nextTarget;

  if (entry.kind !== 'dock') {
    entry.progress = nextTarget;
    return false;
  }

  const diff = nextTarget - entry.progress;
  if (Math.abs(diff) <= 0.008) {
    entry.progress = nextTarget;
    return false;
  }

  const tauSec = GLASS_ENGINE_LIMITS.dockProgressMs / 3200;
  const alpha = 1 - Math.exp(-Math.max(0.004, Math.min(0.25, dtSec)) / Math.max(0.04, tauSec));
  entry.progress += diff * alpha;
  return true;
}

export function isSurfaceVisibleInViewport(entry: GlassSurfaceEntry, rect: DOMRect): boolean {
  if (entry.el.hidden || entry.progress <= 0.005) return false;
  if (rect.width < 2 || rect.height < 2) return false;

  const bleed = entry.material.bleed;
  if (rect.right + bleed < 0 || rect.left - bleed > window.innerWidth) return false;
  if (rect.bottom + bleed < 0 || rect.top - bleed > window.innerHeight) return false;

  const cs = window.getComputedStyle(entry.el);
  return cs.display !== 'none' && cs.visibility !== 'hidden' && Number(cs.opacity) > 0.01;
}

export function destroySurfaceEntry(entry: GlassSurfaceEntry): void {
  entry.canvas.remove();
}
