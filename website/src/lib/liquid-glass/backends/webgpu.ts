import glassWgsl from '../shaders/glass.wgsl?raw';
import type { GlassBackend, ProjectedImageLayer } from './types';

const MAX_PROJECTED_LAYERS = 4;

interface RenderTargets {
  scene: GPUTexture;
  softA: GPUTexture;
  soft: GPUTexture;
  heavyA: GPUTexture;
  heavy: GPUTexture;
}

export async function createWebGPUBackend(onLost: () => void): Promise<GlassBackend> {
  if (!window.isSecureContext || !navigator.gpu) {
    throw new Error('WebGPU unavailable');
  }

  const adapter = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' });
  if (!adapter) {
    throw new Error('No WebGPU adapter');
  }

  const isFallbackAdapter =
    adapter.isFallbackAdapter === true || adapter.info?.isFallbackAdapter === true;
  const adapterVendor = adapter.info?.vendor ?? '';

  const device = await adapter.requestDevice();
  let alive = true;
  void device.lost.then((info) => {
    if (alive && info.reason !== 'destroyed') {
      onLost();
    }
  });

  const format = navigator.gpu.getPreferredCanvasFormat();
  const module = device.createShaderModule({ label: 'clipx-liquid-glass-next', code: glassWgsl });
  const compilation = await module.getCompilationInfo();
  const compileError = compilation.messages.find((m) => m.type === 'error');
  if (compileError) {
    alive = false;
    device.destroy();
    throw new Error(`WGSL ${compileError.lineNum}: ${compileError.message}`);
  }

  const makePipeline = (entryPoint: string, targetFormat: GPUTextureFormat) =>
    device.createRenderPipelineAsync({
      layout: 'auto',
      vertex: { module, entryPoint: 'vs' },
      fragment: { module, entryPoint, targets: [{ format: targetFormat }] },
    });

  const layerPipePromise = device.createRenderPipelineAsync({
    layout: 'auto',
    vertex: { module, entryPoint: 'vs' },
    fragment: {
      module,
      entryPoint: 'fs_layer3d',
      targets: [
        {
          format: 'rgba8unorm',
          blend: {
            color: { srcFactor: 'src-alpha', dstFactor: 'one-minus-src-alpha', operation: 'add' },
            alpha: { srcFactor: 'zero', dstFactor: 'one', operation: 'add' },
          },
        },
      ],
    },
  });

  const [scenePipe, layerPipe, blurPipe, glassPipe] = await Promise.all([
    makePipeline('fs_scene', 'rgba8unorm'),
    layerPipePromise,
    makePipeline('fs_blur', 'rgba8unorm'),
    makePipeline('fs_glass', format),
  ]);

  const outputCanvas = document.createElement('canvas');
  outputCanvas.width = 64;
  outputCanvas.height = 64;
  const ctx = outputCanvas.getContext('webgpu') as unknown as GPUCanvasContext | null;
  if (!ctx) {
    alive = false;
    device.destroy();
    throw new Error('Failed to create WebGPU canvas context');
  }
  ctx.configure({ device, format, alphaMode: 'premultiplied' });

  const smp = device.createSampler({
    magFilter: 'linear',
    minFilter: 'linear',
    addressModeU: 'clamp-to-edge',
    addressModeV: 'clamp-to-edge',
  });

  const sceneBuf = device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
  const layerBufs = Array.from({ length: MAX_PROJECTED_LAYERS }, () =>
    device.createBuffer({ size: 4 * 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST }),
  );
  const blurBufs = [0, 1, 2, 3].map(() =>
    device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST }),
  );
  const glassBuf = device.createBuffer({ size: 8 * 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
  const lutTex = device.createTexture({
    size: [256, 2],
    format: 'rgba32float',
    usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
  });

  const sceneUniformScratch = new Float32Array(4);
  const layerUniformScratch = new Float32Array(16);
  const blurUniformScratch = new Float32Array(4);
  const layerTextures = new Map<string, { tex: GPUTexture; w: number; h: number }>();
  const layerGroups = new Map<string, GPUBindGroup>();

  const ensureLayerTexture = (layer: ProjectedImageLayer): GPUTexture => {
    const img = layer.img;
    const cached = layerTextures.get(layer.key);
    if (cached && cached.w === img.naturalWidth && cached.h === img.naturalHeight) {
      return cached.tex;
    }
    if (cached) {
      cached.tex.destroy();
      for (let slot = 0; slot < MAX_PROJECTED_LAYERS; slot += 1) {
        layerGroups.delete(`${layer.key}:${slot}`);
      }
    }
    const tex = device.createTexture({
      size: [Math.max(1, img.naturalWidth), Math.max(1, img.naturalHeight)],
      format: 'rgba8unorm',
      usage:
        GPUTextureUsage.TEXTURE_BINDING |
        GPUTextureUsage.COPY_DST |
        GPUTextureUsage.RENDER_ATTACHMENT,
    });
    device.queue.copyExternalImageToTexture(
      { source: img, flipY: false },
      { texture: tex },
      [img.naturalWidth, img.naturalHeight],
    );
    layerTextures.set(layer.key, { tex, w: img.naturalWidth, h: img.naturalHeight });
    return tex;
  };

  const getLayerGroup = (layer: ProjectedImageLayer, slot: number): GPUBindGroup => {
    const tex = ensureLayerTexture(layer);
    const cacheKey = `${layer.key}:${slot}`;
    let group = layerGroups.get(cacheKey);
    if (!group) {
      group = makeGroup(layerPipe, layerBufs[slot], tex);
      layerGroups.set(cacheKey, group);
    }
    return group;
  };

  let targets: RenderTargets | null = null;
  let pageTex: GPUTexture | null = null;
  let sceneGroup: GPUBindGroup | null = null;
  let blurGroups: GPUBindGroup[] = [];
  let glassGroup: GPUBindGroup | null = null;

  const makeGroup = (pipe: GPURenderPipeline, buffer: GPUBuffer, ...texs: GPUTexture[]) =>
    device.createBindGroup({
      layout: pipe.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: { buffer } },
        { binding: 1, resource: smp },
        ...texs.map((t, i) => ({ binding: i + 2, resource: t.createView() })),
      ],
    });

  const rebuildBindGroups = (): void => {
    if (!targets || !pageTex) return;
    sceneGroup = makeGroup(scenePipe, sceneBuf, pageTex);
    blurGroups = [
      makeGroup(blurPipe, blurBufs[0], targets.scene),
      makeGroup(blurPipe, blurBufs[1], targets.softA),
      makeGroup(blurPipe, blurBufs[2], targets.soft),
      makeGroup(blurPipe, blurBufs[3], targets.heavyA),
    ];
    glassGroup = makeGroup(glassPipe, glassBuf, targets.scene, targets.soft, targets.heavy, lutTex);
  };

  return {
    name: 'webgpu',
    isFallbackAdapter,
    adapterVendor,
    maxTexture: device.limits.maxTextureDimension2D,
    outputCanvas,

    resizeScene(viewportPxW: number, viewportPxH: number): void {
      const w = Math.max(1, Math.round(viewportPxW));
      const h = Math.max(1, Math.round(viewportPxH));
      if (targets && targets.scene.width === w && targets.scene.height === h) {
        return;
      }
      if (targets) {
        targets.scene.destroy();
        targets.softA.destroy();
        targets.soft.destroy();
        targets.heavyA.destroy();
        targets.heavy.destroy();
      }
      const make = (div: number) =>
        device.createTexture({
          size: [Math.max(1, Math.ceil(w / div)), Math.max(1, Math.ceil(h / div))],
          format: 'rgba8unorm',
          usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING,
        });
      targets = { scene: make(1), softA: make(2), soft: make(2), heavyA: make(4), heavy: make(4) };
      rebuildBindGroups();
    },

    ensureOutputSize(pxW: number, pxH: number): void {
      if (outputCanvas.width < pxW || outputCanvas.height < pxH) {
        outputCanvas.width = Math.max(outputCanvas.width, pxW);
        outputCanvas.height = Math.max(outputCanvas.height, pxH);
      }
    },

    setPage(source: HTMLCanvasElement): void {
      if (!pageTex || pageTex.width !== source.width || pageTex.height !== source.height) {
        pageTex?.destroy();
        pageTex = device.createTexture({
          size: [Math.max(1, source.width), Math.max(1, source.height)],
          format: 'rgba8unorm',
          usage:
            GPUTextureUsage.TEXTURE_BINDING |
            GPUTextureUsage.COPY_DST |
            GPUTextureUsage.RENDER_ATTACHMENT,
        });
        rebuildBindGroups();
      }
      device.queue.copyExternalImageToTexture(
        { source, flipY: false },
        { texture: pageTex },
        [source.width, source.height],
      );
    },

    setLut(data: Float32Array): void {
      device.queue.writeTexture({ texture: lutTex }, data, { bytesPerRow: 256 * 16 }, [256, 2]);
    },

    prepareBackdrop(sceneW, sceneH, scrollY, docH, softBlurPx, heavyBlurPx, layers): void {
      if (!targets || !sceneGroup || blurGroups.length < 4) return;
      sceneUniformScratch[0] = sceneW;
      sceneUniformScratch[1] = sceneH;
      sceneUniformScratch[2] = scrollY;
      sceneUniformScratch[3] = docH;
      device.queue.writeBuffer(sceneBuf, 0, sceneUniformScratch);

      const activeLayers = layers.slice(0, MAX_PROJECTED_LAYERS);
      const activeGroups: GPUBindGroup[] = [];
      for (let i = 0; i < activeLayers.length; i += 1) {
        const layer = activeLayers[i];
        layerUniformScratch[0] = layer.invRow0[0];
        layerUniformScratch[1] = layer.invRow0[1];
        layerUniformScratch[2] = layer.invRow0[2];
        layerUniformScratch[3] = layer.opacity;
        layerUniformScratch[4] = layer.invRow1[0];
        layerUniformScratch[5] = layer.invRow1[1];
        layerUniformScratch[6] = layer.invRow1[2];
        layerUniformScratch[7] = 0;
        layerUniformScratch[8] = layer.invRow2[0];
        layerUniformScratch[9] = layer.invRow2[1];
        layerUniformScratch[10] = layer.invRow2[2];
        layerUniformScratch[11] = 0;
        if (layer.clipCircle) {
          layerUniformScratch[12] = layer.clipCircle[0];
          layerUniformScratch[13] = layer.clipCircle[1];
          layerUniformScratch[14] = layer.clipCircle[2];
          layerUniformScratch[15] = layer.clipCircle[3];
        } else {
          layerUniformScratch[12] = 0;
          layerUniformScratch[13] = 0;
          layerUniformScratch[14] = -1;
          layerUniformScratch[15] = 1;
        }
        device.queue.writeBuffer(layerBufs[i], 0, layerUniformScratch);
        activeGroups.push(getLayerGroup(layer, i));
      }

      const dsts = [targets.softA, targets.soft, targets.heavyA, targets.heavy];
      const steps: Array<[number, number]> = [
        [softBlurPx, 0],
        [0, softBlurPx],
        [heavyBlurPx, 0],
        [0, heavyBlurPx],
      ];
      for (let i = 0; i < 4; i += 1) {
        blurUniformScratch[0] = steps[i][0] / Math.max(sceneW, 1);
        blurUniformScratch[1] = steps[i][1] / Math.max(sceneH, 1);
        blurUniformScratch[2] = dsts[i].width;
        blurUniformScratch[3] = dsts[i].height;
        device.queue.writeBuffer(blurBufs[i], 0, blurUniformScratch);
      }

      const enc = device.createCommandEncoder();
      const runPass = (tex: GPUTexture, pipe: GPURenderPipeline, bg: GPUBindGroup, loadOp: GPULoadOp = 'clear') => {
        const p = enc.beginRenderPass({
          colorAttachments: [{ view: tex.createView(), loadOp, storeOp: 'store' }],
        });
        p.setPipeline(pipe);
        p.setBindGroup(0, bg);
        p.draw(3);
        p.end();
      };

      runPass(targets.scene, scenePipe, sceneGroup, 'clear');
      for (const bg of activeGroups) {
        runPass(targets.scene, layerPipe, bg, 'load');
      }
      for (let i = 0; i < 4; i += 1) {
        runPass(dsts[i], blurPipe, blurGroups[i], 'clear');
      }
      device.queue.submit([enc.finish()]);
    },

    renderSurface(uniforms: Float32Array, pxW: number, pxH: number): void {
      if (!glassGroup) return;
      device.queue.writeBuffer(glassBuf, 0, uniforms);
      const enc = device.createCommandEncoder();
      const pass = enc.beginRenderPass({
        colorAttachments: [
          {
            view: ctx.getCurrentTexture().createView(),
            clearValue: { r: 0, g: 0, b: 0, a: 0 },
            loadOp: 'clear',
            storeOp: 'store',
          },
        ],
      });
      pass.setPipeline(glassPipe);
      pass.setBindGroup(0, glassGroup);
      pass.setViewport(0, 0, pxW, pxH, 0, 1);
      pass.draw(3);
      pass.end();
      device.queue.submit([enc.finish()]);
    },

    destroy(): void {
      alive = false;
      if (targets) {
        targets.scene.destroy();
        targets.softA.destroy();
        targets.soft.destroy();
        targets.heavyA.destroy();
        targets.heavy.destroy();
        targets = null;
      }
      for (const entry of layerTextures.values()) entry.tex.destroy();
      layerTextures.clear();
      layerGroups.clear();
      pageTex?.destroy();
      pageTex = null;
      lutTex.destroy();
      sceneBuf.destroy();
      for (const b of layerBufs) b.destroy();
      glassBuf.destroy();
      for (const b of blurBufs) b.destroy();
      ctx.unconfigure();
      device.destroy();
    },
  };
}
