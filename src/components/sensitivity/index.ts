/**
 * Sensitivity Analysis Components - Main Export
 *
 * Provides a complete suite of sensitivity analysis visualizations:
 * - TornadoChart: Horizontal bar chart for one-at-a-time sensitivity
 * - CorrelationHeatmap: Matrix visualization with clustering
 * - ScatterMatrix: Pairwise scatter plots with marginal distributions
 * - SobolChart: First-order vs total-order variance-based indices
 * - SensitivityTable: Ranked parameters with metrics and inline charts
 * - ParameterPerturbation: Configuration UI for perturbation ranges
 */

export { TornadoChart, type TornadoChartProps } from './TornadoChart';
export { CorrelationHeatmap, type CorrelationHeatmapProps, type CorrelationMatrix } from './CorrelationHeatmap';
export { ScatterMatrix, type ScatterMatrixProps, type ScatterMatrixData } from './ScatterMatrix';
export { SobolChart, type SobolChartProps, type SobolIndex } from './SobolChart';
export { SensitivityTable, type SensitivityTableProps } from './SensitivityTable';
export { ParameterPerturbation, type ParameterPerturbationProps, type PerturbationConfig, type PerturbationPreset } from './ParameterPerturbation';

// Re-export shared chart utilities for convenience
export {
  QUANTEON_COLORS,
  defaultFormatter,
  percentFormatter,
  compactFormatter,
  scientificFormatter,
  createChartAriaProps,
  createChartDescription,
  mergeChartConfig,
  useContainerSize,
  useKeyboardNavigation,
  type BaseChartProps,
  type ChartConfig,
  type SensitivityResult,
  type TornadoPoint,
} from '../charts/chartUtils';