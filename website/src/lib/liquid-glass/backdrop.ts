import type { ProjectedImageLayer } from './backends/types';
import { GLASS_ENGINE_LIMITS } from './config';

export interface BackdropSnapshot {
  canvas: HTMLCanvasElement;
  docWidth: number;
  docHeight: number;
  scale: number;
  version: number;
}

function isTransparent(color: string): boolean {
  if (!color || color === 'transparent' || color === 'rgba(0, 0, 0, 0)') return true;
  const match = color.match(/rgba\(\s*\d+\s*,\s*\d+\s*,\s*\d+\s*,\s*([\d.]+)\s*\)/);
  return match ? Number(match[1]) <= 0.01 : false;
}

function isCanvasSafeImage(img: HTMLImageElement): boolean {
  const src = img.currentSrc || img.src;
  if (!src) return false;
  if (src.startsWith('data:') || src.startsWith('blob:')) return true;
  try {
    const resolved = new URL(src, window.location.href);
    if (resolved.origin === window.location.origin) return true;
  } catch {
    return false;
  }
  return img.crossOrigin === 'anonymous' || img.crossOrigin === 'use-credentials';
}

function isHiddenByStyle(el: Element): boolean {
  const htmlEl = el as HTMLElement;
  if (htmlEl.hidden) return true;
  const cs = window.getComputedStyle(el);
  return cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) <= 0.02;
}

function traceRoundedRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
): void {
  const clamped = Math.max(0, Math.min(r, w * 0.5, h * 0.5));
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, clamped);
}

function parseRadius(cs: CSSStyleDeclaration): number {
  const raw = parseFloat(cs.borderTopLeftRadius || '0');
  return Number.isFinite(raw) ? raw : 0;
}

function parseBorderWidth(raw: string): number {
  const v = parseFloat(raw || '0');
  return Number.isFinite(v) && v > 0 ? v : 0;
}

/**
 * Mirrors known live DOM layers (background, cards, buttons, dividers, real preview*.png captures,
 * and exact JetBrains Mono text line boxes) into a high-sharpness offscreen Canvas2D plus a
 * 64-px luminance sampler inspired by the reference `vidro-liquido/web/page.js`.
 *
 * Captured strictly on dirty events (load, resize, theme/preview change, release hydration) —
 * never re-rasterized on scroll frames.
 */
function parseOriginPx(raw: string): [number, number, number] {
  const parts = raw.trim().split(/\s+/);
  const ox = parseFloat(parts[0] || '0');
  const oy = parseFloat(parts[1] || '0');
  const oz = parseFloat(parts[2] || '0');
  return [
    Number.isFinite(ox) ? ox : 0,
    Number.isFinite(oy) ? oy : 0,
    Number.isFinite(oz) ? oz : 0,
  ];
}

function getLayoutDocPos(el: HTMLElement): { x: number; y: number } {
  let x = 0;
  let y = 0;
  let cur: HTMLElement | null = el;
  while (cur) {
    x += cur.offsetLeft;
    y += cur.offsetTop;
    const parent = cur.offsetParent as HTMLElement | null;
    if (!parent) break;
    x += parent.clientLeft - parent.scrollLeft;
    y += parent.clientTop - parent.scrollTop;
    cur = parent;
  }
  return { x, y };
}

function has3DProjectedContext(el: Element, stopAt: Element): boolean {
  let cur: Element | null = el;
  while (cur && cur !== stopAt) {
    const cs = window.getComputedStyle(cur);
    if (
      cs.perspective !== 'none' ||
      cs.transformStyle === 'preserve-3d' ||
      cs.transform.startsWith('matrix3d(')
    ) {
      return true;
    }
    cur = cur.parentElement;
  }
  return false;
}

function invert3x3Homography(
  m: DOMMatrix,
): { r0: [number, number, number]; r1: [number, number, number]; r2: [number, number, number] } | null {
  // Planar z=0 projection: H = [[m11, m21, m41], [m12, m22, m42], [m14, m24, m44]]
  const h00 = m.m11;
  const h01 = m.m21;
  const h02 = m.m41;
  const h10 = m.m12;
  const h11 = m.m22;
  const h12 = m.m42;
  const h20 = m.m14;
  const h21 = m.m24;
  const h22 = m.m44;

  const c00 = h11 * h22 - h12 * h21;
  const c01 = -(h10 * h22 - h12 * h20);
  const c02 = h10 * h21 - h11 * h20;
  const det = h00 * c00 + h01 * c01 + h02 * c02;
  if (!Number.isFinite(det) || Math.abs(det) < 1e-8) return null;

  const c10 = -(h01 * h22 - h02 * h21);
  const c11 = h00 * h22 - h02 * h20;
  const c12 = -(h00 * h21 - h01 * h20);
  const c20 = h01 * h12 - h02 * h11;
  const c21 = -(h00 * h12 - h02 * h10);
  const c22 = h00 * h11 - h01 * h10;
  const inv = 1 / det;

  return {
    r0: [c00 * inv, c10 * inv, c20 * inv],
    r1: [c01 * inv, c11 * inv, c21 * inv],
    r2: [c02 * inv, c12 * inv, c22 * inv],
  };
}

/**
 * Computes exact 3x3 inverse homographies for visible <img> layers sitting inside CSS 3D
 * perspective/preserve-3d subtrees so WebGPU/WebGL 2 composite them directly into the scene
 * texture with true perspective foreshortening and zero Canvas2D re-rasterization on hover.
 */
export function collectProjected3DLayers(dpr: number): ProjectedImageLayer[] {
  const main = document.querySelector('main');
  if (!main) return [];

  const layers: ProjectedImageLayer[] = [];
  const imgs = main.querySelectorAll<HTMLImageElement>('img');

  for (const img of Array.from(imgs)) {
    if (!img.complete || img.naturalWidth === 0 || img.hidden) continue;
    if (!isCanvasSafeImage(img)) continue;
    if (!has3DProjectedContext(img, main)) continue;

    // Build ancestor chain from outermost element inside <main> down to <img>.
    const chain: HTMLElement[] = [];
    let cur: HTMLElement | null = img;
    while (cur && cur !== main) {
      chain.unshift(cur);
      cur = cur.parentElement;
    }

    // Find topmost element contributing perspective or transform so we start from exact rect.
    let startIdx = chain.length - 1;
    let opacity = 1;
    let hidden = false;
    for (let i = 0; i < chain.length; i += 1) {
      const cs = window.getComputedStyle(chain[i]);
      if (cs.display === 'none' || cs.visibility === 'hidden') {
        hidden = true;
        break;
      }
      opacity *= Number(cs.opacity);
      if (
        startIdx === chain.length - 1 &&
        (cs.perspective !== 'none' || cs.transform !== 'none')
      ) {
        startIdx = i;
      }
    }
    if (hidden || opacity <= 0.01) continue;

    const topEl = chain[startIdx];
    const topCs = window.getComputedStyle(topEl);
    let topX: number;
    let topY: number;
    if (topCs.transform === 'none') {
      const rect = topEl.getBoundingClientRect();
      topX = rect.left;
      topY = rect.top;
    } else {
      const docPos = getLayoutDocPos(topEl);
      topX = docPos.x - window.scrollX;
      topY = docPos.y - window.scrollY;
    }

    let mat = new DOMMatrix().translate(topX, topY);
    for (let i = startIdx; i < chain.length; i += 1) {
      const el = chain[i];
      if (i > startIdx) {
        const parent = chain[i - 1];
        if (el.offsetParent === parent) {
          mat = mat.translate(
            el.offsetLeft + parent.clientLeft - parent.scrollLeft,
            el.offsetTop + parent.clientTop - parent.scrollTop,
          );
        } else {
          const ep = getLayoutDocPos(el);
          const pp = getLayoutDocPos(parent);
          mat = mat.translate(ep.x - pp.x, ep.y - pp.y);
        }
      }

      const cs = window.getComputedStyle(el);
      if (cs.transform !== 'none') {
        const [ox, oy, oz] = parseOriginPx(cs.transformOrigin);
        mat = mat
          .translate(ox, oy, oz)
          .multiply(new DOMMatrix(cs.transform))
          .translate(-ox, -oy, -oz);
      }

      if (i < chain.length - 1 && cs.perspective !== 'none') {
        const pDist = parseFloat(cs.perspective);
        if (Number.isFinite(pDist) && pDist > 0) {
          const [px, py] = parseOriginPx(cs.perspectiveOrigin);
          const pMat = new DOMMatrix();
          pMat.m34 = -1 / pDist;
          mat = mat.translate(px, py).multiply(pMat).translate(-px, -py);
        }
      }
    }

    const w = img.offsetWidth;
    const h = img.offsetHeight;
    if (w < 1 || h < 1) continue;

    // Map normalized UV (0..1, 0..1) -> local px (0..w, 0..h) -> viewport render px (* dpr).
    mat = new DOMMatrix().scale(dpr, dpr, 1).multiply(mat).scale(w, h, 1);
    const inv = invert3x3Homography(mat);
    if (!inv) continue;

    const imgCs = window.getComputedStyle(img);
    const zParsed = parseInt(imgCs.zIndex, 10);
    const zIndex = Number.isFinite(zParsed) ? zParsed : 0;

    let clipCircle: [number, number, number, number] | undefined;
    const clipRaw = imgCs.clipPath;
    if (clipRaw && clipRaw.startsWith('circle(')) {
      const m = clipRaw.match(/circle\(\s*([\d.]+)px\s+at\s+([\d.]+)px\s+([\d.]+)px\s*\)/);
      if (m) {
        clipCircle = [Number(m[2]) / w, Number(m[3]) / h, Number(m[1]) / h, w / h];
      }
    }

    layers.push({
      key: img.currentSrc || img.src,
      img,
      invRow0: inv.r0,
      invRow1: inv.r1,
      invRow2: inv.r2,
      opacity: Math.min(1, Math.max(0, opacity)),
      zIndex,
      clipCircle,
    });
  }

  layers.sort((a, b) => a.zIndex - b.zIndex);
  return layers;
}

export class BackdropMirror {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D | null;
  private miniCanvas: HTMLCanvasElement;
  private miniCtx: CanvasRenderingContext2D | null;
  private miniData: Uint8ClampedArray | null = null;
  private miniW = 64;
  private miniH = 64;
  private docWidth = 1;
  private docHeight = 1;
  private scale = 1;
  private version = 0;

  constructor() {
    this.canvas = document.createElement('canvas');
    this.ctx = this.canvas.getContext('2d', { alpha: false });
    this.miniCanvas = document.createElement('canvas');
    this.miniCanvas.width = this.miniW;
    this.miniCanvas.height = this.miniH;
    this.miniCtx = this.miniCanvas.getContext('2d', { willReadFrequently: true });
  }

  public getSnapshot(): BackdropSnapshot {
    return {
      canvas: this.canvas,
      docWidth: this.docWidth,
      docHeight: this.docHeight,
      scale: this.scale,
      version: this.version,
    };
  }

  /** Samples average perceived luminance (0..1) behind a document-space rectangle. */
  public luma(x: number, y: number, rw: number, rh: number): number {
    const px = this.miniData;
    if (!px || this.docWidth <= 0 || this.docHeight <= 0) return 0.5;
    const at = (v: number, max: number, n: number) =>
      Math.min(n - 1, Math.max(0, Math.floor((v / max) * n)));
    const x0 = at(x, this.docWidth, this.miniW);
    const x1 = at(x + rw, this.docWidth, this.miniW);
    const y0 = at(y, this.docHeight, this.miniH);
    const y1 = at(y + rh, this.docHeight, this.miniH);
    let sum = 0;
    let count = 0;
    for (let j = y0; j <= y1; j += 1) {
      for (let i = x0; i <= x1; i += 1) {
        const o = (j * this.miniW + i) * 4;
        sum += (px[o] * 0.2126 + px[o + 1] * 0.7152 + px[o + 2] * 0.0722) / 255;
        count += 1;
      }
    }
    return count > 0 ? sum / count : 0.5;
  }

  public capture(maxTexture: number, targetDpr: number): BackdropSnapshot {
    const ctx = this.ctx;
    if (!ctx) return this.getSnapshot();

    const docW = Math.max(document.documentElement.clientWidth, document.documentElement.scrollWidth, 1);
    const docH = Math.max(document.documentElement.scrollHeight, window.innerHeight, 1);

    const scale = Math.min(
      targetDpr,
      GLASS_ENGINE_LIMITS.backdropMaxWidth / docW,
      GLASS_ENGINE_LIMITS.backdropMaxHeight / docH,
      maxTexture / docW,
      maxTexture / docH,
    );
    const clampedScale = Math.max(0.35, scale);

    const targetW = Math.max(1, Math.round(docW * clampedScale));
    const targetH = Math.max(1, Math.round(docH * clampedScale));

    if (this.canvas.width !== targetW || this.canvas.height !== targetH) {
      this.canvas.width = targetW;
      this.canvas.height = targetH;
    }

    this.docWidth = docW;
    this.docHeight = docH;
    this.scale = clampedScale;

    ctx.save();
    ctx.imageSmoothingQuality = 'high';
    ctx.setTransform(clampedScale, 0, 0, clampedScale, 0, 0);

    const bodyBg = window.getComputedStyle(document.body).backgroundColor;
    ctx.fillStyle = isTransparent(bodyBg) ? '#f9fafd' : bodyBg;
    ctx.fillRect(0, 0, docW, docH);

    const roots = [document.querySelector('main'), document.querySelector('footer')].filter(
      (el): el is HTMLElement => el !== null,
    );

    const scrollX = window.scrollX;
    const scrollY = window.scrollY;
    for (const root of roots) {
      this.paintSubtree(ctx, root, scrollX, scrollY);
    }
    ctx.restore();

    // Update 64-px luminance map for hysteresis contrast adaptation.
    const nextMiniH = Math.max(64, Math.min(256, Math.round(64 * (docH / docW))));
    if (this.miniCanvas.height !== nextMiniH) {
      this.miniH = nextMiniH;
      this.miniCanvas.height = nextMiniH;
    }
    if (this.miniCtx) {
      this.miniCtx.imageSmoothingQuality = 'high';
      this.miniCtx.drawImage(this.canvas, 0, 0, this.miniW, this.miniH);
      // Include active 3D preview images in the coarse luminance map for ink-polarity hysteresis.
      const sx = this.miniW / docW;
      const sy = this.miniH / docH;
      const main = document.querySelector('main');
      if (main) {
        for (const img of Array.from(main.querySelectorAll<HTMLImageElement>('img'))) {
          if (
            !img.complete ||
            img.naturalWidth === 0 ||
            !isCanvasSafeImage(img) ||
            !has3DProjectedContext(img, main)
          ) {
            continue;
          }
          const op = Number(window.getComputedStyle(img).opacity);
          if (op <= 0.1) continue;
          const r = img.getBoundingClientRect();
          this.miniCtx.save();
          this.miniCtx.globalAlpha = op;
          this.miniCtx.drawImage(
            img,
            (r.left + scrollX) * sx,
            (r.top + scrollY) * sy,
            r.width * sx,
            r.height * sy,
          );
          this.miniCtx.restore();
        }
      }
      try {
        this.miniData = this.miniCtx.getImageData(0, 0, this.miniW, this.miniH).data;
      } catch {
        this.miniData = null;
      }
    }

    this.version += 1;
    return this.getSnapshot();
  }

  private paintSubtree(
    ctx: CanvasRenderingContext2D,
    root: HTMLElement,
    scrollX: number,
    scrollY: number,
  ): void {
    const paintElement = (el: Element): void => {
      if (el.hasAttribute('data-lg-surface') || el.classList.contains('lg-surface-canvas')) {
        return;
      }
      if (el.classList.contains('tw-live') || el.classList.contains('preview-shadow-plane')) {
        return;
      }
      if (el.getAttribute('aria-hidden') === 'true' && el.tagName !== 'IMG') {
        const isVisualDecor =
          el.classList.contains('version-dot') ||
          el.classList.contains('hero-meta-sep') ||
          el.classList.contains('feature-row-icon') ||
          el.classList.contains('tech-rust-badge') ||
          el.classList.contains('tech-item-icon') ||
          el.classList.contains('lang-dot');
        if (!isVisualDecor) return;
      }
      if (isHiddenByStyle(el)) return;

      const cs = window.getComputedStyle(el);
      const rect = el.getBoundingClientRect();
      const x = rect.left + scrollX;
      const y = rect.top + scrollY;
      const w = rect.width;
      const h = rect.height;

      if (w >= 0.5 && h >= 0.5) {
        if (el.tagName === 'IMG') {
          // 3D-projected images are composited directly on the GPU via inverse homography
          // inside the scene pass so perspective tilt & animations stay mathematically exact.
          if (has3DProjectedContext(el, root)) {
            return;
          }
          const img = el as HTMLImageElement;
          if (
            img.complete &&
            img.naturalWidth > 0 &&
            Number(cs.opacity) > 0.05 &&
            isCanvasSafeImage(img)
          ) {
            ctx.save();
            ctx.globalAlpha = Number(cs.opacity);
            const radius = parseRadius(cs);
            if (radius > 0) {
              traceRoundedRect(ctx, x, y, w, h, radius);
              ctx.clip();
            }
            ctx.drawImage(img, x, y, w, h);
            ctx.restore();
          }
          return;
        }

        if (!isTransparent(cs.backgroundColor)) {
          const radius = parseRadius(cs);
          ctx.fillStyle = cs.backgroundColor;
          if (radius > 0) {
            traceRoundedRect(ctx, x, y, w, h, radius);
            ctx.fill();
          } else {
            ctx.fillRect(x, y, w, h);
          }
        }

        const bt = parseBorderWidth(cs.borderTopWidth);
        const bb = parseBorderWidth(cs.borderBottomWidth);
        const bl = parseBorderWidth(cs.borderLeftWidth);
        const br = parseBorderWidth(cs.borderRightWidth);
        const allEqual = bt > 0 && bt === bb && bt === bl && bt === br && !isTransparent(cs.borderTopColor);

        if (allEqual) {
          const radius = parseRadius(cs);
          ctx.strokeStyle = cs.borderTopColor;
          ctx.lineWidth = bt;
          if (radius > 0) {
            traceRoundedRect(
              ctx,
              x + bt * 0.5,
              y + bt * 0.5,
              Math.max(0, w - bt),
              Math.max(0, h - bt),
              Math.max(0, radius - bt * 0.5),
            );
            ctx.stroke();
          } else {
            ctx.strokeRect(x + bt * 0.5, y + bt * 0.5, Math.max(0, w - bt), Math.max(0, h - bt));
          }
        } else {
          if (bt > 0 && !isTransparent(cs.borderTopColor)) {
            ctx.fillStyle = cs.borderTopColor;
            ctx.fillRect(x, y, w, bt);
          }
          if (bb > 0 && !isTransparent(cs.borderBottomColor)) {
            ctx.fillStyle = cs.borderBottomColor;
            ctx.fillRect(x, y + h - bb, w, bb);
          }
          if (bl > 0 && !isTransparent(cs.borderLeftColor)) {
            ctx.fillStyle = cs.borderLeftColor;
            ctx.fillRect(x, y, bl, h);
          }
          if (br > 0 && !isTransparent(cs.borderRightColor)) {
            ctx.fillStyle = cs.borderRightColor;
            ctx.fillRect(x + w - br, y, br, h);
          }
        }
      }

      if (el.tagName.toLowerCase() === 'svg') {
        return;
      }

      for (const child of Array.from(el.childNodes)) {
        if (child.nodeType === Node.ELEMENT_NODE) {
          paintElement(child as Element);
        } else if (child.nodeType === Node.TEXT_NODE) {
          this.paintTextNode(ctx, child as Text, el, scrollX, scrollY);
        }
      }
    };

    paintElement(root);
  }

  private paintTextNode(
    ctx: CanvasRenderingContext2D,
    node: Text,
    parent: Element,
    scrollX: number,
    scrollY: number,
  ): void {
    const raw = node.nodeValue;
    if (!raw || !raw.trim() || parent.classList.contains('sr-only')) return;

    const cs = window.getComputedStyle(parent);
    if (isTransparent(cs.color) || Number(cs.opacity) <= 0.05) return;

    const range = document.createRange();
    range.selectNodeContents(node);
    const rects = range.getClientRects();
    if (rects.length === 0) return;

    const fontSize = parseFloat(cs.fontSize || '16');
    if (!Number.isFinite(fontSize) || fontSize <= 0) return;

    ctx.fillStyle = cs.color;
    ctx.font = `${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
    ctx.textBaseline = 'alphabetic';

    if (rects.length === 1) {
      const r = rects[0];
      ctx.fillText(raw.trim().replace(/\s+/g, ' '), r.left + scrollX, r.top + scrollY + fontSize * 0.84);
      return;
    }

    const words = raw.trim().split(/\s+/);
    let wordIdx = 0;
    for (let i = 0; i < rects.length && wordIdx < words.length; i += 1) {
      const r = rects[i];
      if (r.width < 1 || r.height < 1) continue;
      let line = words[wordIdx++];
      while (wordIdx < words.length) {
        const candidate = `${line} ${words[wordIdx]}`;
        if (ctx.measureText(candidate).width <= r.width + 6) {
          line = candidate;
          wordIdx += 1;
        } else {
          break;
        }
      }
      ctx.fillText(line, r.left + scrollX, r.top + scrollY + fontSize * 0.84);
    }
  }
}
