import glassGlslRaw from '../shaders/glass.glsl?raw';
import type { GlassBackend, ProjectedImageLayer } from './types';

function splitGlslSections(raw: string): Record<string, string> {
  const sections: Record<string, string> = {};
  const parts = raw.split(/\/\/ === (\w+) ===\s*\n/);
  for (let i = 1; i < parts.length; i += 2) {
    sections[parts[i]] = parts[i + 1].trim();
  }
  return sections;
}

interface GlTarget {
  tex: WebGLTexture;
  fb: WebGLFramebuffer;
  w: number;
  h: number;
}

interface GlProgram {
  program: WebGLProgram;
  loc(name: string): WebGLUniformLocation | null;
}

export async function createWebGL2Backend(onLost: () => void): Promise<GlassBackend> {
  const outputCanvas = document.createElement('canvas');
  outputCanvas.width = 64;
  outputCanvas.height = 64;

  const gl = outputCanvas.getContext('webgl2', {
    alpha: true,
    premultipliedAlpha: true,
    antialias: false,
    powerPreference: 'default',
  });
  if (!gl) {
    throw new Error('WebGL2 unavailable');
  }

  const onContextLost = (ev: Event) => {
    ev.preventDefault();
    onLost();
  };
  outputCanvas.addEventListener('webglcontextlost', onContextLost);

  const debugExt = gl.getExtension('WEBGL_debug_renderer_info');
  const rendererStr = debugExt ? String(gl.getParameter(debugExt.UNMASKED_RENDERER_WEBGL) ?? '') : '';
  const isFallbackAdapter = /swiftshader|llvmpipe|software/i.test(rendererStr);

  const sections = splitGlslSections(glassGlslRaw);
  const compileProgram = (fragSrc: string): GlProgram => {
    const program = gl.createProgram();
    if (!program) throw new Error('Failed to create WebGL2 program');
    const shaders: WebGLShader[] = [];
    for (const [type, src] of [
      [gl.VERTEX_SHADER, sections.VERT],
      [gl.FRAGMENT_SHADER, fragSrc],
    ] as const) {
      const shader = gl.createShader(type);
      if (!shader) throw new Error('Failed to create WebGL2 shader');
      gl.shaderSource(shader, src);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
        const log = gl.getShaderInfoLog(shader) ?? 'Shader compile error';
        gl.deleteShader(shader);
        gl.deleteProgram(program);
        throw new Error(log);
      }
      gl.attachShader(program, shader);
      shaders.push(shader);
    }
    gl.linkProgram(program);
    for (const s of shaders) gl.deleteShader(s);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      const log = gl.getProgramInfoLog(program) ?? 'Program link error';
      gl.deleteProgram(program);
      throw new Error(log);
    }
    const cache = new Map<string, WebGLUniformLocation | null>();
    return {
      program,
      loc(name: string) {
        if (!cache.has(name)) {
          cache.set(name, gl.getUniformLocation(program, name));
        }
        return cache.get(name) ?? null;
      },
    };
  };

  const sceneProg = compileProgram(sections.SCENE);
  const layerProg = compileProgram(sections.LAYER3D);
  const blurProg = compileProgram(sections.BLUR);
  const glassProg = compileProgram(sections.GLASS);

  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);

  const makeTexture = (filter: number): WebGLTexture => {
    const tex = gl.createTexture();
    if (!tex) throw new Error('Failed to create WebGL2 texture');
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return tex;
  };

  const makeTarget = (): GlTarget => {
    const fb = gl.createFramebuffer();
    if (!fb) throw new Error('Failed to create WebGL2 framebuffer');
    return { tex: makeTexture(gl.LINEAR), fb, w: 0, h: 0 };
  };

  const resizeTarget = (t: GlTarget, w: number, h: number): void => {
    t.w = w;
    t.h = h;
    gl.bindTexture(gl.TEXTURE_2D, t.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.bindFramebuffer(gl.FRAMEBUFFER, t.fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t.tex, 0);
  };

  const targets = {
    scene: makeTarget(),
    softA: makeTarget(),
    soft: makeTarget(),
    heavyA: makeTarget(),
    heavy: makeTarget(),
  };
  const pageTex = makeTexture(gl.LINEAR);
  const lutTex = makeTexture(gl.NEAREST);
  const layerTextures = new Map<string, { tex: WebGLTexture; w: number; h: number }>();
  const layerUniformScratch = new Float32Array(16);
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);

  const ensureLayerTexture = (layer: ProjectedImageLayer): WebGLTexture => {
    const img = layer.img;
    const cached = layerTextures.get(layer.key);
    if (cached && cached.w === img.naturalWidth && cached.h === img.naturalHeight) {
      return cached.tex;
    }
    const tex = cached ? cached.tex : makeTexture(gl.LINEAR);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, img);
    layerTextures.set(layer.key, { tex, w: img.naturalWidth, h: img.naturalHeight });
    return tex;
  };

  const bindTex = (prog: GlProgram, name: string, tex: WebGLTexture, unit: number): void => {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.uniform1i(prog.loc(name), unit);
  };

  const drawTarget = (t: GlTarget): void => {
    gl.bindFramebuffer(gl.FRAMEBUFFER, t.fb);
    gl.viewport(0, 0, t.w, t.h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };

  return {
    name: 'webgl2',
    isFallbackAdapter,
    adapterVendor: rendererStr,
    maxTexture: Number(gl.getParameter(gl.MAX_TEXTURE_SIZE) || 4096),
    outputCanvas,

    resizeScene(viewportPxW: number, viewportPxH: number): void {
      const w = Math.max(1, Math.round(viewportPxW));
      const h = Math.max(1, Math.round(viewportPxH));
      if (targets.scene.w === w && targets.scene.h === h) return;
      const hw = Math.max(1, Math.ceil(w / 2));
      const hh = Math.max(1, Math.ceil(h / 2));
      const qw = Math.max(1, Math.ceil(w / 4));
      const qh = Math.max(1, Math.ceil(h / 4));
      resizeTarget(targets.scene, w, h);
      resizeTarget(targets.softA, hw, hh);
      resizeTarget(targets.soft, hw, hh);
      resizeTarget(targets.heavyA, qw, qh);
      resizeTarget(targets.heavy, qw, qh);
    },

    ensureOutputSize(pxW: number, pxH: number): void {
      if (outputCanvas.width < pxW || outputCanvas.height < pxH) {
        outputCanvas.width = Math.max(outputCanvas.width, pxW);
        outputCanvas.height = Math.max(outputCanvas.height, pxH);
      }
    },

    setPage(source: HTMLCanvasElement): void {
      gl.bindTexture(gl.TEXTURE_2D, pageTex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, source);
    },

    setLut(data: Float32Array): void {
      gl.bindTexture(gl.TEXTURE_2D, lutTex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 256, 2, 0, gl.RGBA, gl.FLOAT, data);
    },

    prepareBackdrop(sceneW, sceneH, scrollY, docH, softBlurPx, heavyBlurPx, layers): void {
      gl.disable(gl.BLEND);

      gl.useProgram(sceneProg.program);
      gl.uniform4f(sceneProg.loc('sceneU'), sceneW, sceneH, scrollY, docH);
      bindTex(sceneProg, 'page', pageTex, 0);
      drawTarget(targets.scene);

      if (layers.length > 0) {
        gl.enable(gl.BLEND);
        gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ZERO, gl.ONE);
        gl.useProgram(layerProg.program);
        for (const layer of layers) {
          const tex = ensureLayerTexture(layer);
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
          gl.uniform4fv(layerProg.loc('layerU'), layerUniformScratch);
          bindTex(layerProg, 'layerTex', tex, 0);
          drawTarget(targets.scene);
        }
        gl.disable(gl.BLEND);
      }

      gl.useProgram(blurProg.program);
      const runBlur = (src: GlTarget, dst: GlTarget, sx: number, sy: number) => {
        bindTex(blurProg, 'src', src.tex, 0);
        gl.uniform4f(blurProg.loc('blurU'), sx / Math.max(sceneW, 1), sy / Math.max(sceneH, 1), dst.w, dst.h);
        drawTarget(dst);
      };
      runBlur(targets.scene, targets.softA, softBlurPx, 0);
      runBlur(targets.softA, targets.soft, 0, softBlurPx);
      runBlur(targets.soft, targets.heavyA, heavyBlurPx, 0);
      runBlur(targets.heavyA, targets.heavy, 0, heavyBlurPx);
    },

    renderSurface(uniforms: Float32Array, pxW: number, pxH: number): void {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      // Place top-left slice at (0, outputCanvas.height - pxH) so drawImage(0,0,pxW,pxH) matches WebGPU.
      gl.viewport(0, outputCanvas.height - pxH, pxW, pxH);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.useProgram(glassProg.program);
      gl.uniform4fv(glassProg.loc('u'), uniforms);
      gl.uniform1f(glassProg.loc('outCanvasH'), outputCanvas.height);
      bindTex(glassProg, 'sceneTex', targets.scene.tex, 0);
      bindTex(glassProg, 'softTex', targets.soft.tex, 1);
      bindTex(glassProg, 'heavyTex', targets.heavy.tex, 2);
      bindTex(glassProg, 'lutTex', lutTex, 3);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },

    destroy(): void {
      outputCanvas.removeEventListener('webglcontextlost', onContextLost);
      for (const t of Object.values(targets)) {
        gl.deleteFramebuffer(t.fb);
        gl.deleteTexture(t.tex);
      }
      for (const entry of layerTextures.values()) gl.deleteTexture(entry.tex);
      layerTextures.clear();
      gl.deleteTexture(pageTex);
      gl.deleteTexture(lutTex);
      gl.deleteProgram(sceneProg.program);
      gl.deleteProgram(layerProg.program);
      gl.deleteProgram(blurProg.program);
      gl.deleteProgram(glassProg.program);
      gl.deleteVertexArray(vao);
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
