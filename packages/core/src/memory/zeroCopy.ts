/**
 * Zero-Copy Architecture for High-Performance Data Transfer
 *
 * Implements:
 * - SharedArrayBuffer for cross-worker memory sharing
 * - Transferable objects for ownership transfer
 * - Ring buffers for streaming data
 * - Memory pools for allocation-free hot paths
 * - View-based access without copying
 */

// ============================================================================
// Shared Memory Support Detection
// ============================================================================

let sharedMemorySupported = false;
let maxSharedBufferSize = 0;

export function detectSharedMemorySupport(): {
  supported: boolean;
  maxSize: number;
} {
  if (typeof SharedArrayBuffer !== "undefined") {
    try {
      // Test if SharedArrayBuffer works (requires COOP/COEP headers in production)
      const test = new SharedArrayBuffer(1024);
      sharedMemorySupported = true;
      // Practical limit: 2GB for 32-bit, much larger for 64-bit
      // But browsers may impose lower limits
      maxSharedBufferSize = 1024 * 1024 * 1024; // 1GB default
    } catch {
      sharedMemorySupported = false;
      maxSharedBufferSize = 0;
    }
  }
  return { supported: sharedMemorySupported, maxSize: maxSharedBufferSize };
}

// Initialize on load
detectSharedMemorySupport();

export function isSharedMemorySupported(): boolean {
  return sharedMemorySupported;
}

export function getMaxSharedBufferSize(): number {
  return maxSharedBufferSize;
}

// ============================================================================
// Memory Pool for Allocation-Free Hot Paths
// ============================================================================

export interface PoolConfig {
  initialSize: number;
  maxSize: number;
  growthFactor: number;
}

export class Float64ArrayPool {
  private pools: Map<number, Float64Array[]> = new Map();
  private config: PoolConfig;
  private totalAllocated = 0;

  constructor(config: Partial<PoolConfig> = {}) {
    this.config = {
      initialSize: config.initialSize ?? 10,
      maxSize: config.maxSize ?? 1000,
      growthFactor: config.growthFactor ?? 2,
    };
  }

  /**
   * Acquire a Float64Array of at least the given length
   */
  acquire(minLength: number): Float64Array {
    // Round up to nearest power of 2 for better reuse
    const sizeClass = this.getSizeClass(minLength);
    let pool = this.pools.get(sizeClass);

    if (!pool) {
      pool = [];
      this.pools.set(sizeClass, pool);
    }

    if (pool.length > 0) {
      const arr = pool.pop()!;
      // Zero out for safety
      arr.fill(0);
      return arr.subarray(0, minLength);
    }

    // Create new array
    this.totalAllocated += sizeClass;
    return new Float64Array(minLength);
  }

  /**
   * Release a Float64Array back to the pool
   */
  release(arr: Float64Array): void {
    const sizeClass = this.getSizeClass(arr.length);
    const pool = this.pools.get(sizeClass);
    if (pool && pool.length < this.config.maxSize) {
      pool.push(arr);
    }
    // Otherwise let GC handle it
  }

  /**
   * Acquire multiple arrays at once
   */
  acquireBatch(count: number, minLength: number): Float64Array[] {
    const result: Float64Array[] = new Array(count);
    for (let i = 0; i < count; i++) {
      result[i] = this.acquire(minLength);
    }
    return result;
  }

  /**
   * Release multiple arrays
   */
  releaseBatch(arrays: Float64Array[]): void {
    for (const arr of arrays) {
      this.release(arr);
    }
  }

  private getSizeClass(length: number): number {
    // Round up to next power of 2, minimum 64
    let size = 64;
    while (size < length) size <<= 1;
    return size;
  }

  getStats(): { totalAllocated: number; poolSizes: Record<number, number> } {
    const poolSizes: Record<number, number> = {};
    for (const [size, pool] of this.pools.entries()) {
      poolSizes[size] = pool.length;
    }
    return { totalAllocated: this.totalAllocated, poolSizes };
  }

  clear(): void {
    this.pools.clear();
    this.totalAllocated = 0;
  }
}

// Global pools for common sizes
export const globalFloat64Pool = new Float64ArrayPool({
  initialSize: 50,
  maxSize: 5000,
});
export const globalFloat32Pool = new Float64ArrayPool({
  initialSize: 50,
  maxSize: 5000,
});
export const globalInt32Pool = new Float64ArrayPool({
  initialSize: 20,
  maxSize: 2000,
});

// ============================================================================
// Ring Buffer for Streaming Data (Lock-Free SPSC)
// ============================================================================

export interface RingBufferConfig {
  capacity: number; // Must be power of 2
  elementSize: number; // Bytes per element
}

export class RingBuffer {
  private buffer: SharedArrayBuffer | ArrayBuffer;
  private view: Int32Array; // Head/tail indices (atomic)
  private dataView: DataView;
  private capacity: number;
  private elementSize: number;
  private mask: number;

  constructor(config: RingBufferConfig) {
    if ((config.capacity & (config.capacity - 1)) !== 0) {
      throw new Error("Ring buffer capacity must be a power of 2");
    }

    this.capacity = config.capacity;
    this.elementSize = config.elementSize;
    this.mask = config.capacity - 1;

    const dataSize = config.capacity * config.elementSize;
    const headerSize = 8; // head (4) + tail (4)

    if (sharedMemorySupported) {
      this.buffer = new SharedArrayBuffer(dataSize + headerSize);
    } else {
      this.buffer = new ArrayBuffer(dataSize + headerSize);
    }

    this.view = new Int32Array(this.buffer, 0, 2); // head, tail
    this.dataView = new DataView(this.buffer, headerSize);
  }

  /**
   * Get the underlying buffer for transfer
   */
  getBuffer(): ArrayBuffer | SharedArrayBuffer {
    return this.buffer;
  }

  /**
   * Try to push an element (non-blocking)
   * Returns true if successful, false if full
   */
  tryPush(data: ArrayBufferView): boolean {
    const head = Atomics.load(this.view, 0);
    const nextHead = (head + 1) & this.mask;
    const tail = Atomics.load(this.view, 1);

    if (nextHead === tail) {
      return false; // Full
    }

    // Copy data
    const offset = head * this.elementSize;
    const src = new Uint8Array(data.buffer, data.byteOffset, this.elementSize);
    const dst = new Uint8Array(this.buffer, offset + 8, this.elementSize);
    dst.set(src);

    // Update head (release)
    Atomics.store(this.view, 0, nextHead);
    Atomics.notify(this.view, 0, 1);
    return true;
  }

  /**
   * Push element (blocking with timeout)
   */
  async push(
    data: ArrayBufferView,
    timeoutMs: number = 1000,
  ): Promise<boolean> {
    const start = performance.now();
    while (!this.tryPush(data)) {
      if (performance.now() - start > timeoutMs) return false;
      await this.waitForSpace();
    }
    return true;
  }

  /**
   * Try to pop an element (non-blocking)
   * Returns the data view or null if empty
   */
  tryPop(out: ArrayBufferView): boolean {
    const tail = Atomics.load(this.view, 1);
    const head = Atomics.load(this.view, 0);

    if (tail === head) {
      return false; // Empty
    }

    // Copy data
    const offset = tail * this.elementSize;
    const src = new Uint8Array(this.buffer, offset + 8, this.elementSize);
    const dst = new Uint8Array(out.buffer, out.byteOffset, this.elementSize);
    dst.set(src);

    // Update tail (release)
    const nextTail = (tail + 1) & this.mask;
    Atomics.store(this.view, 1, nextTail);
    Atomics.notify(this.view, 1, 1);
    return true;
  }

  /**
   * Pop element (blocking with timeout)
   */
  async pop(out: ArrayBufferView, timeoutMs: number = 1000): Promise<boolean> {
    const start = performance.now();
    while (!this.tryPop(out)) {
      if (performance.now() - start > timeoutMs) return false;
      await this.waitForData();
    }
    return true;
  }

  private async waitForSpace(): Promise<void> {
    const tail = Atomics.load(this.view, 1);
    const head = Atomics.load(this.view, 0);
    const nextHead = (head + 1) & this.mask;

    if (nextHead === tail) {
      await new Promise<void>((resolve) => {
        const check = () => {
          const currentHead = Atomics.load(this.view, 0);
          const currentTail = Atomics.load(this.view, 1);
          const next = (currentHead + 1) & this.mask;
          if (next !== currentTail) {
            resolve();
          } else {
            setTimeout(check, 1);
          }
        };
        check();
      });
    }
  }

  private async waitForData(): Promise<void> {
    const head = Atomics.load(this.view, 0);
    const tail = Atomics.load(this.view, 1);

    if (head === tail) {
      await new Promise<void>((resolve) => {
        const check = () => {
          const currentHead = Atomics.load(this.view, 0);
          const currentTail = Atomics.load(this.view, 1);
          if (currentHead !== currentTail) {
            resolve();
          } else {
            setTimeout(check, 1);
          }
        };
        check();
      });
    }
  }

  /**
   * Get current number of elements
   */
  size(): number {
    const head = Atomics.load(this.view, 0);
    const tail = Atomics.load(this.view, 1);
    return (head - tail + this.capacity) & this.mask;
  }

  /**
   * Check if empty
   */
  isEmpty(): boolean {
    return Atomics.load(this.view, 0) === Atomics.load(this.view, 1);
  }

  /**
   * Check if full
   */
  isFull(): boolean {
    const head = Atomics.load(this.view, 0);
    const nextHead = (head + 1) & this.mask;
    return nextHead === Atomics.load(this.view, 1);
  }

  /**
   * Get capacity
   */
  getCapacity(): number {
    return this.capacity;
  }
}

// ============================================================================
// Zero-Copy View Helpers
// ============================================================================

/**
 * Create a view into an existing buffer without copying
 */
export function createView<T extends ArrayBufferView>(
  buffer: ArrayBuffer | SharedArrayBuffer,
  offset: number,
  length: number,
  constructor: new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ) => T,
): T {
  return new constructor(buffer, offset, length);
}

/**
 * Create a Float64Array view into a buffer
 */
export function float64View(
  buffer: ArrayBuffer | SharedArrayBuffer,
  offset: number,
  length: number,
): Float64Array {
  return new Float64Array(buffer, offset, length);
}

/**
 * Create a Float32Array view into a buffer
 */
export function float32View(
  buffer: ArrayBuffer | SharedArrayBuffer,
  offset: number,
  length: number,
): Float32Array {
  return new Float32Array(buffer, offset, length);
}

/**
 * Create an Int32Array view into a buffer
 */
export function int32View(
  buffer: ArrayBuffer | SharedArrayBuffer,
  offset: number,
  length: number,
): Int32Array {
  return new Int32Array(buffer, offset, length);
}

/**
 * Reinterpret a buffer as a different type (zero-copy cast)
 */
export function reinterpretCast(
  source: ArrayBufferView,
  constructor:
    | Float64ArrayConstructor
    | Float32ArrayConstructor
    | Int32ArrayConstructor
    | Uint8ArrayConstructor
    | Int8ArrayConstructor
    | Uint16ArrayConstructor
    | Int16ArrayConstructor
    | Uint32ArrayConstructor,
): ArrayBufferView {
  return new constructor(
    source.buffer,
    source.byteOffset,
    source.byteLength / constructor.BYTES_PER_ELEMENT,
  );
}

/**
 * Slice a view without copying (returns new view into same buffer)
 */
export function sliceView(
  view: ArrayBufferView,
  begin: number,
  end?: number,
): ArrayBufferView {
  const constructor = view.constructor as
    | Float64ArrayConstructor
    | Float32ArrayConstructor
    | Int32ArrayConstructor
    | Uint8ArrayConstructor
    | Int8ArrayConstructor
    | Uint16ArrayConstructor
    | Int16ArrayConstructor
    | Uint32ArrayConstructor;
  const start = begin * constructor.BYTES_PER_ELEMENT;
  const length =
    (end ?? view.byteLength / constructor.BYTES_PER_ELEMENT - begin) *
    constructor.BYTES_PER_ELEMENT;
  return new constructor(
    view.buffer,
    view.byteOffset + start,
    length / constructor.BYTES_PER_ELEMENT,
  );
}

// Type aliases for typed array constructors
interface Float64ArrayConstructor {
  new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ): Float64Array;
  BYTES_PER_ELEMENT: number;
}
interface Float32ArrayConstructor {
  new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ): Float32Array;
  BYTES_PER_ELEMENT: number;
}
interface Int32ArrayConstructor {
  new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ): Int32Array;
  BYTES_PER_ELEMENT: number;
}
interface Uint8ArrayConstructor {
  new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ): Uint8Array;
  BYTES_PER_ELEMENT: number;
}
interface Int8ArrayConstructor {
  new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ): Int8Array;
  BYTES_PER_ELEMENT: number;
}
interface Uint16ArrayConstructor {
  new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ): Uint16Array;
  BYTES_PER_ELEMENT: number;
}
interface Int16ArrayConstructor {
  new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ): Int16Array;
  BYTES_PER_ELEMENT: number;
}
interface Uint32ArrayConstructor {
  new (
    buffer: ArrayBuffer | SharedArrayBuffer,
    byteOffset: number,
    length: number,
  ): Uint32Array;
  BYTES_PER_ELEMENT: number;
}

// ============================================================================
// Transferable Object Helpers
// ============================================================================

/**
 * Transfer ownership of buffers to a worker
 * The original buffers become neutered (zero-length)
 */
export function transferToWorker(
  buffers: (ArrayBuffer | SharedArrayBuffer)[],
): {
  message: any;
  transfer: ArrayBuffer[];
} {
  const transferable: ArrayBuffer[] = [];
  const message: any = {};

  for (let i = 0; i < buffers.length; i++) {
    const buf = buffers[i];
    if (buf instanceof ArrayBuffer && buf.byteLength > 0) {
      transferable.push(buf);
      message[`buffer${i}`] = buf;
    } else if (buf instanceof SharedArrayBuffer) {
      // SharedArrayBuffer is not transferable, but can be shared
      message[`sharedBuffer${i}`] = buf;
    }
  }

  return { message, transfer: transferable };
}

/**
 * Receive transferred buffers in a worker
 */
export function receiveFromWorker(
  event: MessageEvent,
): Map<string, ArrayBuffer | SharedArrayBuffer> {
  const result = new Map<string, ArrayBuffer | SharedArrayBuffer>();

  for (const [key, value] of Object.entries(event.data)) {
    if (value instanceof ArrayBuffer || value instanceof SharedArrayBuffer) {
      result.set(key, value);
    }
  }

  return result;
}

// ============================================================================
// Structured Buffer Layouts for Common Patterns
// ============================================================================

/**
 * Layout for simulation batch data:
 * [header: iteration, batchSize, numVars, timestamp]
 * [uniformMatrix: batchSize * numVars f64]
 * [outputMatrix: batchSize * numOutputs f64]
 */
export interface SimulationBatchLayout {
  header: {
    iteration: number;
    batchSize: number;
    numVars: number;
    numOutputs: number;
    timestamp: number;
  };
  uniformMatrix: Float64Array;
  outputMatrix: Float64Array;
}

export function createSimulationBatchBuffer(
  batchSize: number,
  numVars: number,
  numOutputs: number,
  shared: boolean = false,
): { buffer: ArrayBuffer | SharedArrayBuffer; layout: SimulationBatchLayout } {
  const headerSize = 5 * 8; // 5 f64 values
  const uniformSize = batchSize * numVars * 8;
  const outputSize = batchSize * numOutputs * 8;
  const totalSize = headerSize + uniformSize + outputSize;

  const buffer =
    shared && sharedMemorySupported
      ? new SharedArrayBuffer(totalSize)
      : new ArrayBuffer(totalSize);

  const headerView = new Float64Array(buffer, 0, 5);
  const uniformMatrix = new Float64Array(
    buffer,
    headerSize,
    batchSize * numVars,
  );
  const outputMatrix = new Float64Array(
    buffer,
    headerSize + uniformSize,
    batchSize * numOutputs,
  );

  const layout: SimulationBatchLayout = {
    header: {
      iteration: 0,
      batchSize,
      numVars,
      numOutputs,
      timestamp: 0,
    },
    uniformMatrix,
    outputMatrix,
  };

  return { buffer, layout };
}

export function writeSimulationBatchHeader(
  layout: SimulationBatchLayout,
  iteration: number,
  timestamp: number = performance.now(),
): void {
  const headerView = new Float64Array(layout.uniformMatrix.buffer, 0, 5);
  headerView[0] = iteration;
  headerView[3] = layout.header.numOutputs;
  headerView[4] = timestamp;
}

export function readSimulationBatchHeader(
  buffer: ArrayBuffer | SharedArrayBuffer,
): SimulationBatchLayout["header"] {
  const headerView = new Float64Array(buffer, 0, 5);
  return {
    iteration: headerView[0] ?? 0,
    batchSize: headerView[1] ?? 0,
    numVars: headerView[2] ?? 0,
    numOutputs: headerView[3] ?? 0,
    timestamp: headerView[4] ?? 0,
  };
}

/**
 * Layout for statistics accumulator state (for checkpointing/sharing)
 * [count, mean, m2, m3, m4, min, max, storedSamplesCount]
 */
export interface AccumulatorStateLayout {
  count: number;
  mean: number;
  m2: number;
  m3: number;
  m4: number;
  min: number;
  max: number;
  storedSamplesCount: number;
  samples: Float64Array;
}

export function createAccumulatorStateBuffer(
  maxSamples: number,
  shared: boolean = false,
): {
  buffer: ArrayBuffer | SharedArrayBuffer;
  layout: AccumulatorStateLayout;
} {
  const headerSize = 8 * 8; // 8 f64 values
  const samplesSize = maxSamples * 8;
  const totalSize = headerSize + samplesSize;

  const buffer =
    shared && sharedMemorySupported
      ? new SharedArrayBuffer(totalSize)
      : new ArrayBuffer(totalSize);

  const headerView = new Float64Array(buffer, 0, 8);
  const samples = new Float64Array(buffer, headerSize, maxSamples);

  const layout: AccumulatorStateLayout = {
    count: 0,
    mean: 0,
    m2: 0,
    m3: 0,
    m4: 0,
    min: Infinity,
    max: -Infinity,
    storedSamplesCount: 0,
    samples,
  };

  return { buffer, layout };
}

export function writeAccumulatorState(layout: AccumulatorStateLayout): void {
  const headerView = new Float64Array(layout.samples.buffer, 0, 8);
  headerView[0] = layout.count;
  headerView[1] = layout.mean;
  headerView[2] = layout.m2;
  headerView[2] = layout.m3;
  headerView[3] = layout.m4;
  headerView[4] = layout.min;
  headerView[5] = layout.max;
  headerView[6] = layout.storedSamplesCount;
  headerView[7] = 0; // reserved
}

export function readAccumulatorState(
  buffer: ArrayBuffer | SharedArrayBuffer,
  maxSamples: number,
): AccumulatorStateLayout {
  const headerView = new Float64Array(buffer, 0, 8);
  const samples = new Float64Array(buffer, 8 * 8, maxSamples);
  return {
    count: headerView[0] ?? 0,
    mean: headerView[1] ?? 0,
    m2: headerView[2] ?? 0,
    m3: headerView[3] ?? 0,
    m4: headerView[4] ?? 0,
    min: headerView[5] ?? 0,
    max: headerView[6] ?? 0,
    storedSamplesCount: headerView[7] ?? 0,
    samples,
  };
}

// ============================================================================
// Memory-Mapped File Support (for large datasets)
// ============================================================================

export interface MappedFile {
  buffer: ArrayBuffer;
  size: number;
  close(): void;
}

export async function mapFile(
  file: File,
  offset: number = 0,
  length?: number,
): Promise<MappedFile> {
  // Use File.arrayBuffer() for small files, or Streams API for large
  const fileLength = length ?? file.size - offset;
  const slice = file.slice(offset, offset + fileLength);
  const buffer = await slice.arrayBuffer();

  return {
    buffer,
    size: fileLength,
    close(): void {
      // ArrayBuffer is managed by GC
    },
  };
}

export async function mapFileRange(
  file: File,
  offset: number,
  length: number,
): Promise<ArrayBuffer> {
  const slice = file.slice(offset, offset + length);
  return slice.arrayBuffer();
}

// ============================================================================
// Export all
// ============================================================================

// Classes are already exported via their declarations, no need to re-export
