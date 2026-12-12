/**
 * Chart utilities for QUANTEON
 * Color palette, theme configuration, and shared chart components
 */

import type {
  ChartConfig,
  HistogramData,
  DescriptiveStatistics,
  SensitivityResult,
  TornadoPoint,
} from "@quanteon/core";

export type {
  ChartConfig,
  HistogramData,
  DescriptiveStatistics,
  SensitivityResult,
  TornadoPoint,
};

// ============================================================================
// QUANTEON Color Palette (matches CSS variables in index.css)
// ============================================================================

export const QUANTEON_COLORS = {
  // Background colors
  bg: "#090D14",
  bgSecondary: "#0E1420",
  bgElevated: "#141C2A",

  // Border
  border: "#253247",

  // Primary colors
  primary: "#6C8CFF",
  primaryLight: "#8BA4FF",
  primaryDark: "#4A6BE8",

  // Secondary colors
  secondary: "#32D6C0",
  secondaryLight: "#5AE8DB",
  secondaryDark: "#1AB8A2",

  // Accent colors
  highlight: "#A78BFA",
  highlightLight: "#C4B5FD",
  highlightDark: "#8B5CF6",

  // Semantic colors
  warning: "#F5B84B",
  warningLight: "#FCD34D",
  warningDark: "#D97706",

  error: "#F16C79",
  errorLight: "#FDA29B",
  errorDark: "#DC2626",

  // Text colors
  textPrimary: "#EDF2FA",
  textSecondary: "#91A0B5",
  textMuted: "#6B7A94",

  // Chart series colors (categorical palette)
  series: [
    "#6C8CFF", // primary
    "#32D6C0", // secondary
    "#A78BFA", // highlight
    "#F5B84B", // warning
    "#F16C79", // error
    "#22D3EE", // cyan
    "#F472B6", // pink
    "#86EFAC", // green
    "#FDBA74", // orange
    "#C4B5FD", // violet
  ],

  // Sequential palette (for heatmaps, density)
  sequential: [
    "#0E1420",
    "#141C2A",
    "#1E2A3E",
    "#2D3A4F",
    "#3D4B60",
    "#4E5D72",
    "#6C8CFF",
    "#8BA4FF",
    "#A8BFFF",
    "#C4D7FF",
  ],

  // Diverging palette (for correlation, deviation)
  diverging: [
    "#F16C79", // error
    "#FDA29B",
    "#FEC9C2",
    "#FEF0ED",
    "#EDF2FA", // neutral
    "#C4D7FF",
    "#A8BFFF",
    "#8BA4FF",
    "#6C8CFF", // primary
  ],
} as const;

// Color getter functions
export const getSeriesColor = (index: number): string =>
  QUANTEON_COLORS.series[index % QUANTEON_COLORS.series.length];

export const getSequentialColor = (value: number, min = 0, max = 1): string => {
  const clamped = Math.max(0, Math.min(1, (value - min) / (max - min)));
  const index = Math.floor(clamped * (QUANTEON_COLORS.sequential.length - 1));
  return QUANTEON_COLORS.sequential[index];
};

export const getDivergingColor = (value: number, min = -1, max = 1): string => {
  const clamped = Math.max(0, Math.min(1, (value - min) / (max - min)));
  const index = Math.floor(clamped * (QUANTEON_COLORS.diverging.length - 1));
  return QUANTEON_COLORS.diverging[index];
};

// ============================================================================
// Default Chart Configuration
// ============================================================================

export const DEFAULT_CHART_CONFIG: Required<ChartConfig> = {
  width: 600,
  height: 400,
  margin: { top: 20, right: 30, bottom: 50, left: 60 },
  showGrid: true,
  showLegend: true,
  theme: "dark",
  animationDuration: 500,
};

export const mergeChartConfig = (
  config?: Partial<ChartConfig>,
): Required<ChartConfig> => ({
  ...DEFAULT_CHART_CONFIG,
  ...config,
  margin: { ...DEFAULT_CHART_CONFIG.margin, ...config?.margin },
});

// ============================================================================
// Accessibility Helpers
// ============================================================================

export interface AriaChartProps {
  "aria-label": string;
  "aria-describedby"?: string;
  role?: "img" | "figure";
  tabIndex?: number;
}

export const createChartAriaProps = (
  title: string,
  description?: string,
  id?: string,
): AriaChartProps => ({
  "aria-label": title,
  "aria-describedby": description ? `${id}-desc` : undefined,
  role: "img",
  tabIndex: 0,
});

export const createChartDescription = (
  chartType: string,
  dataPoints: number,
  summary: string,
): string => `${chartType} chart with ${dataPoints} data points. ${summary}`;

// ============================================================================
// Tooltip Formatting
// ============================================================================

export type ValueFormatter = (value: number) => string;

export const createValueFormatter = (
  options: {
    decimals?: number;
    prefix?: string;
    suffix?: string;
    notation?: "standard" | "scientific" | "engineering" | "compact";
  } = {},
): ValueFormatter => {
  const {
    decimals = 2,
    prefix = "",
    suffix = "",
    notation = "standard",
  } = options;

  return (value: number): string => {
    if (!Number.isFinite(value)) return "—";

    let formatted: string;

    switch (notation) {
      case "scientific":
        formatted = value.toExponential(decimals);
        break;
      case "engineering":
        formatted = value
          .toExponential(decimals)
          .replace(/e([+-]?)(\d+)/, (_, sign, exp) => {
            const e = parseInt(exp, 10);
            const adjusted = e - (e % 3);
            // const mantissa = (value * Math.pow(10, e - adjusted)).toFixed(decimals);
            return `e${sign}${adjusted >= 0 ? "+" : ""}${adjusted}`;
          });
        break;
      case "compact":
        if (Math.abs(value) >= 1e9)
          formatted = (value / 1e9).toFixed(decimals) + "B";
        else if (Math.abs(value) >= 1e6)
          formatted = (value / 1e6).toFixed(decimals) + "M";
        else if (Math.abs(value) >= 1e3)
          formatted = (value / 1e3).toFixed(decimals) + "K";
        else formatted = value.toFixed(decimals);
        break;
      default:
        formatted = value.toFixed(decimals);
    }

    return `${prefix}${formatted}${suffix}`;
  };
};

export const defaultFormatter = createValueFormatter({ decimals: 3 });
export const percentFormatter = createValueFormatter({
  decimals: 1,
  suffix: "%",
});
export const scientificFormatter = createValueFormatter({
  notation: "scientific",
  decimals: 2,
});
export const compactFormatter = createValueFormatter({
  notation: "compact",
  decimals: 2,
});

// ============================================================================
// Export Helpers (PNG/SVG)
// ============================================================================

export interface ExportOptions {
  format: "png" | "svg";
  filename?: string;
  backgroundColor?: string;
  width?: number;
  height?: number;
}

export const exportChartAsSVG = (
  svgElement: SVGSVGElement,
  options: ExportOptions = { format: "svg" },
): void => {
  const { filename = "chart.svg", backgroundColor = QUANTEON_COLORS.bg } =
    options;

  // Clone the SVG to avoid modifying the original
  const clone = svgElement.cloneNode(true) as SVGSVGElement;

  // Set explicit dimensions
  if (options.width) clone.setAttribute("width", options.width.toString());
  if (options.height) clone.setAttribute("height", options.height.toString());

  // Add background rect if not present
  if (!clone.querySelector("rect[fill]")) {
    const rect = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    rect.setAttribute("width", "100%");
    rect.setAttribute("height", "100%");
    rect.setAttribute("fill", backgroundColor);
    clone.insertBefore(rect, clone.firstChild);
  }

  // Ensure XML namespace
  clone.setAttribute("xmlns", "http://www.w3.org/2000/svg");

  const svgData = new XMLSerializer().serializeToString(clone);
  const blob = new Blob([svgData], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);

  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  URL.revokeObjectURL(url);
};

export const exportChartAsPNG = async (
  svgElement: SVGSVGElement,
  options: ExportOptions = { format: "png" },
): Promise<void> => {
  const {
    filename = "chart.png",
    backgroundColor = QUANTEON_COLORS.bg,
    width,
    height,
  } = options;

  const clone = svgElement.cloneNode(true) as SVGSVGElement;

  if (width) clone.setAttribute("width", width.toString());
  if (height) clone.setAttribute("height", height.toString());

  // Add background
  if (!clone.querySelector("rect[fill]")) {
    const rect = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    rect.setAttribute("width", "100%");
    rect.setAttribute("height", "100%");
    rect.setAttribute("fill", backgroundColor);
    clone.insertBefore(rect, clone.firstChild);
  }

  const svgData = new XMLSerializer().serializeToString(clone);
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d")!;

  const img = new Image();
  const blob = new Blob([svgData], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);

  await new Promise<void>((resolve, reject) => {
    img.onload = () => {
      canvas.width = img.width * (width ? width / img.width : 2); // 2x for retina
      canvas.height = img.height * (height ? height / img.height : 2);
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      URL.revokeObjectURL(url);
      resolve();
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error("Failed to load SVG for PNG export"));
    };
    img.src = url;
  });

  canvas.toBlob((pngBlob) => {
    if (!pngBlob) throw new Error("Failed to create PNG blob");
    const pngUrl = URL.createObjectURL(pngBlob);
    const link = document.createElement("a");
    link.href = pngUrl;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(pngUrl);
  }, "image/png");
};

// ============================================================================
// Animation Helpers
// ============================================================================

export const easeOutCubic = (t: number): number => 1 - Math.pow(1 - t, 3);
export const easeInOutCubic = (t: number): number =>
  t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;

export const animateValue = (
  from: number,
  to: number,
  progress: number,
  easing = easeOutCubic,
): number => from + (to - from) * easing(progress);

// ============================================================================
// Statistical Helpers for Charts
// ============================================================================

export const calculateMean = (values: number[]): number =>
  values.length > 0 ? values.reduce((a, b) => a + b, 0) / values.length : 0;

export const calculateMedian = (values: number[]): number => {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 0
    ? (sorted[mid - 1] + sorted[mid]) / 2
    : sorted[mid];
};

export const calculateStdDev = (values: number[], mean?: number): number => {
  if (values.length === 0) return 0;
  const m = mean ?? calculateMean(values);
  const variance =
    values.reduce((a, b) => a + Math.pow(b - m, 2), 0) / values.length;
  return Math.sqrt(variance);
};

export const calculatePercentile = (
  values: number[],
  percentile: number,
): number => {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const index = (percentile / 100) * (sorted.length - 1);
  const lower = Math.floor(index);
  const upper = Math.ceil(index);
  if (lower === upper) return sorted[lower];
  const weight = index - lower;
  return sorted[lower] * (1 - weight) + sorted[upper] * weight;
};

export const calculateQuantiles = (
  values: number[],
  probs: number[],
): number[] => probs.map((p) => calculatePercentile(values, p * 100));

export const calculateConfidenceInterval = (
  values: number[],
  _confidence = 0.95,
): { lower: number; upper: number } => {
  if (values.length < 2) return { lower: NaN, upper: NaN };
  const mean = calculateMean(values);
  const std = calculateStdDev(values, mean);
  const n = values.length;
  // t-distribution critical value approximation for 95% CI
  const t = 1.96; // Approximate for large n
  const margin = t * (std / Math.sqrt(n));
  return { lower: mean - margin, upper: mean + margin };
};

// ============================================================================
// Grid & Axis Utilities
// ============================================================================

export const calculateNiceTicks = (
  min: number,
  max: number,
  count = 5,
): number[] => {
  const range = max - min;
  if (range === 0) return [min];

  const step = Math.pow(10, Math.floor(Math.log10(range / count)));
  const start = Math.floor(min / step) * step;
  const ticks: number[] = [];

  for (let i = 0; i <= count; i++) {
    const tick = start + i * step;
    if (tick >= min && tick <= max) ticks.push(tick);
  }

  return ticks.length > 1 ? ticks : [min, max];
};

// ============================================================================
// Resize Observer Hook (for responsive containers)
// ============================================================================

import { useEffect, useState, RefObject } from "react";

export interface ContainerSize {
  width: number;
  height: number;
}

export const useContainerSize = (
  ref: RefObject<HTMLElement | null>,
): ContainerSize => {
  const [size, setSize] = useState<ContainerSize>({ width: 0, height: 0 });

  useEffect(() => {
    const element = ref.current;
    if (!element) return;

    const updateSize = () => {
      const rect = element.getBoundingClientRect();
      setSize({ width: rect.width, height: rect.height });
    };

    updateSize();

    const resizeObserver = new ResizeObserver(updateSize);
    resizeObserver.observe(element);

    return () => resizeObserver.disconnect();
  }, [ref]);

  return size;
};

// ============================================================================
// Keyboard Navigation for Charts
// ============================================================================

export interface KeyboardNavigationProps {
  onKeyDown?: (event: React.KeyboardEvent) => void;
  dataPoints: number;
  currentIndex: number;
  onIndexChange: (index: number) => void;
}

export const useKeyboardNavigation = ({
  dataPoints,
  currentIndex,
  onIndexChange,
}: KeyboardNavigationProps) => {
  const handleKeyDown = (event: React.KeyboardEvent) => {
    let newIndex = currentIndex;

    switch (event.key) {
      case "ArrowRight":
      case "ArrowDown":
        newIndex = Math.min(currentIndex + 1, dataPoints - 1);
        break;
      case "ArrowLeft":
      case "ArrowUp":
        newIndex = Math.max(currentIndex - 1, 0);
        break;
      case "Home":
        newIndex = 0;
        break;
      case "End":
        newIndex = dataPoints - 1;
        break;
      default:
        return;
    }

    event.preventDefault();
    onIndexChange(newIndex);
  };

  return { onKeyDown: handleKeyDown };
};

// ============================================================================
// Default Chart Props Interface
// ============================================================================

export interface BaseChartProps {
  data?: unknown;
  width?: number;
  height?: number;
  margin?: ChartConfig["margin"];
  showGrid?: boolean;
  showLegend?: boolean;
  animationDuration?: number;
  className?: string;
  "aria-label"?: string;
  "aria-describedby"?: string;
  onExport?: (format: "png" | "svg") => void;
}
