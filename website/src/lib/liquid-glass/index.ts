import { activateCssFallback } from './fallback';
import { LiquidGlassRenderer } from './renderer';

let instance: LiquidGlassRenderer | null = null;

function bootLiquidGlass(): void {
  if (instance) return;
  const renderer = new LiquidGlassRenderer();
  instance = renderer;
  void renderer.init().catch(() => {
    activateCssFallback('boot-error');
  });
}

// Defer WASM fetch + GPU init so first paint and entrance animations stay completely unblocked.
if (typeof window.requestIdleCallback === 'function') {
  window.requestIdleCallback(bootLiquidGlass, { timeout: 600 });
} else {
  window.setTimeout(bootLiquidGlass, 120);
}
