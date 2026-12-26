import type { GlassBackendName } from './backends/types';

export function activateGpuMode(
  backend: GlassBackendName,
  quality: 'high' | 'low',
  wasmReady: boolean,
  wasmBytes: number,
  vendor: string,
): void {
  const root = document.documentElement;
  root.dataset.lgMode = backend;
  root.dataset.lgBackend = backend;
  root.dataset.lgQuality = quality;
  root.dataset.lgWasm = wasmReady ? 'ready' : 'unavailable';
  root.dataset.lgWasmBytes = String(wasmBytes);
  if (vendor) root.dataset.lgVendor = vendor;
  delete root.dataset.lgReason;
  root.classList.remove('lg-fallback');
  root.classList.add('lg-gpu');
  root.classList.toggle('lg-webgpu', backend === 'webgpu');
  root.classList.toggle('lg-webgl2', backend === 'webgl2');
}

export function activateCssFallback(reason?: string): void {
  const root = document.documentElement;
  root.dataset.lgMode = 'fallback';
  root.dataset.lgBackend = 'css';
  delete root.dataset.lgQuality;
  if (reason) root.dataset.lgReason = reason;
  else delete root.dataset.lgReason;
  root.classList.remove('lg-gpu', 'lg-webgpu', 'lg-webgl2');
  root.classList.add('lg-fallback');
}
