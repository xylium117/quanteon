import { describe, expect, it } from "vitest";
import { cnAmericanPutSinh, cnAmericanPutUniform, hestonFullTruncationCallMc } from "../../baselines";
import {
  gemCnAmericanPut,
  hbpiFromDm,
  hbpiHestonCallMc,
  hbpiVarianceStep,
  rhoSclhr,
  rhoSclhrDeriv,
  rhoSclhrSecondDeriv,
  sclhrCurvatureBound,
  sclhrOptimize,
} from "../index";

describe("Experimental Algorithms (TypeScript parity)", () => {
  it("HBPI maintains strict positivity, exact fixed point, and O(dt^2.5) step slope (D35)", () => {
    for (const v of [1e-12, 0.04, 1.0]) {
      for (const dt of [1e-6, 1e-2, 1.0]) {
        const sdt = Math.sqrt(dt);
        for (const z of [-1e4, -10, 0, 10, 1e4]) {
          const vn = hbpiVarianceStep(v, 0.5, 0.04, 1.0, 0.25, dt, sdt, z);
          expect(vn).toBeGreaterThan(0);
          expect(Number.isFinite(vn)).toBe(true);
        }
        const fp = hbpiFromDm(v, 0, 0.25, dt);
        expect(Math.abs(fp - v) / v).toBeLessThanOrEqual(8 * Number.EPSILON);
      }
    }

    const v = 0.04;
    const gamma = 0.25;
    const dt1 = 1e-3;
    const dt2 = 0.25 * dt1;
    const dm1 = 0.5 * (0.04 - v) * dt1 + 1.0 * Math.sqrt(v * dt1) * -1.25;
    const dm2 = 0.5 * (0.04 - v) * dt2 + 1.0 * Math.sqrt(v * dt2) * -1.25;
    const e1 = Math.abs(hbpiFromDm(v, dm1, gamma, dt1) - v - dm1);
    const e2 = Math.abs(hbpiFromDm(v, dm2, gamma, dt2) - v - dm2);
    const slope = Math.log2(e1 / e2) / Math.log2(dt1 / dt2);
    // D35 scales the barrier by dt^2, giving O(dt^2.5) local discrepancy vs. Euler-Maruyama.
    expect(slope).toBeGreaterThan(2.35);
    expect(slope).toBeLessThan(2.65);

    const h = hbpiHestonCallMc(
      { s0: 100, v0: 0.04, kappa: 0.5, theta: 0.04, xi: 1.0, rate: 0.05, rho: -0.7, maturity: 1.0 },
      100,
      64,
      2000,
      42,
    );
    const ft = hestonFullTruncationCallMc(
      { s0: 100, v0: 0.04, kappa: 0.5, theta: 0.04, xi: 1.0, rate: 0.05, rho: -0.7, maturity: 1.0 },
      100,
      64,
      2000,
      42,
    );
    expect(h.minVariance).toBeGreaterThan(0);
    expect(ft.truncationRate).toBeGreaterThan(0.05);
  });

  it("SCLHR satisfies Taylor match, asymmetric limits, curvature bound, and unique convergence", () => {
    const alpha = 4.0;
    const beta = 1.0;
    for (const l of [-1e-3, 5e-4, 1e-3]) {
      const exact = rhoSclhr(l, alpha, beta);
      const taylor = 0.5 * l * l + ((alpha - beta) / 6) * l * l * l;
      expect(Math.abs(exact - taylor)).toBeLessThan(1e-11);
    }
    expect(Math.abs(rhoSclhrDeriv(1000, alpha, beta) - 1 / beta)).toBeLessThan(1e-12);
    expect(Math.abs(rhoSclhrDeriv(-1000, alpha, beta) + 1 / alpha)).toBeLessThan(1e-12);

    const lStar = Math.log(alpha / beta) / (alpha + beta);
    expect(Math.abs(rhoSclhrSecondDeriv(lStar, alpha, beta) - sclhrCurvatureBound(alpha, beta))).toBeLessThan(1e-12);

    const tLen = 60;
    const n = 6;
    const returns = new Float64Array(tLen * n);
    let s = 12345;
    for (let i = 0; i < returns.length; i++) {
      s = (s * 1664525 + 1013904223) >>> 0;
      returns[i] = (s / 0xffffffff - 0.5) * 0.08;
    }
    const mu = Float64Array.from({ length: n }, (_, i) => 0.001 * (i + 1));
    const init1 = Float64Array.from([1, 0, 0, 0, 0, 0]);
    const init2 = Float64Array.from([0, 0, 0, 0, 0, 1]);
    const r1 = sclhrOptimize(returns, tLen, n, mu, { alpha, beta, lambda: 0.1, maxIters: 4000, tol: 1e-11 }, init1);
    const r2 = sclhrOptimize(returns, tLen, n, mu, { alpha, beta, lambda: 0.1, maxIters: 4000, tol: 1e-11 }, init2);
    for (let j = 0; j < n; j++) {
      expect(Math.abs(r1.weights[j] - r2.weights[j])).toBeLessThan(1e-6);
    }
  });

  it("GEM-CN preserves monotonicity and matches static Crank-Nicolson baselines", () => {
    const baseCfg = {
      s0: 100,
      strike: 100,
      rate: 0.05,
      vol: 0.2,
      maturity: 1.0,
      spaceSteps: 100,
      timeSteps: 100,
      sMax: 400,
    };
    const u = cnAmericanPutUniform(baseCfg);
    const g0 = gemCnAmericanPut({ ...baseCfg, eta: 0 });
    expect(Math.abs(g0.price - u.price)).toBeLessThan(1e-3);

    const fineCfg = { ...baseCfg, spaceSteps: 160, timeSteps: 160 };
    const s = cnAmericanPutSinh({ ...fineCfg, sinhDensity: 25 });
    const g = gemCnAmericanPut({ ...fineCfg, eta: 1e-4, smoothPasses: 2, relax: 0.2 });

    expect(g.minNodeGap).toBeGreaterThan(0);
    expect(Math.abs(g.price - s.price)).toBeLessThan(0.25);
  });
});
