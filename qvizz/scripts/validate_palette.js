#!/usr/bin/env node
/**
 * QVizz Palette Validation Script
 *
 * Methodology:
 * - Color space: sRGB -> Linear RGB -> CIE XYZ (D65) -> CIELAB (L*a*b*)
 * - Color distance: CIE76 Delta E = sqrt((dL)^2 + (da)^2 + (db)^2)
 * - CVD simulation: Machado et al. (2009) linear-RGB severity=1.0 matrices
 *   for Protanopia, Deuteranopia, and Tritanopia
 * - Contrast: WCAG 2.1 relative luminance ratio (L1 + 0.05) / (L2 + 0.05)
 *   against Light (#FFFFFF) and Dark (#0F172A) theme backgrounds.
 */

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));

const PALETTES_DIR = path.resolve(__dirname, '..', 'palettes');
const LIGHT_BG = '#FFFFFF';
const DARK_BG = '#0F172A';

const NORMAL_VISION_MIN_DE = 15.0;
const CVD_MIN_DE = 8.0;

function parseHex(hex) {
  if (typeof hex !== 'string' || !/^#[0-9A-Fa-f]{6}$/.test(hex)) {
    throw new Error(`Invalid hex color: ${hex}`);
  }
  return [
    parseInt(hex.slice(1, 3), 16),
    parseInt(hex.slice(3, 5), 16),
    parseInt(hex.slice(5, 7), 16),
  ];
}

function srgbToLinear(c) {
  const v = c / 255.0;
  return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
}

function linearToSrgb(v) {
  const clamped = Math.max(0, Math.min(1, v));
  const s = clamped <= 0.0031308 ? 12.92 * clamped : 1.055 * Math.pow(clamped, 1 / 2.4) - 0.055;
  return Math.round(s * 255);
}

function relativeLuminance([r, g, b]) {
  return 0.2126 * srgbToLinear(r) + 0.7152 * srgbToLinear(g) + 0.0722 * srgbToLinear(b);
}

function contrastRatio(rgb1, rgb2) {
  const l1 = relativeLuminance(rgb1);
  const l2 = relativeLuminance(rgb2);
  const hi = Math.max(l1, l2);
  const lo = Math.min(l1, l2);
  return (hi + 0.05) / (lo + 0.05);
}

function rgbToLab([r, g, b]) {
  const lr = srgbToLinear(r);
  const lg = srgbToLinear(g);
  const lb = srgbToLinear(b);

  // sRGB to XYZ D65
  const x = (0.4124564 * lr + 0.3575761 * lg + 0.1804375 * lb) / 0.95047;
  const y = (0.2126729 * lr + 0.7151522 * lg + 0.0721750 * lb) / 1.00000;
  const z = (0.0193339 * lr + 0.1191920 * lg + 0.9503041 * lb) / 1.08883;

  const f = (t) => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116);
  const fx = f(x);
  const fy = f(y);
  const fz = f(z);

  return [116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)];
}

function deltaE(lab1, lab2) {
  return Math.hypot(lab1[0] - lab2[0], lab1[1] - lab2[1], lab1[2] - lab2[2]);
}

// Machado et al. (2009) severity 1.0 matrices in linear RGB
const CVD_MATRICES = {
  protanopia: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  deuteranopia: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.011820, 0.042940, 0.968881],
  ],
  tritanopia: [
    [1.255528, -0.076749, -0.178779],
    [-0.078411, 0.930809, 0.147602],
    [0.004733, 0.691367, 0.303900],
  ],
};

function simulateCvd([r, g, b], matrix) {
  const lr = srgbToLinear(r);
  const lg = srgbToLinear(g);
  const lb = srgbToLinear(b);
  return [
    linearToSrgb(matrix[0][0] * lr + matrix[0][1] * lg + matrix[0][2] * lb),
    linearToSrgb(matrix[1][0] * lr + matrix[1][1] * lg + matrix[1][2] * lb),
    linearToSrgb(matrix[2][0] * lr + matrix[2][1] * lg + matrix[2][2] * lb),
  ];
}

function minPairwiseDeltaE(rgbs) {
  let minDe = Infinity;
  const labs = rgbs.map(rgbToLab);
  for (let i = 0; i < labs.length; i++) {
    for (let j = i + 1; j < labs.length; j++) {
      minDe = Math.min(minDe, deltaE(labs[i], labs[j]));
    }
  }
  return minDe;
}

function collectJsonFiles(dir) {
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...collectJsonFiles(full));
    } else if (entry.name.endsWith('.json')) {
      out.push(full);
    }
  }
  return out;
}

function validatePalette(filePath) {
  const raw = JSON.parse(fs.readFileSync(filePath, 'utf8'));
  const rel = path.relative(PALETTES_DIR, filePath);
  if (!raw.name || !raw.kind || !Array.isArray(raw.colors) || raw.colors.length < 2) {
    throw new Error(`${rel}: invalid palette schema`);
  }

  const normalized = raw.colors.map((c) => c.toUpperCase());
  const unique = new Set(normalized);
  if (unique.size !== normalized.length) {
    throw new Error(`${rel}: duplicate colors detected`);
  }

  const rgbs = normalized.map(parseHex);
  const lightBg = parseHex(LIGHT_BG);
  const darkBg = parseHex(DARK_BG);

  const minLightContrast = Math.min(...rgbs.map((c) => contrastRatio(c, lightBg)));
  const minDarkContrast = Math.min(...rgbs.map((c) => contrastRatio(c, darkBg)));
  const normalDe = minPairwiseDeltaE(rgbs);

  const cvdResults = {};
  for (const [cvdName, mat] of Object.entries(CVD_MATRICES)) {
    const simRgbs = rgbs.map((c) => simulateCvd(c, mat));
    cvdResults[cvdName] = minPairwiseDeltaE(simRgbs);
  }
  const minCvdDe = Math.min(...Object.values(cvdResults));

  const warnings = [];
  const errors = [];

  if (raw.kind === 'categorical' || raw.kind === 'status') {
    if (normalDe < NORMAL_VISION_MIN_DE) {
      errors.push(`Normal-vision min Delta E ${normalDe.toFixed(1)} < ${NORMAL_VISION_MIN_DE}`);
    }
    if (minCvdDe < CVD_MIN_DE) {
      warnings.push(`CVD min Delta E ${minCvdDe.toFixed(1)} < ${CVD_MIN_DE}`);
    }
  }

  if (raw.kind === 'status' && minLightContrast < 3.0) {
    warnings.push(`Light theme min contrast ${minLightContrast.toFixed(2)}:1 < 3.0:1`);
  }

  return {
    file: rel,
    name: raw.name,
    kind: raw.kind,
    count: rgbs.length,
    normalDe: Number(normalDe.toFixed(2)),
    minCvdDe: Number(minCvdDe.toFixed(2)),
    minLightContrast: Number(minLightContrast.toFixed(2)),
    minDarkContrast: Number(minDarkContrast.toFixed(2)),
    warnings,
    errors,
  };
}

function main() {
  const files = collectJsonFiles(PALETTES_DIR);
  if (files.length === 0) {
    console.error('No palette JSON files found.');
    process.exit(1);
  }

  let hasErrors = false;
  const results = [];
  for (const f of files) {
    const res = validatePalette(f);
    results.push(res);
    if (res.errors.length > 0) {
      hasErrors = true;
    }
  }

  console.table(
    results.map((r) => ({
      Palette: r.name,
      Kind: r.kind,
      Colors: r.count,
      'Normal ΔE': r.normalDe,
      'CVD ΔE': r.minCvdDe,
      'Light CR': `${r.minLightContrast}:1`,
      'Dark CR': `${r.minDarkContrast}:1`,
      Status: r.errors.length ? `FAIL (${r.errors.join('; ')})` : r.warnings.length ? `WARN (${r.warnings.join('; ')})` : 'PASS',
    }))
  );

  if (hasErrors) {
    process.exit(1);
  }
}

main();
