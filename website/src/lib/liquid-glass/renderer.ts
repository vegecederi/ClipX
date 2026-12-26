import { BackdropMirror, collectProjected3DLayers } from './backdrop';
import { createWebGL2Backend } from './backends/webgl';
import { createWebGPUBackend } from './backends/webgpu';
import type { GlassBackend } from './backends/types';
import { GLASS_ENGINE_LIMITS, GLOBAL_OPTICS, resolveSurfaceMaterial } from './config';
import { loadGlassCore, type LoadedGlassCore } from './core';
import { activateCssFallback, activateGpuMode } from './fallback';
import {
  advanceSurfaceProgress,
  applyCanvasBleed,
  createSurfaceEntry,
  destroySurfaceEntry,
  isSurfaceVisibleInViewport,
  parseSurfaceKind,
  readCurrentThemeMode,
  type GlassSurfaceEntry,
} from './surface';

// Match Rust WASM lib.rs constants
const WASM_HEADER = 12;
const WASM_STRIDE = 12;

export interface GlassDiagnostics {
  mode: 'webgpu' | 'webgl2' | 'fallback';
  backend: 'webgpu' | 'webgl2' | 'css';
  quality: 'high' | 'low';
  wasmReady: boolean;
  wasmBytes: number;
  adapterVendor: string;
  surfaces: number;
  backdropVersion: number;
  backdropSize: [number, number];
  lastFrameMs: number;
}

declare global {
  interface Window {
    __clipxGlass?: () => GlassDiagnostics;
  }
}

function prefersReducedMotionNow(): boolean {
  return (
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

function requestedBackendOverride(): 'webgpu' | 'webgl' | 'css' {
  const param = new URLSearchParams(window.location.search).get('backend');
  if (param === 'webgl' || param === 'webgl2') return 'webgl';
  if (param === 'css' || param === 'fallback') return 'css';
  return 'webgpu';
}

export class LiquidGlassRenderer {
  private core: LoadedGlassCore | null = null;
  private backend: GlassBackend | null = null;
  private backdropMirror = new BackdropMirror();
  private surfaces: GlassSurfaceEntry[] = [];
  private surfaceUniformScratch = new Float32Array(8 * 4);

  private theme = readCurrentThemeMode();
  private isLowTier = false;
  private reducedMotion = prefersReducedMotionNow();
  private disposed = false;
  private starting = false;

  private pointerX = -9999;
  private pointerY = -9999;
  private targetPointerX = -9999;
  private targetPointerY = -9999;
  private rafId: number | null = null;
  private lastTs = 0;
  private lastFrameMs = 0;

  private backdropDirty = true;
  private sceneDirty = true;
  private lastPrepScrollY = -99999;
  private lastPrepBackdropVer = -1;
  private lastPrepSceneW = 0;
  private lastPrepSceneH = 0;

  private resizeTimer: number | null = null;
  private backdropDebounceTimer: number | null = null;
  private observers: MutationObserver[] = [];
  private cleanupFns: Array<() => void> = [];

  public async init(): Promise<boolean> {
    if (this.starting || this.disposed) return false;
    this.starting = true;

    const override = requestedBackendOverride();
    if (override === 'css') {
      this.starting = false;
      activateCssFallback('forced-css');
      this.exposeDiagnostics('fallback', 'css');
      return false;
    }

    try {
      this.core = await loadGlassCore();
    } catch {
      this.starting = false;
      activateCssFallback('wasm-unavailable');
      this.exposeDiagnostics('fallback', 'css');
      return false;
    }

    const ok = await this.initBackend(override);
    this.starting = false;
    if (!ok) return false;

    if (document.fonts?.ready) {
      await document.fonts.ready;
    }
    if (this.disposed) {
      this.dispose();
      return false;
    }

    this.mountSurfaces();
    this.syncOptics();
    this.uploadBackdrop();
    this.bindListeners();
    this.exposeDiagnostics(this.backend!.name, this.backend!.name);
    this.scheduleRender();
    return true;
  }

  private async initBackend(prefer: 'webgpu' | 'webgl'): Promise<boolean> {
    const oldBackend = this.backend;
    this.backend = null;
    oldBackend?.destroy();

    let next: GlassBackend | null = null;
    if (prefer === 'webgpu') {
      try {
        next = await createWebGPUBackend(() => {
          if (!this.disposed) {
            void this.switchToFallbackBackend('webgl');
          }
        });
      } catch {
        // Silent fallthrough to WebGL 2 backend.
      }
    }

    if (!next) {
      try {
        next = await createWebGL2Backend(() => {
          if (!this.disposed) {
            this.handleFatalFailure('webgl-context-lost');
          }
        });
      } catch {
        this.handleFatalFailure('no-gpu-backend');
        return false;
      }
    }

    this.backend = next;
    const lowCores =
      typeof navigator.hardwareConcurrency === 'number' && navigator.hardwareConcurrency <= 2;
    this.isLowTier = next.isFallbackAdapter || lowCores;

    activateGpuMode(
      next.name,
      this.isLowTier ? 'low' : 'high',
      this.core !== null,
      this.core?.wasmBytes ?? 0,
      next.adapterVendor,
    );
    return true;
  }

  private async switchToFallbackBackend(target: 'webgl'): Promise<void> {
    if (this.disposed || this.starting) return;
    this.starting = true;
    const ok = await this.initBackend(target);
    this.starting = false;
    if (!ok || !this.backend) return;

    this.syncOptics();
    this.lastPrepBackdropVer = -1;
    this.lastPrepScrollY = -99999;
    this.backdropDirty = true;
    this.exposeDiagnostics(this.backend.name, this.backend.name);
    this.scheduleRender();
  }

  private handleFatalFailure(reason: string): void {
    this.dispose();
    activateCssFallback(reason);
    this.exposeDiagnostics('fallback', 'css');
  }

  private exposeDiagnostics(
    mode: 'webgpu' | 'webgl2' | 'fallback',
    backend: 'webgpu' | 'webgl2' | 'css',
  ): void {
    window.__clipxGlass = () => {
      const snap = this.backdropMirror.getSnapshot();
      return {
        mode,
        backend,
        quality: this.isLowTier ? 'low' : 'high',
        wasmReady: this.core !== null,
        wasmBytes: this.core?.wasmBytes ?? 0,
        adapterVendor: this.backend?.adapterVendor ?? '',
        surfaces: this.surfaces.length,
        backdropVersion: snap.version,
        backdropSize: [snap.canvas.width, snap.canvas.height],
        lastFrameMs: Number(this.lastFrameMs.toFixed(2)),
      };
    };
  }

  private getTargetDpr(): number {
    const cap = this.isLowTier ? GLASS_ENGINE_LIMITS.maxDprLow : GLASS_ENGINE_LIMITS.maxDprHigh;
    return Math.min(window.devicePixelRatio || 1, cap);
  }

  private syncOptics(): void {
    if (!this.core || !this.backend) return;
    const c = this.core.exports;
    c.set_optics(
      GLOBAL_OPTICS.ior,
      GLOBAL_OPTICS.dispersion,
      GLOBAL_OPTICS.thickness,
      GLOBAL_OPTICS.gap,
    );
    c.set_world(this.surfaces.length, GLOBAL_OPTICS.bezelPx, this.reducedMotion ? 1 : 0);
    this.backend.setLut(this.core.lut);
  }

  private mountSurfaces(): void {
    for (const s of this.surfaces) destroySurfaceEntry(s);
    this.surfaces = [];

    if (!this.core) return;
    const nodes = document.querySelectorAll<HTMLElement>('[data-lg-surface]');
    let idx = 0;
    for (const el of Array.from(nodes)) {
      if (idx >= this.core.maxShapes) break;
      const kind = parseSurfaceKind(el.dataset.lgSurface);
      if (!kind) continue;
      const entry = createSurfaceEntry(el, kind, this.theme, this.isLowTier, idx);
      if (!entry) continue;
      const m = entry.material;
      // stretch = 0 disables costly elastic shear deformation (kept crisp for website UI).
      this.core.exports.set_material(idx, m.frost, m.bezelScale, m.cornerPower, 0.0);
      this.core.exports.set_tint(idx, this.theme === 'dark' ? -0.8 : 0.85);
      const r = el.getBoundingClientRect();
      this.core.exports.set_size(idx, Math.max(2, r.width), Math.max(2, r.height), m.cornerRadius);
      this.core.exports.set_target(idx, r.left + r.width * 0.5, r.top + r.height * 0.5);
      this.core.exports.snap(idx);
      this.surfaces.push(entry);
      idx += 1;
    }
  }

  private uploadBackdrop(): void {
    if (!this.backend) return;
    const dpr = this.getTargetDpr();
    const snapshot = this.backdropMirror.capture(this.backend.maxTexture, dpr);
    this.backend.setPage(snapshot.canvas);
    this.backdropDirty = false;
  }

  private markBackdropDirty(delayMs = 0): void {
    this.backdropDirty = true;
    if (delayMs <= 0) {
      this.scheduleRender();
      return;
    }
    if (this.backdropDebounceTimer !== null) {
      window.clearTimeout(this.backdropDebounceTimer);
    }
    this.backdropDebounceTimer = window.setTimeout(() => {
      this.backdropDebounceTimer = null;
      this.scheduleRender();
    }, delayMs);
  }

  private refreshThemeMaterials(): void {
    const nextTheme = readCurrentThemeMode();
    if (nextTheme === this.theme) return;
    this.theme = nextTheme;
    for (const s of this.surfaces) {
      s.material = resolveSurfaceMaterial(s.kind, this.theme, this.isLowTier);
      applyCanvasBleed(s.canvas, s.material.bleed);
      this.core?.exports.set_material(
        s.shapeIndex,
        s.material.frost,
        s.material.bezelScale,
        s.material.cornerPower,
        0.0,
      );
      s.inkPolarity = this.theme === 'dark' ? -1 : 1;
      this.core?.exports.set_tint(s.shapeIndex, this.theme === 'dark' ? -0.8 : 0.85);
    }
    this.markBackdropDirty(30);
  }

  private bindListeners(): void {
    const onScroll = () => this.scheduleRender();
    window.addEventListener('scroll', onScroll, { passive: true });
    this.cleanupFns.push(() => window.removeEventListener('scroll', onScroll));

    const onResize = () => {
      if (this.resizeTimer !== null) window.clearTimeout(this.resizeTimer);
      this.resizeTimer = window.setTimeout(() => {
        this.resizeTimer = null;
        this.markBackdropDirty(0);
      }, 140);
      this.scheduleRender();
    };
    window.addEventListener('resize', onResize, { passive: true });
    this.cleanupFns.push(() => window.removeEventListener('resize', onResize));

    const onPointerMove = (event: PointerEvent) => {
      if (this.reducedMotion || event.pointerType === 'touch') return;
      this.targetPointerX = event.clientX;
      this.targetPointerY = event.clientY;
      if (this.pointerX < -1000) {
        this.pointerX = this.targetPointerX;
        this.pointerY = this.targetPointerY;
      }
      this.scheduleRender();
    };
    window.addEventListener('pointermove', onPointerMove, { passive: true });
    this.cleanupFns.push(() => window.removeEventListener('pointermove', onPointerMove));

    const onVisibility = () => {
      if (document.hidden && this.rafId !== null) {
        window.cancelAnimationFrame(this.rafId);
        this.rafId = null;
      } else if (!document.hidden) {
        this.scheduleRender();
      }
    };
    document.addEventListener('visibilitychange', onVisibility);
    this.cleanupFns.push(() => document.removeEventListener('visibilitychange', onVisibility));

    const reducedMq =
      typeof window.matchMedia === 'function'
        ? window.matchMedia('(prefers-reduced-motion: reduce)')
        : null;
    if (reducedMq) {
      const onReduced = (ev: MediaQueryListEvent) => {
        this.reducedMotion = ev.matches;
        if (ev.matches) {
          this.pointerX = -9999;
          this.pointerY = -9999;
          this.targetPointerX = -9999;
          this.targetPointerY = -9999;
        }
        this.syncOptics();
        this.scheduleRender();
      };
      reducedMq.addEventListener('change', onReduced);
      this.cleanupFns.push(() => reducedMq.removeEventListener('change', onReduced));
    }

    const rootObserver = new MutationObserver(() => this.refreshThemeMaterials());
    rootObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    this.observers.push(rootObserver);

    const header = document.querySelector<HTMLElement>('[data-site-header]');
    if (header) {
      const headerObs = new MutationObserver(() => this.scheduleRender());
      headerObs.observe(header, { attributes: true, attributeFilter: ['data-scrolled'] });
      this.observers.push(headerObs);
    }

    const showcase = document.querySelector<HTMLElement>('[data-preview-showcase]');
    if (showcase) {
      const showcaseObs = new MutationObserver(() => {
        this.sceneDirty = true;
        this.markBackdropDirty(300);
      });
      showcaseObs.observe(showcase, { attributes: true, attributeFilter: ['data-preview-theme'] });
      this.observers.push(showcaseObs);
    }

    const onPreviewTransform = () => {
      this.sceneDirty = true;
      this.scheduleRender();
    };
    window.addEventListener('clipx:preview-transform', onPreviewTransform);
    this.cleanupFns.push(() =>
      window.removeEventListener('clipx:preview-transform', onPreviewTransform),
    );

    const previewStage = document.querySelector<HTMLElement>('[data-preview-stage]');
    if (previewStage) {
      const onPreviewMotion = () => {
        this.sceneDirty = true;
        this.scheduleRender();
      };
      previewStage.addEventListener('animationstart', onPreviewMotion);
      previewStage.addEventListener('transitionstart', onPreviewMotion);
      this.cleanupFns.push(() => {
        previewStage.removeEventListener('animationstart', onPreviewMotion);
        previewStage.removeEventListener('transitionstart', onPreviewMotion);
      });
    }

    const menuObs = new MutationObserver(() => this.scheduleRender());
    for (const s of this.surfaces) {
      if (s.kind === 'menu') {
        menuObs.observe(s.el, { attributes: true, attributeFilter: ['hidden'] });
      }
    }
    this.observers.push(menuObs);

    const releaseNodes = document.querySelectorAll<HTMLElement>(
      '[data-release-pill-text], [data-primary-download-label], [data-dl-version], [data-dl-asset-name]',
    );
    if (releaseNodes.length > 0) {
      const releaseObs = new MutationObserver(() => this.markBackdropDirty(80));
      for (const n of releaseNodes) {
        releaseObs.observe(n, { childList: true, characterData: true, subtree: true });
      }
      this.observers.push(releaseObs);
    }

    const twGroups = document.querySelectorAll<HTMLElement>('[data-tw-group]');
    if (twGroups.length > 0) {
      const twObs = new MutationObserver((mutations) => {
        for (const m of mutations) {
          const target = m.target as HTMLElement;
          if (target.dataset.twDone === 'true') {
            this.markBackdropDirty(40);
            break;
          }
        }
      });
      for (const group of Array.from(twGroups)) {
        twObs.observe(group, { attributes: true, attributeFilter: ['data-tw-done'] });
      }
      this.observers.push(twObs);
    }

    const hero = document.querySelector<HTMLElement>('[data-hero-section]');
    if (hero) {
      const heroObs = new MutationObserver(() => {
        if (hero.dataset.entrance === 'done') this.markBackdropDirty(40);
      });
      heroObs.observe(hero, { attributes: true, attributeFilter: ['data-entrance'] });
      this.observers.push(heroObs);
    }

    const techSections = document.querySelectorAll<HTMLElement>('[data-tech-section]');
    if (techSections.length > 0) {
      const techObs = new MutationObserver((mutations) => {
        for (const m of mutations) {
          const target = m.target as HTMLElement;
          if (target.dataset.revealed === 'true') {
            this.markBackdropDirty(920);
            break;
          }
        }
      });
      for (const sec of Array.from(techSections)) {
        techObs.observe(sec, { attributes: true, attributeFilter: ['data-revealed'] });
      }
      this.observers.push(techObs);
    }

    const onMainImageLoad = (ev: Event) => {
      if (ev.target instanceof HTMLImageElement) {
        this.sceneDirty = true;
        this.markBackdropDirty(40);
      }
    };
    const mainEl = document.querySelector('main');
    if (mainEl) {
      mainEl.addEventListener('load', onMainImageLoad, true);
      this.cleanupFns.push(() => mainEl.removeEventListener('load', onMainImageLoad, true));
    }

    const onPageHide = () => this.dispose();
    window.addEventListener('pagehide', onPageHide, { once: true });
    this.cleanupFns.push(() => window.removeEventListener('pagehide', onPageHide));
  }

  private scheduleRender(): void {
    if (this.disposed || document.hidden || this.rafId !== null) return;
    this.rafId = window.requestAnimationFrame((ts) => this.renderFrame(ts));
  }

  private renderFrame(nowMs: number): void {
    this.rafId = null;
    if (this.disposed || document.hidden || !this.backend || !this.core) return;

    const frameStart = performance.now();
    const dt = this.lastTs > 0 ? Math.min((nowMs - this.lastTs) / 1000, 0.05) : 1 / 60;
    this.lastTs = nowMs;

    if (this.backdropDirty) {
      this.uploadBackdrop();
    }

    let needsAnotherFrame = false;

    if (!this.reducedMotion && this.targetPointerX > -1000) {
      const dx = this.targetPointerX - this.pointerX;
      const dy = this.targetPointerY - this.pointerY;
      if (Math.abs(dx) > 0.6 || Math.abs(dy) > 0.6) {
        this.pointerX += dx * 0.18;
        this.pointerY += dy * 0.18;
        needsAnotherFrame = true;
      } else {
        this.pointerX = this.targetPointerX;
        this.pointerY = this.targetPointerY;
      }
    }

    const dpr = this.getTargetDpr();
    const sceneW = Math.max(1, Math.round(document.documentElement.clientWidth * dpr));
    const sceneH = Math.max(1, Math.round(window.innerHeight * dpr));
    const scrollX = window.scrollX;
    const scrollY = window.scrollY;
    const snapshot = this.backdropMirror.getSnapshot();

    this.backend.resizeScene(sceneW, sceneH);

    // Keep syncing live 3D entrance/crossfade frames until CSS animations settle.
    const previewStage = document.querySelector<HTMLElement>('[data-preview-stage]');
    const hasActive3DAnim =
      previewStage !== null &&
      typeof previewStage.getAnimations === 'function' &&
      previewStage.getAnimations({ subtree: true }).some((a) => a.playState === 'running');
    if (hasActive3DAnim) {
      this.sceneDirty = true;
      needsAnotherFrame = true;
    }

    // Run multi-pass scene + 3D projected layers + separable blur ONLY when scroll, viewport,
    // backdrop, or 3D projection changed.
    const needsBackdropPasses =
      this.sceneDirty ||
      this.lastPrepBackdropVer !== snapshot.version ||
      Math.abs(this.lastPrepScrollY - scrollY) >= 0.5 ||
      this.lastPrepSceneW !== sceneW ||
      this.lastPrepSceneH !== sceneH;

    const softBlurPx = Math.max(GLOBAL_OPTICS.softBlurPx * dpr, dpr * 0.75);
    const heavyBlurPx = GLOBAL_OPTICS.heavyBlurPx * dpr;

    if (needsBackdropPasses) {
      const projectedLayers = collectProjected3DLayers(dpr);
      this.backend.prepareBackdrop(
        sceneW,
        sceneH,
        scrollY * dpr,
        snapshot.docHeight * dpr,
        softBlurPx,
        heavyBlurPx,
        projectedLayers,
      );
      this.sceneDirty = false;
      this.lastPrepBackdropVer = snapshot.version;
      this.lastPrepScrollY = scrollY;
      this.lastPrepSceneW = sceneW;
      this.lastPrepSceneH = sceneH;
    }

    // Update WASM shape targets & luminance hysteresis for visible surfaces.
    const visible: Array<{ entry: GlassSurfaceEntry; rect: DOMRect }> = [];
    for (const s of this.surfaces) {
      if (advanceSurfaceProgress(s, dt)) needsAnotherFrame = true;
      if (s.progress <= 0.005 || s.el.hidden) {
        s.canvas.style.opacity = '0';
        continue;
      }
      const rect = s.el.getBoundingClientRect();
      if (!isSurfaceVisibleInViewport(s, rect)) {
        s.canvas.style.opacity = '0';
        continue;
      }
      const i = s.shapeIndex;
      this.core.exports.set_size(i, rect.width, rect.height, s.material.cornerRadius);
      this.core.exports.set_target(i, rect.left + rect.width * 0.5, rect.top + rect.height * 0.5);
      // Sync live CSS dock width transition directly without rubbery double-spring lag.
      this.core.exports.snap(i);

      // Reference hysteresis luminance adaptation.
      const lum = this.backdropMirror.luma(rect.left + scrollX, rect.top + scrollY, rect.width, rect.height);
      const nextInk = s.inkPolarity > 0 ? (lum < 0.44 ? -1 : 1) : (lum > 0.56 ? 1 : -1);
      if (nextInk !== s.inkPolarity) {
        s.inkPolarity = nextInk;
        this.core.exports.set_tint(i, nextInk > 0 ? 0.85 : -0.8);
      }
      visible.push({ entry: s, rect });
    }

    // Step WASM core (writes packed shape uniform slices directly into linear memory).
    if (this.core.exports.step(dt, dpr) === 1) {
      needsAnotherFrame = true;
    }

    const u = this.surfaceUniformScratch;
    const lightRad = (235 * Math.PI) / 180;
    const isDarkNum = this.theme === 'dark' ? 1 : 0;

    for (const { entry, rect } of visible) {
      const m = entry.material;
      const bleed = m.bleed;
      const cssW = rect.width + bleed * 2;
      const cssH = rect.height + bleed * 2;
      const pxW = Math.max(1, Math.round(cssW * dpr));
      const pxH = Math.max(1, Math.round(cssH * dpr));

      this.backend.ensureOutputSize(pxW, pxH);
      if (entry.canvas.width !== pxW || entry.canvas.height !== pxH) {
        entry.canvas.width = pxW;
        entry.canvas.height = pxH;
      }

      const wasmBase = WASM_HEADER + entry.shapeIndex * WASM_STRIDE;
      const wu = this.core.uniforms;

      // u[0]: sceneW, sceneH, dpr, progress
      u[0] = sceneW;
      u[1] = sceneH;
      u[2] = dpr;
      u[3] = entry.progress;
      // u[1]: shadowStrength, reflectStrength, lightAngleRad, softBlurPx
      u[4] = m.shadowStrength;
      u[5] = m.reflectStrength;
      u[6] = lightRad;
      u[7] = softBlurPx;
      // u[2]: surfOriginX_px, surfOriginY_px, surfCanvasW_px, surfCanvasH_px
      u[8] = (rect.left - bleed) * dpr;
      u[9] = (rect.top - bleed) * dpr;
      u[10] = pxW;
      u[11] = pxH;
      // u[3..5]: copied straight from WASM linear memory (a, b, m)
      for (let k = 0; k < WASM_STRIDE; k += 1) {
        u[12 + k] = wu[wasmBase + k];
      }
      // u[6]: pointerX_px, pointerY_px, isDark, specStrength
      u[24] = this.pointerX * dpr;
      u[25] = this.pointerY * dpr;
      u[26] = isDarkNum;
      u[27] = m.specStrength;
      // u[7]: baseTintMix, adaptiveContrast, saturationBoost, chromaticScale
      u[28] = m.baseTintMix;
      u[29] = m.adaptiveContrast;
      u[30] = m.saturationBoost;
      u[31] = m.chromaticScale;

      this.backend.renderSurface(u, pxW, pxH);
      entry.ctx2d.clearRect(0, 0, pxW, pxH);
      entry.ctx2d.drawImage(this.backend.outputCanvas, 0, 0, pxW, pxH, 0, 0, pxW, pxH);
      entry.canvas.style.opacity = '1';
    }

    this.lastFrameMs = performance.now() - frameStart;
    if (needsAnotherFrame) {
      this.scheduleRender();
    }
  }

  public dispose(): void {
    if (this.disposed) return;
    this.disposed = true;

    if (this.rafId !== null) {
      window.cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    if (this.resizeTimer !== null) {
      window.clearTimeout(this.resizeTimer);
      this.resizeTimer = null;
    }
    if (this.backdropDebounceTimer !== null) {
      window.clearTimeout(this.backdropDebounceTimer);
      this.backdropDebounceTimer = null;
    }

    for (const obs of this.observers) obs.disconnect();
    this.observers = [];
    for (const fn of this.cleanupFns) fn();
    this.cleanupFns = [];
    for (const s of this.surfaces) destroySurfaceEntry(s);
    this.surfaces = [];

    this.backend?.destroy();
    this.backend = null;
    this.core = null;
  }
}
