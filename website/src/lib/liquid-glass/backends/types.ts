export type GlassBackendName = 'webgpu' | 'webgl2';

export interface ProjectedImageLayer {
  key: string;
  img: HTMLImageElement;
  /** 3x3 inverse homography rows mapping viewport render px (x, y, 1) -> image UV (u, v, w). */
  invRow0: [number, number, number];
  invRow1: [number, number, number];
  invRow2: [number, number, number];
  opacity: number;
  zIndex: number;
  /** Optional circular reveal clip: [cx_uv, cy_uv, r_norm_h, aspect]. */
  clipCircle?: [number, number, number, number];
}

export interface GlassBackend {
  readonly name: GlassBackendName;
  readonly isFallbackAdapter: boolean;
  readonly adapterVendor: string;
  readonly maxTexture: number;
  readonly outputCanvas: HTMLCanvasElement;
  resizeScene(viewportPxW: number, viewportPxH: number): void;
  ensureOutputSize(pxW: number, pxH: number): void;
  setPage(source: HTMLCanvasElement): void;
  setLut(data: Float32Array): void;
  prepareBackdrop(
    sceneW: number,
    sceneH: number,
    scrollY: number,
    docH: number,
    softBlurPx: number,
    heavyBlurPx: number,
    layers: readonly ProjectedImageLayer[],
  ): void;
  renderSurface(uniforms: Float32Array, pxW: number, pxH: number): void;
  destroy(): void;
}
