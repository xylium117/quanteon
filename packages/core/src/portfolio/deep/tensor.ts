/**
 * Lightweight Tensor Operations for Deep Learning
 * Minimal implementation for portfolio allocation models
 */

export interface Tensor {
  data: Float64Array;
  shape: number[];
  strides: number[];
}

/**
 * Create a tensor from data and shape
 */
export function tensor(data: Float64Array | number[], shape: number[]): Tensor {
  const arr = data instanceof Float64Array ? data : new Float64Array(data);
  const strides = computeStrides(shape);
  return { data: arr, shape, strides };
}

/**
 * Compute strides for row-major ordering
 */
function computeStrides(shape: number[]): number[] {
  const strides = new Array(shape.length);
  let stride = 1;
  for (let i = shape.length - 1; i >= 0; i--) {
    strides[i] = stride;
    stride *= shape[i];
  }
  return strides;
}

/**
 * Get linear index from multi-dimensional index
 */
function getIndex(t: Tensor, indices: number[]): number {
  let idx = 0;
  for (let i = 0; i < indices.length; i++) {
    idx += indices[i] * t.strides[i];
  }
  return idx;
}

/**
 * Get value at index
 */
export function get(t: Tensor, ...indices: number[]): number {
  return t.data[getIndex(t, indices)];
}

/**
 * Set value at index
 */
export function set(t: Tensor, value: number, ...indices: number[]): void {
  t.data[getIndex(t, indices)] = value;
}

/**
 * Reshape tensor (view, no copy)
 */
export function reshape(t: Tensor, newShape: number[]): Tensor {
  const totalSize = t.shape.reduce((a, b) => a * b, 1);
  const newSize = newShape.reduce((a, b) => a * b, 1);
  if (totalSize !== newSize) {
    throw new Error(`Cannot reshape ${t.shape} to ${newShape}`);
  }
  return { data: t.data, shape: newShape, strides: computeStrides(newShape) };
}

/**
 * Transpose last two dimensions
 */
export function transpose(t: Tensor): Tensor {
  if (t.shape.length < 2) return t;
  const newShape = [...t.shape];
  const newStrides = [...t.strides];
  const last = newShape.length - 1;
  const secondLast = newShape.length - 2;
  [newShape[last], newShape[secondLast]] = [
    newShape[secondLast],
    newShape[last],
  ];
  [newStrides[last], newStrides[secondLast]] = [
    newStrides[secondLast],
    newStrides[last],
  ];
  return { data: t.data, shape: newShape, strides: newStrides };
}

/**
 * Matrix multiplication: (m x k) @ (k x n) -> (m x n)
 */
export function matmul(a: Tensor, b: Tensor): Tensor {
  if (a.shape.length !== 2 || b.shape.length !== 2) {
    throw new Error("matmul only supports 2D tensors");
  }
  const [m, k1] = a.shape;
  const [k2, n] = b.shape;
  if (k1 !== k2) {
    throw new Error(`Incompatible shapes: ${a.shape} @ ${b.shape}`);
  }

  const result = new Float64Array(m * n);
  for (let i = 0; i < m; i++) {
    for (let j = 0; j < n; j++) {
      let sum = 0;
      for (let k = 0; k < k1; k++) {
        sum += a.data[i * k1 + k] * b.data[k * n + j];
      }
      result[i * n + j] = sum;
    }
  }
  return tensor(result, [m, n]);
}

/**
 * Batch matrix multiplication: (b x m x k) @ (b x k x n) -> (b x m x n)
 */
export function batchMatmul(a: Tensor, b: Tensor): Tensor {
  if (a.shape.length !== 3 || b.shape.length !== 3) {
    throw new Error("batchMatmul only supports 3D tensors");
  }
  const [b1, m, k1] = a.shape;
  const [b2, k2, n] = b.shape;
  if (b1 !== b2 || k1 !== k2) {
    throw new Error(`Incompatible batch shapes: ${a.shape} @ ${b.shape}`);
  }

  const result = new Float64Array(b1 * m * n);
  for (let batch = 0; batch < b1; batch++) {
    const aOffset = batch * m * k1;
    const bOffset = batch * k2 * n;
    const rOffset = batch * m * n;
    for (let i = 0; i < m; i++) {
      for (let j = 0; j < n; j++) {
        let sum = 0;
        for (let k = 0; k < k1; k++) {
          sum += a.data[aOffset + i * k1 + k] * b.data[bOffset + k * n + j];
        }
        result[rOffset + i * n + j] = sum;
      }
    }
  }
  return tensor(result, [b1, m, n]);
}

/**
 * Element-wise addition
 */
export function add(a: Tensor, b: Tensor | number): Tensor {
  const result = new Float64Array(a.data.length);
  if (typeof b === "number") {
    for (let i = 0; i < a.data.length; i++) {
      result[i] = a.data[i] + b;
    }
  } else {
    if (a.data.length !== b.data.length) {
      throw new Error("Tensor shapes must match for addition");
    }
    for (let i = 0; i < a.data.length; i++) {
      result[i] = a.data[i] + b.data[i];
    }
  }
  return { data: result, shape: a.shape, strides: a.strides };
}

/**
 * Element-wise multiplication
 */
export function mul(a: Tensor, b: Tensor | number): Tensor {
  const result = new Float64Array(a.data.length);
  if (typeof b === "number") {
    for (let i = 0; i < a.data.length; i++) {
      result[i] = a.data[i] * b;
    }
  } else {
    if (a.data.length !== b.data.length) {
      throw new Error("Tensor shapes must match for multiplication");
    }
    for (let i = 0; i < a.data.length; i++) {
      result[i] = a.data[i] * b.data[i];
    }
  }
  return { data: result, shape: a.shape, strides: a.strides };
}

/**
 * Apply activation function element-wise
 */
export function activation(t: Tensor, type: string): Tensor {
  const result = new Float64Array(t.data.length);
  for (let i = 0; i < t.data.length; i++) {
    const x = t.data[i];
    switch (type) {
      case "relu":
        result[i] = Math.max(0, x);
        break;
      case "leaky-relu":
        result[i] = x > 0 ? x : 0.01 * x;
        break;
      case "elu":
        result[i] = x > 0 ? x : Math.exp(x) - 1;
        break;
      case "selu":
        result[i] = x > 0 ? 1.0507 * x : 1.0507 * 1.67326 * (Math.exp(x) - 1);
        break;
      case "tanh":
        result[i] = Math.tanh(x);
        break;
      case "sigmoid":
        result[i] = 1 / (1 + Math.exp(-x));
        break;
      case "softmax":
        // Applied per row for 2D tensors
        throw new Error("softmax requires axis specification");
      case "softplus":
        result[i] = Math.log(1 + Math.exp(x));
        break;
      case "swish":
        result[i] = x / (1 + Math.exp(-x));
        break;
      case "gelu":
        result[i] =
          0.5 *
          x *
          (1 + Math.tanh(Math.sqrt(2 / Math.PI) * (x + 0.044715 * x * x * x)));
        break;
      case "linear":
      default:
        result[i] = x;
        break;
    }
  }
  return { data: result, shape: t.shape, strides: t.strides };
}

/**
 * Softmax along last axis
 */
export function softmax(t: Tensor): Tensor {
  const result = new Float64Array(t.data.length);
  const lastDim = t.shape[t.shape.length - 1];
  const outerSize = t.data.length / lastDim;

  for (let i = 0; i < outerSize; i++) {
    const offset = i * lastDim;
    // Find max for numerical stability
    let maxVal = -Infinity;
    for (let j = 0; j < lastDim; j++) {
      maxVal = Math.max(maxVal, t.data[offset + j]);
    }
    // Compute exp and sum
    let sum = 0;
    for (let j = 0; j < lastDim; j++) {
      const expVal = Math.exp(t.data[offset + j] - maxVal);
      result[offset + j] = expVal;
      sum += expVal;
    }
    // Normalize
    for (let j = 0; j < lastDim; j++) {
      result[offset + j] /= sum;
    }
  }
  return { data: result, shape: t.shape, strides: t.strides };
}

/**
 * Dropout (training mode)
 */
export function dropout(
  t: Tensor,
  rate: number,
  training: boolean = true,
): Tensor {
  if (!training || rate <= 0) return t;
  const result = new Float64Array(t.data.length);
  const scale = 1 / (1 - rate);
  for (let i = 0; i < t.data.length; i++) {
    result[i] = Math.random() > rate ? t.data[i] * scale : 0;
  }
  return { data: result, shape: t.shape, strides: t.strides };
}

/**
 * Layer normalization
 */
export function layerNorm(
  t: Tensor,
  gamma?: Float64Array,
  beta?: Float64Array,
  eps: number = 1e-5,
): Tensor {
  const lastDim = t.shape[t.shape.length - 1];
  const outerSize = t.data.length / lastDim;
  const result = new Float64Array(t.data.length);

  for (let i = 0; i < outerSize; i++) {
    const offset = i * lastDim;
    // Compute mean
    let mean = 0;
    for (let j = 0; j < lastDim; j++) {
      mean += t.data[offset + j];
    }
    mean /= lastDim;

    // Compute variance
    let variance = 0;
    for (let j = 0; j < lastDim; j++) {
      const diff = t.data[offset + j] - mean;
      variance += diff * diff;
    }
    variance /= lastDim;

    // Normalize
    const invStd = 1 / Math.sqrt(variance + eps);
    for (let j = 0; j < lastDim; j++) {
      let val = (t.data[offset + j] - mean) * invStd;
      if (gamma) val *= gamma[j];
      if (beta) val += beta[j];
      result[offset + j] = val;
    }
  }
  return { data: result, shape: t.shape, strides: t.strides };
}

/**
 * Concatenate tensors along axis
 */
export function concat(tensors: Tensor[], axis: number = -1): Tensor {
  if (tensors.length === 0) throw new Error("No tensors to concatenate");
  if (tensors.length === 1) return tensors[0];

  const shape = [...tensors[0].shape];
  const ndim = shape.length;
  const axisNorm = axis < 0 ? ndim + axis : axis;

  // Verify shapes match except on axis, and compute total size on axis
  let axisSize = 0;
  for (const t of tensors) {
    for (let i = 0; i < ndim; i++) {
      if (i !== axisNorm && t.shape[i] !== shape[i]) {
        throw new Error(
          "Tensor shapes must match except on concatenation axis",
        );
      }
    }
    axisSize += t.shape[axisNorm];
  }
  shape[axisNorm] = axisSize;

  const result = new Float64Array(
    tensors.reduce((sum, t) => sum + t.data.length, 0),
  );
  let offset = 0;
  for (const t of tensors) {
    result.set(t.data, offset);
    offset += t.data.length;
  }

  return { data: result, shape, strides: computeStrides(shape) };
}

/**
 * Mean along axis
 */
export function mean(
  t: Tensor,
  axis: number,
  keepDims: boolean = false,
): Tensor {
  const ndim = t.shape.length;
  const axisNorm = axis < 0 ? ndim + axis : axis;

  const newShape = keepDims
    ? t.shape.map((s, i) => (i === axisNorm ? 1 : s))
    : t.shape.filter((_, i) => i !== axisNorm);

  const axisSize = t.shape[axisNorm];
  const outerSize = t.data.length / axisSize;

  const result = new Float64Array(
    keepDims ? t.data.length / axisSize : outerSize,
  );

  for (let i = 0; i < outerSize; i++) {
    let sum = 0;
    for (let j = 0; j < axisSize; j++) {
      // Compute index
      const idx = computeStridedIndex(t, i, axisNorm, j);
      sum += t.data[idx];
    }
    result[i] = sum / axisSize;
  }

  return { data: result, shape: newShape, strides: computeStrides(newShape) };
}

function computeStridedIndex(
  t: Tensor,
  outerIdx: number,
  axis: number,
  innerIdx: number,
): number {
  // This is a simplified version - in practice would need proper index computation
  const stride = t.strides[axis];
  const baseIdx = outerIdx * t.shape[axis] * stride; // Approximation
  return baseIdx + innerIdx * stride;
}

/**
 * Sum along axis
 */
export function sum(
  t: Tensor,
  axis: number,
  keepDims: boolean = false,
): Tensor {
  const m = mean(t, axis, keepDims);
  const axisSize = t.shape[axis < 0 ? t.shape.length + axis : axis];
  for (let i = 0; i < m.data.length; i++) {
    m.data[i] *= axisSize;
  }
  return m;
}

/**
 * Standard deviation along axis
 */
export function std(
  t: Tensor,
  axis: number,
  keepDims: boolean = false,
): Tensor {
  const ndim = t.shape.length;
  const axisNorm = axis < 0 ? ndim + axis : axis;
  const axisSize = t.shape[axisNorm];
  const outerSize = t.data.length / axisSize;

  const newShape = keepDims
    ? t.shape.map((s, i) => (i === axisNorm ? 1 : s))
    : t.shape.filter((_, i) => i !== axisNorm);

  const result = new Float64Array(
    keepDims ? t.data.length / axisSize : outerSize,
  );

  for (let i = 0; i < outerSize; i++) {
    // Compute mean
    let meanVal = 0;
    for (let j = 0; j < axisSize; j++) {
      const idx = i * axisSize + j; // Simplified for last axis
      meanVal += t.data[idx];
    }
    meanVal /= axisSize;

    // Compute variance
    let variance = 0;
    for (let j = 0; j < axisSize; j++) {
      const idx = i * axisSize + j;
      const diff = t.data[idx] - meanVal;
      variance += diff * diff;
    }
    variance /= axisSize;

    result[i] = Math.sqrt(Math.max(variance, 1e-8));
  }

  return { data: result, shape: newShape, strides: computeStrides(newShape) };
}

/**
 * Random normal initialization
 */
export function randomNormal(
  shape: number[],
  mean: number = 0,
  std: number = 1,
): Tensor {
  const size = shape.reduce((a, b) => a * b, 1);
  const data = new Float64Array(size);
  for (let i = 0; i < size; i++) {
    // Box-Muller transform
    const u1 = Math.random();
    const u2 = Math.random();
    const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
    data[i] = mean + std * z;
  }
  return tensor(data, shape);
}

/**
 * Xavier/Glorot initialization
 */
export function xavierNormal(shape: number[]): Tensor {
  const fanIn = shape[shape.length - 2] || shape[0];
  const fanOut = shape[shape.length - 1] || shape[1];
  const std = Math.sqrt(2 / (fanIn + fanOut));
  return randomNormal(shape, 0, std);
}

/**
 * He initialization
 */
export function heNormal(shape: number[]): Tensor {
  const fanIn = shape[shape.length - 2] || shape[0];
  const std = Math.sqrt(2 / fanIn);
  return randomNormal(shape, 0, std);
}

/**
 * Zeros tensor
 */
export function zeros(shape: number[]): Tensor {
  const size = shape.reduce((a, b) => a * b, 1);
  return tensor(new Float64Array(size), shape);
}

/**
 * Ones tensor
 */
export function ones(shape: number[]): Tensor {
  const size = shape.reduce((a, b) => a * b, 1);
  return tensor(new Float64Array(size).fill(1), shape);
}

/**
 * Clone tensor
 */
export function clone(t: Tensor): Tensor {
  return {
    data: new Float64Array(t.data),
    shape: [...t.shape],
    strides: [...t.strides],
  };
}

/**
 * Flatten tensor to 1D
 */
export function flatten(t: Tensor): Tensor {
  return { data: t.data, shape: [t.data.length], strides: [1] };
}

/**
 * Slice tensor (simplified for last axis)
 */
export function slice(
  t: Tensor,
  start: number,
  end: number,
  axis: number = -1,
): Tensor {
  const ndim = t.shape.length;
  const axisNorm = axis < 0 ? ndim + axis : axis;
  const newShape = [...t.shape];
  newShape[axisNorm] = end - start;

  const result = new Float64Array(newShape.reduce((a, b) => a * b, 1));

  // Simplified: only works for slicing last axis
  if (axisNorm !== ndim - 1) {
    throw new Error("Slice only implemented for last axis");
  }

  const lastDim = t.shape[ndim - 1];
  const outerSize = t.data.length / lastDim;
  for (let i = 0; i < outerSize; i++) {
    const srcOffset = i * lastDim + start;
    const dstOffset = i * (end - start);
    result.set(t.data.slice(srcOffset, srcOffset + end - start), dstOffset);
  }

  return { data: result, shape: newShape, strides: computeStrides(newShape) };
}

/**
 * L2 normalization along axis
 */
export function l2Normalize(t: Tensor, axis: number = -1): Tensor {
  const ndim = t.shape.length;
  const axisNorm = axis < 0 ? ndim + axis : axis;
  const axisSize = t.shape[axisNorm];
  const outerSize = t.data.length / axisSize;

  const result = new Float64Array(t.data.length);

  for (let i = 0; i < outerSize; i++) {
    let norm = 0;
    for (let j = 0; j < axisSize; j++) {
      const idx = i * axisSize + j;
      norm += t.data[idx] * t.data[idx];
    }
    norm = Math.sqrt(norm);
    if (norm > 0) {
      for (let j = 0; j < axisSize; j++) {
        const idx = i * axisSize + j;
        result[idx] = t.data[idx] / norm;
      }
    }
  }

  return { data: result, shape: t.shape, strides: t.strides };
}
