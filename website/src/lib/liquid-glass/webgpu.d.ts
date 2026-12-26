declare global {
  interface GPU {
    requestAdapter(options?: { powerPreference?: 'low-power' | 'high-performance' }): Promise<GPUAdapter | null>;
    getPreferredCanvasFormat(): GPUTextureFormat;
  }

  interface Navigator {
    readonly gpu?: GPU;
  }

  interface GPUAdapterInfo {
    readonly vendor?: string;
    readonly architecture?: string;
    readonly device?: string;
    readonly description?: string;
    readonly isFallbackAdapter?: boolean;
  }

  interface GPUAdapter {
    readonly info?: GPUAdapterInfo;
    readonly isFallbackAdapter?: boolean;
    requestDevice(): Promise<GPUDevice>;
  }

  interface GPUDeviceLimits {
    readonly maxTextureDimension2D: number;
  }

  interface GPUDeviceLostInfo {
    readonly reason: 'unknown' | 'destroyed';
    readonly message: string;
  }

  interface GPUCompilationMessage {
    readonly message: string;
    readonly type: 'error' | 'warning' | 'info';
    readonly lineNum: number;
    readonly linePos: number;
  }

  interface GPUCompilationInfo {
    readonly messages: readonly GPUCompilationMessage[];
  }

  interface GPUShaderModule {
    getCompilationInfo(): Promise<GPUCompilationInfo>;
  }

  interface GPUBuffer {
    destroy(): void;
  }

  interface GPUTextureView {}

  interface GPUTexture {
    readonly width: number;
    readonly height: number;
    createView(): GPUTextureView;
    destroy(): void;
  }

  interface GPUSampler {}

  interface GPUBindGroupLayout {}

  interface GPUBindGroup {}

  interface GPURenderPipeline {
    getBindGroupLayout(index: number): GPUBindGroupLayout;
  }

  interface GPUCommandBuffer {}

  interface GPURenderPassEncoder {
    setPipeline(pipeline: GPURenderPipeline): void;
    setBindGroup(index: number, bindGroup: GPUBindGroup): void;
    setViewport(x: number, y: number, width: number, height: number, minDepth: number, maxDepth: number): void;
    draw(vertexCount: number, instanceCount?: number): void;
    end(): void;
  }

  interface GPUCommandEncoder {
    beginRenderPass(descriptor: {
      colorAttachments: Array<{
        view: GPUTextureView;
        clearValue?: { r: number; g: number; b: number; a: number };
        loadOp: GPULoadOp;
        storeOp: 'store' | 'discard';
      }>;
    }): GPURenderPassEncoder;
    finish(): GPUCommandBuffer;
  }

  interface GPUQueue {
    writeBuffer(buffer: GPUBuffer, bufferOffset: number, data: ArrayBufferView | ArrayBuffer): void;
    writeTexture(
      destination: { texture: GPUTexture },
      data: ArrayBufferView | ArrayBuffer,
      dataLayout: { bytesPerRow: number },
      size: [number, number],
    ): void;
    copyExternalImageToTexture(
      source: { source: HTMLCanvasElement | HTMLImageElement; flipY?: boolean },
      destination: { texture: GPUTexture },
      copySize: [number, number],
    ): void;
    submit(commandBuffers: GPUCommandBuffer[]): void;
  }

  interface GPUDevice {
    readonly limits: GPUDeviceLimits;
    readonly queue: GPUQueue;
    readonly lost: Promise<GPUDeviceLostInfo>;
    createShaderModule(descriptor: { label?: string; code: string }): GPUShaderModule;
    createBuffer(descriptor: { label?: string; size: number; usage: number }): GPUBuffer;
    createTexture(descriptor: {
      label?: string;
      size: [number, number];
      format: GPUTextureFormat;
      usage: number;
    }): GPUTexture;
    createSampler(descriptor: {
      magFilter?: 'nearest' | 'linear';
      minFilter?: 'nearest' | 'linear';
      addressModeU?: 'clamp-to-edge' | 'repeat';
      addressModeV?: 'clamp-to-edge' | 'repeat';
    }): GPUSampler;
    createBindGroup(descriptor: {
      layout: GPUBindGroupLayout;
      entries: Array<{ binding: number; resource: GPUSampler | GPUTextureView | { buffer: GPUBuffer } }>;
    }): GPUBindGroup;
    createRenderPipelineAsync(descriptor: {
      label?: string;
      layout: 'auto';
      vertex: { module: GPUShaderModule; entryPoint?: string };
      fragment: {
        module: GPUShaderModule;
        entryPoint?: string;
        targets: Array<{
          format: GPUTextureFormat;
          blend?: {
            color: { srcFactor: string; dstFactor: string; operation?: string };
            alpha: { srcFactor: string; dstFactor: string; operation?: string };
          };
        }>;
      };
    }): Promise<GPURenderPipeline>;
    createCommandEncoder(): GPUCommandEncoder;
    destroy(): void;
  }

  interface GPUCanvasContext {
    configure(configuration: {
      device: GPUDevice;
      format: GPUTextureFormat;
      alphaMode?: 'opaque' | 'premultiplied';
    }): void;
    getCurrentTexture(): GPUTexture;
    unconfigure(): void;
  }

  type GPULoadOp = 'clear' | 'load';
  type GPUTextureFormat = 'rgba8unorm' | 'rgba32float' | 'bgra8unorm' | string;

  const GPUTextureUsage: {
    readonly COPY_DST: number;
    readonly TEXTURE_BINDING: number;
    readonly RENDER_ATTACHMENT: number;
  };

  const GPUBufferUsage: {
    readonly UNIFORM: number;
    readonly COPY_DST: number;
  };
}

export {};
