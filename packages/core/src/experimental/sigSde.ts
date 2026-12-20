/**
 * Sparse-Tensor Signature SDEs (Sig-SDEs) with offline–online split calibration.
 */

function pathSignatureLevel2(path: number[][]): number[] {
  if (path.length < 2) return [];
  const d = path[0]!.length;
  const sig1 = new Array<number>(d).fill(0);
  const sig2 = new Array<number>(d * d).fill(0);
  for (let t = 1; t < path.length; t++) {
    const dx = new Array<number>(d);
    for (let i = 0; i < d; i++) dx[i] = path[t]![i]! - path[t - 1]![i]!;
    for (let i = 0; i < d; i++) {
      for (let j = 0; j < d; j++) {
        sig2[i * d + j] += sig1[i]! * dx[j]! + 0.5 * dx[i]! * dx[j]!;
      }
    }
    for (let i = 0; i < d; i++) sig1[i] += dx[i]!;
  }
  return sig1.concat(sig2);
}

export class OfflineSignatureCache {
  readonly activeIndices: number[];
  readonly features: Float64Array;
  readonly nActive: number;
  readonly nPaths: number;
  readonly denseDim: number;

  constructor(
    activeIndices: number[],
    features: Float64Array,
    nActive: number,
    nPaths: number,
    denseDim: number,
  ) {
    this.activeIndices = activeIndices;
    this.features = features;
    this.nActive = nActive;
    this.nPaths = nPaths;
    this.denseDim = denseDim;
  }

  static build(paths: number[][][], l1Threshold: number): OfflineSignatureCache {
    const nPaths = paths.length;
    const denseSigs = paths.map((p) => pathSignatureLevel2(p));
    const denseDim = denseSigs[0]!.length;
    const meanAbs = new Float64Array(denseDim);
    for (const sig of denseSigs) {
      for (let k = 0; k < denseDim; k++) meanAbs[k] += Math.abs(sig[k]!) / nPaths;
    }
    const active: number[] = [];
    for (let k = 0; k < denseDim; k++) {
      if (meanAbs[k]! >= l1Threshold) active.push(k);
    }
    if (active.length === 0) {
      let best = 0;
      for (let k = 1; k < denseDim; k++) if (meanAbs[k]! > meanAbs[best]!) best = k;
      active.push(best);
    }
    const nActive = active.length;
    const features = new Float64Array(nPaths * nActive);
    for (let p = 0; p < nPaths; p++) {
      for (let j = 0; j < nActive; j++) {
        features[p * nActive + j] = denseSigs[p]![active[j]!]!;
      }
    }
    return new OfflineSignatureCache(active, features, nActive, nPaths, denseDim);
  }

  expectedSignature(): Float64Array {
    const out = new Float64Array(this.nActive);
    const inv = 1 / this.nPaths;
    for (let p = 0; p < this.nPaths; p++) {
      for (let j = 0; j < this.nActive; j++) out[j] += this.features[p * this.nActive + j]! * inv;
    }
    return out;
  }

  static calibrateOnline(
    phi: Float64Array,
    nInstruments: number,
    nActive: number,
    targets: Float64Array,
    ridge: number,
  ): Float64Array {
    const a = new Float64Array(nActive * nActive);
    const b = new Float64Array(nActive);
    for (let r = 0; r < nInstruments; r++) {
      const y = targets[r]!;
      for (let i = 0; i < nActive; i++) {
        const ri = phi[r * nActive + i]!;
        b[i] += ri * y;
        for (let j = i; j < nActive; j++) a[i * nActive + j] += ri * phi[r * nActive + j]!;
      }
    }
    for (let i = 0; i < nActive; i++) {
      a[i * nActive + i] += Math.max(ridge, 1e-12);
      for (let j = 0; j < i; j++) a[i * nActive + j] = a[j * nActive + i]!;
    }
    const l = new Float64Array(nActive * nActive);
    for (let i = 0; i < nActive; i++) {
      for (let j = 0; j <= i; j++) {
        let sum = a[i * nActive + j]!;
        for (let k = 0; k < j; k++) sum -= l[i * nActive + k]! * l[j * nActive + k]!;
        l[i * nActive + j] = i === j ? Math.sqrt(Math.max(sum, 1e-18)) : sum / l[j * nActive + j]!;
      }
    }
    const z = new Float64Array(nActive);
    for (let i = 0; i < nActive; i++) {
      let sum = b[i]!;
      for (let k = 0; k < i; k++) sum -= l[i * nActive + k]! * z[k]!;
      z[i] = sum / l[i * nActive + i]!;
    }
    const theta = new Float64Array(nActive);
    for (let i = nActive - 1; i >= 0; i--) {
      let sum = z[i]!;
      for (let k = i + 1; k < nActive; k++) sum -= l[k * nActive + i]! * theta[k]!;
      theta[i] = sum / l[i * nActive + i]!;
    }
    return theta;
  }
}
