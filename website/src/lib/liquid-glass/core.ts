import { withBase } from '../site';

export interface GlassCoreExports {
  memory: WebAssembly.Memory;
  uniforms_ptr(): number;
  uniforms_len(): number;
  lut_ptr(): number;
  lut_len(): number;
  max_shapes(): number;
  set_optics(ior: number, dispersion: number, thickness: number, gap: number): void;
  set_world(count: number, bezel: number, calm: number): void;
  set_size(index: number, width: number, height: number, radius: number): void;
  set_material(index: number, frost: number, bezel: number, power: number, stretch: number): void;
  set_target(index: number, x: number, y: number): void;
  set_scale(index: number, scale: number): void;
  set_tint(index: number, tint: number): void;
  snap(index: number): void;
  pos_x(index: number): number;
  pos_y(index: number): number;
  step(dt: number, dpr: number): number;
}

export interface LoadedGlassCore {
  exports: GlassCoreExports;
  uniforms: Float32Array;
  lut: Float32Array;
  wasmBytes: number;
  maxShapes: number;
}

export async function loadGlassCore(): Promise<LoadedGlassCore> {
  const url = withBase('/wasm/liquid_glass.wasm');
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`Failed to fetch WASM core (${response.status})`);
  }

  const bytes = await response.arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes);
  const exports = instance.exports as unknown as GlassCoreExports;

  // Zero-copy views directly over Rust linear memory.
  const uniforms = new Float32Array(
    exports.memory.buffer,
    exports.uniforms_ptr(),
    exports.uniforms_len(),
  );
  const lut = new Float32Array(
    exports.memory.buffer,
    exports.lut_ptr(),
    exports.lut_len(),
  );

  return {
    exports,
    uniforms,
    lut,
    wasmBytes: bytes.byteLength,
    maxShapes: exports.max_shapes(),
  };
}
