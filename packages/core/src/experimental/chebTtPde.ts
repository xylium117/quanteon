/**
 * 3D Chebyshev-Lobatto predictor with damped implicit PDE defect correction
 * and deterministic L-infinity residual certificate.
 */

export interface ChebTtPdeConfig {
  nodesPerDim: number;
  sMax: number;
  strike: number;
  rate: number;
  vols: [number, number, number];
  dt: number;
  correctionSweeps: number;
  damping: number;
}

export interface ChebTtPdeResult {
  centerPrice: number;
  initialResidualLinf: number;
  finalResidualLinf: number;
  values: Float64Array;
  nodes: Float64Array;
}

export function chebyshevLobattoNodes(m: number, sMax: number): Float64Array {
  const nodes = new Float64Array(m);
  for (let i = 0; i < m; i++) {
    const theta = (Math.PI * (m - 1 - i)) / (m - 1);
    nodes[i] = 0.5 * (1 + Math.cos(theta)) * sMax;
  }
  nodes[0] = 0;
  nodes[m - 1] = sMax;
  return nodes;
}

export function solveChebTtDefectCorrection3d(cfg: ChebTtPdeConfig): ChebTtPdeResult {
  const m = cfg.nodesPerDim;
  const nodes = chebyshevLobattoNodes(m, cfg.sMax);
  const total = m * m * m;
  const idx3 = (i: number, j: number, k: number) => (i * m + j) * m + k;

  const rhs = new Float64Array(total);
  for (let i = 0; i < m; i++) {
    for (let j = 0; j < m; j++) {
      for (let k = 0; k < m; k++) {
        rhs[idx3(i, j, k)] = Math.max((nodes[i]! + nodes[j]! + nodes[k]!) / 3 - cfg.strike, 0);
      }
    }
  }

  const disc = Math.exp(-cfg.rate * cfg.dt);
  const u = Float64Array.from(rhs, (v) => disc * v);

  const apply = (i: number, j: number, k: number): [number, number] => {
    const u0 = u[idx3(i, j, k)]!;
    let lu = -cfg.rate * u0;
    let diagL = -cfg.rate;
    const axes: Array<[number, number, number, number]> = [
      [i, cfg.vols[0], idx3(i - 1, j, k), idx3(i + 1, j, k)],
      [j, cfg.vols[1], idx3(i, j - 1, k), idx3(i, j + 1, k)],
      [k, cfg.vols[2], idx3(i, j, k - 1), idx3(i, j, k + 1)],
    ];
    for (const [ax, vol, im, ip] of axes) {
      const s = nodes[ax]!;
      const hm = s - nodes[ax - 1]!;
      const hp = nodes[ax + 1]! - s;
      const sh = hm + hp;
      const d = 0.5 * vol * vol * s * s;
      const a = (2 * d) / (hm * sh);
      const b = (-2 * d) / (hm * hp);
      const g = (2 * d) / (hp * sh);
      lu += a * u[im]! + b * u0 + g * u[ip]! + (cfg.rate * s * (u[ip]! - u[im]!)) / sh;
      diagL += b;
    }
    return [u0 - cfg.dt * lu, 1 - cfg.dt * diagL];
  };

  const resLinf = (): number => {
    let rMax = 0;
    for (let i = 1; i < m - 1; i++) {
      for (let j = 1; j < m - 1; j++) {
        for (let k = 1; k < m - 1; k++) {
          const [lhs] = apply(i, j, k);
          const r = Math.abs(rhs[idx3(i, j, k)]! - lhs);
          if (r > rMax) rMax = r;
        }
      }
    }
    return rMax;
  };

  const initialResidualLinf = resLinf();
  const omega = Math.min(Math.max(cfg.damping, 0.1), 1.0);
  const delta = new Float64Array(total);

  for (let sw = 0; sw < cfg.correctionSweeps; sw++) {
    for (let i = 1; i < m - 1; i++) {
      for (let j = 1; j < m - 1; j++) {
        for (let k = 1; k < m - 1; k++) {
          const id = idx3(i, j, k);
          const [lhs, diag] = apply(i, j, k);
          delta[id] = (omega * (rhs[id]! - lhs)) / diag;
        }
      }
    }
    for (let id = 0; id < total; id++) u[id] = Math.max(0, u[id]! + delta[id]!);
  }

  const finalResidualLinf = resLinf();
  const mid = Math.floor(m / 2);
  return {
    centerPrice: u[idx3(mid, mid, mid)]!,
    initialResidualLinf,
    finalResidualLinf,
    values: u,
    nodes,
  };
}
