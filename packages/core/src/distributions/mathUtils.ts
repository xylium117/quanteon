/**
 * High-precision mathematical special functions for probability distributions.
 */

// Natural log of Gamma function via Lanczos approximation (g=7, n=9)
const LANCZOS_COEFFS: readonly number[] = [
  0.99999999999980993, 676.5203681218851, -1259.1392167224028,
  771.32342877765313, -176.61502916214059, 12.507343278686905,
  -0.13857109526572012, 9.9843695780195716e-6, 1.5056327351493116e-7,
];

export function logGamma(z: number): number {
  if (z < 0.5) {
    // Reflection formula: Gamma(1-z) * Gamma(z) = pi / sin(pi*z)
    return Math.log(Math.PI / Math.sin(Math.PI * z)) - logGamma(1 - z);
  }
  z -= 1;
  let x = LANCZOS_COEFFS[0]!;
  for (let i = 1; i < LANCZOS_COEFFS.length; i++) {
    x += LANCZOS_COEFFS[i]! / (z + i);
  }
  const t = z + 7.5;
  return (
    0.5 * Math.log(2 * Math.PI) + (z + 0.5) * Math.log(t) - t + Math.log(x)
  );
}

export function gamma(z: number): number {
  return Math.exp(logGamma(z));
}

export function logBeta(a: number, b: number): number {
  return logGamma(a) + logGamma(b) - logGamma(a + b);
}

export function betaFunc(a: number, b: number): number {
  return Math.exp(logBeta(a, b));
}

// Factorial using logGamma for n!
export function factorial(n: number): number {
  if (n < 0) return NaN;
  if (n <= 1) return 1;
  if (n <= 12) {
    let res = 1;
    for (let i = 2; i <= n; i++) res *= i;
    return res;
  }
  return Math.exp(logGamma(n + 1));
}

export function logFactorial(n: number): number {
  if (n < 0) return NaN;
  if (n <= 1) return 0;
  return logGamma(n + 1);
}

export function logCombinations(n: number, k: number): number {
  if (k < 0 || k > n) return -Infinity;
  if (k === 0 || k === n) return 0;
  return logGamma(n + 1) - logGamma(k + 1) - logGamma(n - k + 1);
}

export function combinations(n: number, k: number): number {
  if (k < 0 || k > n) return 0;
  if (k === 0 || k === n) return 1;
  return Math.round(Math.exp(logCombinations(n, k)));
}

// Error function erf(x) via Abramowitz and Stegun approximation (formula 7.1.26)
export function erf(x: number): number {
  const sign = x >= 0 ? 1 : -1;
  const absX = Math.abs(x);
  const a1 = 0.254829592;
  const a2 = -0.284496736;
  const a3 = 1.421413741;
  const a4 = -1.453152027;
  const a5 = 1.061405429;
  const p = 0.3275911;

  const t = 1.0 / (1.0 + p * absX);
  const y =
    1.0 -
    ((((a5 * t + a4) * t + a3) * t + a2) * t + a1) * t * Math.exp(-absX * absX);
  return sign * y;
}

export function erfc(x: number): number {
  return 1 - erf(x);
}

// Standard normal CDF: Phi(z) = 0.5 * (1 + erf(z / sqrt(2)))
export function normalCDF(z: number): number {
  return 0.5 * (1 + erf(z / Math.SQRT2));
}

// Rational approximation for inverse normal CDF (probit function) - Wichura / Beasley-Springer-Moro
export function normalQuantile(p: number): number {
  if (p <= 0) return -Infinity;
  if (p >= 1) return Infinity;
  if (p === 0.5) return 0;

  // Split into central and tail regions
  const a: readonly number[] = [
    -3.969683028665376e1, 2.209460984245205e2, -2.759285104469687e2,
    1.38357751867269e2, -3.066479806614716e1, 2.506628277459239,
  ];
  const b: readonly number[] = [
    -5.447609879822406e1, 1.615858368580409e2, -1.55698979852932e2,
    6.680131188771972e1, -1.328068155288572e1,
  ];
  const c: readonly number[] = [
    -7.784894002430293e-3, -3.223964580411365e-1, -2.400758277161838,
    -2.549732539343734, 4.374664141464968, 2.938163982698783,
  ];
  const d: readonly number[] = [
    7.784695709041462e-3, 3.224671290700398e-1, 2.445134137142996,
    3.754408661907416,
  ];

  const pLow = 0.02425;
  const pHigh = 1 - pLow;

  if (p < pLow) {
    const q = Math.sqrt(-2 * Math.log(p));
    return (
      (((((c[0]! * q + c[1]!) * q + c[2]!) * q + c[3]!) * q + c[4]!) * q +
        c[5]!) /
      ((((d[0]! * q + d[1]!) * q + d[2]!) * q + d[3]!) * q + 1)
    );
  }
  if (p <= pHigh) {
    const q = p - 0.5;
    const r = q * q;
    return (
      ((((((a[0]! * r + a[1]!) * r + a[2]!) * r + a[3]!) * r + a[4]!) * r +
        a[5]!) *
        q) /
      (((((b[0]! * r + b[1]!) * r + b[2]!) * r + b[3]!) * r + b[4]!) * r + 1)
    );
  }
  const q = Math.sqrt(-2 * Math.log(1 - p));
  return (
    -(
      ((((c[0]! * q + c[1]!) * q + c[2]!) * q + c[3]!) * q + c[4]!) * q +
      c[5]!
    ) /
    ((((d[0]! * q + d[1]!) * q + d[2]!) * q + d[3]!) * q + 1)
  );
}

// Lower regularized incomplete gamma P(s, x) = gamma(s, x) / Gamma(s)
export function lowerIncompleteGamma(s: number, x: number): number {
  if (x <= 0) return 0;
  if (s <= 0) return NaN;

  // Use series expansion for x < s + 1
  if (x < s + 1) {
    let sum = 1 / s;
    let term = 1 / s;
    for (let n = 1; n < 100; n++) {
      term *= x / (s + n);
      sum += term;
      if (Math.abs(term) < Math.abs(sum) * 1e-12) break;
    }
    return Math.exp(-x + s * Math.log(x) - logGamma(s)) * sum;
  }

  // Continued fraction representation for upper incomplete gamma Q(s, x)
  let f = 1e-30;
  let C = f;
  let D = 0;
  for (let i = 1; i < 100; i++) {
    const an = i % 2 === 1 ? (i + 1) / 2 - s : i / 2;
    const bn = x + (i % 2 === 1 ? (i + 1) / 2 - s : i / 2);
    // Modified Lentz algorithm
    const aVal = i === 1 ? 1 : i % 2 === 0 ? i / 2 - s : (i - 1) / 2;
    const bVal = x + i - s;
    D = bVal + aVal * D;
    if (Math.abs(D) < 1e-30) D = 1e-30;
    C = bVal + aVal / C;
    if (Math.abs(C) < 1e-30) C = 1e-30;
    D = 1 / D;
    const delta = C * D;
    f *= delta;
    if (Math.abs(delta - 1) < 1e-12) break;
  }

  // Alternative standard continued fraction for upper gamma Q
  let a0 = 1;
  let a1 = x;
  let b0 = 0;
  let b1 = 1;
  let fac = 1;
  for (let n = 1; n < 100; n++) {
    const ana = n - s;
    a0 = (a1 + ana * a0) * fac;
    b0 = (b1 + ana * b0) * fac;
    const anf = n * fac;
    a1 = x * a0 + anf * a1;
    b1 = x * b0 + anf * b1;
    if (a1 !== 0) {
      fac = 1 / a1;
      const g = b1 * fac;
      if (Math.abs((g - b0 / a0) / g) < 1e-12) {
        return Math.min(
          1,
          Math.max(0, 1 - Math.exp(-x + s * Math.log(x) - logGamma(s)) * g),
        );
      }
    }
  }

  return 1 - Math.exp(-x + s * Math.log(x) - logGamma(s));
}

// Regularized incomplete beta function I_x(a, b) via continued fraction
export function incompleteBeta(x: number, a: number, b: number): number {
  if (x <= 0) return 0;
  if (x >= 1) return 1;

  // Use symmetry relation if x > (a + 1) / (a + b + 2)
  if (x > (a + 1) / (a + b + 2)) {
    return 1 - incompleteBeta(1 - x, b, a);
  }

  const factor =
    Math.exp(a * Math.log(x) + b * Math.log(1 - x) - logBeta(a, b)) / a;

  // Continued fraction (Lentz's method)
  let c = 1;
  let d = 1 - ((a + b) * x) / (a + 1);
  if (Math.abs(d) < 1e-30) d = 1e-30;
  d = 1 / d;
  let h = d;

  for (let m = 1; m <= 100; m++) {
    const m2 = 2 * m;
    // Even step
    let num = (m * (b - m) * x) / ((a + m2 - 1) * (a + m2));
    d = 1 + num * d;
    if (Math.abs(d) < 1e-30) d = 1e-30;
    c = 1 + num / c;
    if (Math.abs(c) < 1e-30) c = 1e-30;
    d = 1 / d;
    h *= d * c;

    // Odd step
    num = -((a + m) * (a + b + m) * x) / ((a + m2) * (a + m2 + 1));
    d = 1 + num * d;
    if (Math.abs(d) < 1e-30) d = 1e-30;
    c = 1 + num / c;
    if (Math.abs(c) < 1e-30) c = 1e-30;
    d = 1 / d;
    const delta = d * c;
    h *= delta;

    if (Math.abs(delta - 1) < 1e-12) break;
  }

  return factor * h;
}
