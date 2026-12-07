/**
 * ParameterPerturbation - UI to configure perturbation ranges for sensitivity analysis
 * Features: range sliders, preset modes, custom bounds, validation, export
 */

import { useMemo, useRef, useCallback, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  QUANTEON_COLORS,
  defaultFormatter,
  mergeChartConfig,
  createChartAriaProps,
  createChartDescription,
  useContainerSize,
  BaseChartProps,
} from '../charts/chartUtils';
import { ExportButton } from '../charts/ExportButton';
import clsx from 'clsx';
import { ChevronDown, ChevronUp, RotateCcw } from 'lucide-react';

export interface PerturbationConfig {
  variableId: string;
  variableName: string;
  baseValue: number;
  minValue: number;
  maxValue: number;
  currentMin: number;
  currentMax: number;
  step?: number;
  distribution?: 'uniform' | 'normal' | 'triangular';
  distributionParams?: Record<string, number>;
}

export interface ParameterPerturbationProps extends BaseChartProps {
  parameters: PerturbationConfig[];
  onChange: (configs: PerturbationConfig[]) => void;
  presets?: PerturbationPreset[];
  showPresets?: boolean;
  showDistributionSelector?: boolean;
  validationMode?: 'strict' | 'warn' | 'none';
  compact?: boolean;
  animationDuration?: number;
}

export interface PerturbationPreset {
  id: string;
  name: string;
  description: string;
  factor: number; // multiplier for base value (e.g., 0.1 = ±10%)
  applyTo: 'all' | 'selected';
}

const DEFAULT_PRESETS: PerturbationPreset[] = [
  { id: 'small', name: 'Small (±5%)', description: 'Small perturbations for local sensitivity', factor: 0.05, applyTo: 'all' },
  { id: 'medium', name: 'Medium (±10%)', description: 'Standard perturbations for global sensitivity', factor: 0.10, applyTo: 'all' },
  { id: 'large', name: 'Large (±25%)', description: 'Large perturbations for stress testing', factor: 0.25, applyTo: 'all' },
  { id: 'extreme', name: 'Extreme (±50%)', description: 'Extreme perturbations for edge cases', factor: 0.50, applyTo: 'all' },
  { id: 'custom', name: 'Custom', description: 'Define custom ranges per parameter', factor: 0, applyTo: 'selected' },
];

const DISTRIBUTION_OPTIONS = [
  { value: 'uniform', label: 'Uniform', description: 'Equal probability across range' },
  { value: 'normal', label: 'Normal', description: 'Gaussian around base value' },
  { value: 'triangular', label: 'Triangular', description: 'Peaked at base value' },
];

export const ParameterPerturbation: React.FC<ParameterPerturbationProps> = ({
  parameters,
  onChange,
  presets = DEFAULT_PRESETS,
  showPresets = true,
  showDistributionSelector = true,
  validationMode = 'warn',
  compact = false,
  width,
  height = 500,
  margin,
  animationDuration = 300,
  className,
  'aria-label': ariaLabel = 'Parameter perturbation configuration',
  'aria-describedby': ariaDescribedBy,
  onExport,
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [expandedParams, setExpandedParams] = useState<Set<string>>(new Set());
  const [selectedPreset, setSelectedPreset] = useState<string | null>(null);
  const [isApplying, setIsApplying] = useState(false);
  const [validationErrors, setValidationErrors] = useState<Record<string, string>>({});

  // Initialize currentMin/currentMax from baseValue if not set
  const initializedParams = useMemo(() => {
    return parameters.map(p => ({
      ...p,
      currentMin: p.currentMin ?? Math.max(p.minValue, p.baseValue * 0.9),
      currentMax: p.currentMax ?? Math.min(p.maxValue, p.baseValue * 1.1),
      step: p.step ?? Math.max(0.001, Math.abs(p.baseValue) * 0.001),
    }));
  }, [parameters]);

  // Validate parameters
  const validateParams = useCallback((params: PerturbationConfig[]) => {
    const errors: Record<string, string> = {};
    params.forEach(p => {
      if (p.currentMin >= p.currentMax) {
        errors[p.variableId] = 'Minimum must be less than maximum';
      }
      if (p.currentMin < p.minValue) {
        errors[p.variableId] = `Minimum cannot be below ${defaultFormatter(p.minValue)}`;
      }
      if (p.currentMax > p.maxValue) {
        errors[p.variableId] = `Maximum cannot exceed ${defaultFormatter(p.maxValue)}`;
      }
      if (p.baseValue < p.currentMin || p.baseValue > p.currentMax) {
        if (validationMode === 'strict') {
          errors[p.variableId] = 'Base value must be within perturbation range';
        } else if (validationMode === 'warn' && !errors[p.variableId]) {
          errors[p.variableId] = 'Warning: Base value outside range';
        }
      }
    });
    setValidationErrors(errors);
    return Object.keys(errors).length === 0;
  }, [validationMode]);

  // Apply preset to parameters
  const applyPreset = useCallback((preset: PerturbationPreset, targetParams: PerturbationConfig[]) => {
    if (preset.id === 'custom') return;

    setIsApplying(true);
    const updated = targetParams.map(p => {
      const range = Math.abs(p.baseValue) * preset.factor;
      const newMin = Math.max(p.minValue, p.baseValue - range);
      const newMax = Math.min(p.maxValue, p.baseValue + range);
      return { ...p, currentMin: newMin, currentMax: newMax };
    });

    // Simulate async apply for UX
    setTimeout(() => {
      validateParams(updated);
      onChange(updated);
      setSelectedPreset(preset.id);
      setIsApplying(false);
    }, 150);
  }, [onChange, validateParams]);

  // Handle parameter change
  const handleParamChange = useCallback((variableId: string, field: 'currentMin' | 'currentMax', value: number) => {
    const updated = initializedParams.map(p =>
      p.variableId === variableId ? { ...p, [field]: value } : p
    );
    validateParams(updated);
    onChange(updated);
    setSelectedPreset(null);
  }, [initializedParams, onChange, validateParams]);

  // Toggle parameter expansion
  const toggleExpanded = useCallback((variableId: string) => {
    setExpandedParams(prev => {
      const next = new Set(prev);
      if (next.has(variableId)) next.delete(variableId);
      else next.add(variableId);
      return next;
    });
  }, []);

  // Reset to defaults
  const handleReset = useCallback(() => {
    const defaults = initializedParams.map(p => ({
      ...p,
      currentMin: Math.max(p.minValue, p.baseValue * 0.9),
      currentMax: Math.min(p.maxValue, p.baseValue * 1.1),
    }));
    validateParams(defaults);
    onChange(defaults);
    setSelectedPreset(null);
  }, [initializedParams, onChange, validateParams]);

  // Export configuration
  const handleExport = useCallback((format: 'png' | 'svg') => {
    if (format === 'svg') format = 'png';
    const csv = [
      ['Variable ID', 'Variable Name', 'Base Value', 'Min Allowed', 'Max Allowed', 'Current Min', 'Current Max', 'Distribution'].join(','),
      ...initializedParams.map(p =>
        [p.variableId, p.variableName, p.baseValue, p.minValue, p.maxValue, p.currentMin, p.currentMax, p.distribution ?? 'uniform'].join(',')
      ),
    ].join('\n');

    const blob = new Blob([csv], { type: 'text/csv;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = 'perturbation-config.csv';
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
  }, [initializedParams]);

  // Calculate range percentage
  const getRangePercent = (param: PerturbationConfig) => {
    if (param.baseValue === 0) return 0;
    return ((param.currentMax - param.currentMin) / Math.abs(param.baseValue)) * 100;
  };

  const description = useMemo(
    () =>
      createChartDescription(
        'Parameter perturbation table',
        initializedParams.length,
        `Configuring perturbation ranges for ${initializedParams.length} parameters. ${validationMode !== 'none' ? 'Validation: ' + validationMode : 'No validation'}`
      ),
    [initializedParams.length, validationMode]
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      className={clsx('w-full', className)}
      {...createChartAriaProps(ariaLabel, description, 'parameter-perturbation')}
    >
      <div className="flex items-center justify-between mb-4 flex-wrap gap-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">Parameter Perturbation</h3>
          {showPresets && (
            <div className="flex items-center gap-2 border border-quanteon-border rounded-lg p-1 bg-quanteon-bg-elevated">
              {presets.map(preset => (
                <button
                  key={preset.id}
                  type="button"
                  onClick={() => applyPreset(preset, initializedParams)}
                  disabled={isApplying}
                  className={clsx(
                    'px-3 py-1.5 rounded text-sm font-medium transition-colors whitespace-nowrap',
                    selectedPreset === preset.id
                      ? 'bg-quanteon-primary text-white'
                      : 'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg'
                  )}
                  aria-pressed={selectedPreset === preset.id}
                  title={preset.description}
                >
                  {preset.name}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handleReset}
            className="px-3 py-1.5 text-sm font-medium text-quanteon-text-secondary hover:text-quanteon-error transition-colors flex items-center gap-1.5"
            title="Reset to defaults"
          >
            <RotateCcw className="w-4 h-4" />
            Reset
          </button>
          <ExportButton
            chartRef={null as any}
            filename="perturbation-config"
            onCustomExport={handleExport}
          />
        </div>
      </div>

      {/* Validation Summary */}
      {Object.keys(validationErrors).length > 0 && validationMode !== 'none' && (
        <motion.div
          initial={{ opacity: 0, height: 0 }}
          animate={{ opacity: 1, height: 'auto' }}
          className="mb-4 p-3 rounded-lg border bg-quanteon-error/10 border-quanteon-error/30"
        >
          <div className="flex items-center gap-2 text-sm">
            <span className="text-quanteon-error font-medium">
              {validationMode === 'strict' ? 'Validation Errors' : 'Warnings'}:
            </span>
            <span className="text-quanteon-text-secondary">
              {Object.entries(validationErrors).map(([id, msg]) => (
                <span key={id} className="font-mono mr-2">{id}: {msg}</span>
              ))}
            </span>
          </div>
        </motion.div>
      )}

      {/* Parameter Table */}
      <div
        className="overflow-x-auto rounded-lg border border-quanteon-border bg-quanteon-bg-elevated"
        style={{ maxHeight: config.height }}
        role="table"
        aria-label={ariaLabel}
      >
        <table className="w-full text-sm" style={{ minWidth: compact ? 700 : 900 }}>
          <thead className="sticky top-0 bg-quanteon-bg z-10">
            <tr className="border-b border-quanteon-border">
              <th className="w-10 px-3 py-3 text-center">
                <input
                  type="checkbox"
                  ref={(el) => {
                    if (el) el.indeterminate = expandedParams.size > 0 && expandedParams.size < initializedParams.length;
                  }}
                  checked={expandedParams.size === initializedParams.length && initializedParams.length > 0}
                  onChange={() => {
                    if (expandedParams.size === initializedParams.length) {
                      setExpandedParams(new Set());
                    } else {
                      setExpandedParams(new Set(initializedParams.map(p => p.variableId)));
                    }
                  }}
                  className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                  aria-label="Expand all"
                />
              </th>
              <th className="px-4 py-3 text-left font-medium text-quanteon-text-secondary">Parameter</th>
              <th className="px-4 py-3 text-right font-medium text-quanteon-text-secondary">Base Value</th>
              <th className="px-4 py-3 text-right font-medium text-quanteon-text-secondary">Allowed Range</th>
              <th className="px-4 py-3 text-right font-medium text-quanteon-text-secondary">Perturbation Range</th>
              <th className="px-4 py-3 text-right font-medium text-quanteon-text-secondary">Range %</th>
              {showDistributionSelector && (
                <th className="px-4 py-3 text-left font-medium text-quanteon-text-secondary">Distribution</th>
              )}
              <th className="w-10 px-3 py-3 text-center font-medium text-quanteon-text-secondary">Details</th>
            </tr>
          </thead>
          <tbody>
            {initializedParams.map((param, index) => (
              <motion.tr
                key={param.variableId}
                initial={{ opacity: 0, x: -20 }}
                animate={{ opacity: 1, x: 0 }}
                transition={{ delay: index * 0.03 }}
                className={clsx(
                  'border-b border-quanteon-border/50 transition-colors',
                  'hover:bg-quanteon-primary/5',
                  expandedParams.has(param.variableId) && 'bg-quanteon-primary/5',
                  validationErrors[param.variableId] && 'bg-quanteon-error/5'
                )}
              >
                <td className="px-3 py-3 text-center">
                  <input
                    type="checkbox"
                    checked={expandedParams.has(param.variableId)}
                    onChange={(e) => {
                      e.stopPropagation();
                      toggleExpanded(param.variableId);
                    }}
                    className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                    aria-label={`Expand ${param.variableName}`}
                  />
                </td>
                <td className="px-4 py-3 font-mono text-quanteon-text-primary">
                  {param.variableName}
                </td>
                <td className="px-4 py-3 text-right font-mono text-quanteon-text-primary">
                  {defaultFormatter(param.baseValue)}
                </td>
                <td className="px-4 py-3 text-right font-mono text-quanteon-text-muted text-sm">
                  [{defaultFormatter(param.minValue)}, {defaultFormatter(param.maxValue)}]
                </td>
                <td className="px-4 py-3">
                  <div className="flex items-center gap-2 justify-end">
                    {/* Min Input */}
                    <div className="relative">
                      <input
                        type="number"
                        value={param.currentMin}
                        onChange={(e) => handleParamChange(param.variableId, 'currentMin', parseFloat(e.target.value) || param.minValue)}
                        min={param.minValue}
                        max={param.currentMax - (param.step || 0.001)}
                        step={param.step}
                        className="w-28 px-2 py-1.5 bg-quanteon-bg border border-quanteon-border rounded text-quanteon-text-primary text-sm font-mono text-right focus:outline-none focus:ring-2 focus:ring-quanteon-primary"
                        aria-label="Minimum perturbation value"
                      />
                    </div>
                    <span className="text-quanteon-text-muted">to</span>
                    {/* Max Input */}
                    <div className="relative">
                      <input
                        type="number"
                        value={param.currentMax}
                        onChange={(e) => handleParamChange(param.variableId, 'currentMax', parseFloat(e.target.value) || param.maxValue)}
                        min={param.currentMin + (param.step || 0.001)}
                        max={param.maxValue}
                        step={param.step}
                        className="w-28 px-2 py-1.5 bg-quanteon-bg border border-quanteon-border rounded text-quanteon-text-primary text-sm font-mono text-right focus:outline-none focus:ring-2 focus:ring-quanteon-primary"
                        aria-label="Maximum perturbation value"
                      />
                    </div>
                  </div>
                  {/* Range Slider */}
                  <div className="mt-1.5 h-1.5 bg-quanteon-bg rounded-full relative overflow-hidden" style={{ minWidth: '200px' }}>
                    <div
                      className="absolute h-full rounded-full"
                      style={{
                        left: `${((param.currentMin - param.minValue) / (param.maxValue - param.minValue)) * 100}%`,
                        width: `${((param.currentMax - param.currentMin) / (param.maxValue - param.minValue)) * 100}%`,
                        background: `linear-gradient(90deg, ${QUANTEON_COLORS.primary}, ${QUANTEON_COLORS.primaryLight})`,
                      }}
                    />
                    {/* Min handle */}
                    <div
                      className="absolute top-1/2 -translate-y-1/2 w-3 h-3 rounded-full border-2 border-quanteon-primary bg-quanteon-bg"
                      style={{
                        left: `calc(${((param.currentMin - param.minValue) / (param.maxValue - param.minValue)) * 100}% - 6px)`,
                      }}
                      aria-hidden="true"
                    />
                    {/* Max handle */}
                    <div
                      className="absolute top-1/2 -translate-y-1/2 w-3 h-3 rounded-full border-2 border-quanteon-secondary bg-quanteon-bg"
                      style={{
                        left: `calc(${((param.currentMax - param.minValue) / (param.maxValue - param.minValue)) * 100}% - 6px)`,
                      }}
                      aria-hidden="true"
                    />
                  </div>
                </td>
                <td className="px-4 py-3 text-right font-mono font-medium text-quanteon-primary">
                  {getRangePercent(param).toFixed(1)}%
                </td>
                {showDistributionSelector && (
                  <td className="px-4 py-3">
                    <select
                      value={param.distribution ?? 'uniform'}
                      onChange={(e) => {
                        const updated = initializedParams.map(p =>
                          p.variableId === param.variableId ? { ...p, distribution: e.target.value as 'uniform' | 'normal' | 'triangular' } : p
                        );
                        onChange(updated);
                      }}
                      className="w-full px-2 py-1.5 bg-quanteon-bg border border-quanteon-border rounded text-quanteon-text-primary text-sm focus:outline-none focus:ring-2 focus:ring-quanteon-primary"
                    >
                      {DISTRIBUTION_OPTIONS.map(opt => (
                        <option key={opt.value} value={opt.value}>{opt.label}</option>
                      ))}
                    </select>
                  </td>
                )}
                <td className="px-3 py-3 text-center">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      toggleExpanded(param.variableId);
                    }}
                    className={clsx(
                      'p-1.5 rounded transition-colors',
                      expandedParams.has(param.variableId)
                        ? 'text-quanteon-primary bg-quanteon-primary/10'
                        : 'text-quanteon-text-muted hover:text-quanteon-text-primary hover:bg-quanteon-bg-elevated'
                    )}
                    aria-label={expandedParams.has(param.variableId) ? 'Collapse' : 'Expand'}
                    aria-expanded={expandedParams.has(param.variableId)}
                  >
                    {expandedParams.has(param.variableId) ? (
                      <ChevronUp className="w-5 h-5" />
                    ) : (
                      <ChevronDown className="w-5 h-5" />
                    )}
                  </button>
                </td>
              </motion.tr>
            ))}

            {initializedParams.length === 0 && (
              <tr>
                <td colSpan={showDistributionSelector ? 8 : 7} className="px-4 py-8 text-center text-quanteon-text-muted">
                  No parameters configured
                </td>
              </tr>
            )}
          </tbody>
        </table>

        {/* Expanded Row Details */}
        <AnimatePresence>
          {initializedParams
            .filter(p => expandedParams.has(p.variableId))
            .map(param => (
              <motion.tr
                key={`expanded-${param.variableId}`}
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: 'auto' }}
                exit={{ opacity: 0, height: 0 }}
              >
                <td colSpan={showDistributionSelector ? 8 : 7} className="px-4 py-4">
                  <div className="bg-quanteon-bg border-t border-quanteon-border/50 rounded-b-lg p-4">
                    <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
                      <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                        <p className="text-quanteon-text-secondary text-xs mb-1">Variable ID</p>
                        <p className="text-quanteon-text-primary font-mono text-sm">{param.variableId}</p>
                      </div>
                      <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                        <p className="text-quanteon-text-secondary text-xs mb-1">Distribution</p>
                        <p className="text-quanteon-text-primary font-mono text-sm capitalize">{param.distribution ?? 'uniform'}</p>
                      </div>
                      <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                        <p className="text-quanteon-text-secondary text-xs mb-1">Perturbation Width</p>
                        <p className="text-quanteon-text-primary font-mono text-sm">{defaultFormatter(param.currentMax - param.currentMin)}</p>
                      </div>
                      <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                        <p className="text-quanteon-text-secondary text-xs mb-1">Relative Range</p>
                        <p className="text-quanteon-primary font-mono text-sm">{getRangePercent(param).toFixed(1)}%</p>
                      </div>
                      {param.distribution === 'normal' && param.distributionParams && (
                        <>
                          <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                            <p className="text-quanteon-text-secondary text-xs mb-1">Std Deviation</p>
                            <p className="text-quanteon-text-primary font-mono text-sm">{defaultFormatter(param.distributionParams.stdDev ?? 1)}</p>
                          </div>
                        </>
                      )}
                      {param.distribution === 'triangular' && param.distributionParams && (
                        <>
                          <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                            <p className="text-quanteon-text-secondary text-xs mb-1">Mode</p>
                            <p className="text-quanteon-text-primary font-mono text-sm">{defaultFormatter(param.distributionParams.mode ?? param.baseValue)}</p>
                          </div>
                        </>
                      )}
                    </div>
                  </div>
                </td>
              </motion.tr>
            ))}
        </AnimatePresence>
      </div>

      {/* Summary Stats */}
      <div className="mt-4 grid grid-cols-2 md:grid-cols-5 gap-3 text-sm">
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Total Parameters</p>
          <p className="text-quanteon-text-primary font-mono font-semibold">{initializedParams.length}</p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Expanded</p>
          <p className="text-quanteon-text-primary font-mono font-semibold">{expandedParams.size}</p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Avg Range %</p>
          <p className="text-quanteon-primary font-mono font-semibold">
            {initializedParams.length > 0
              ? (initializedParams.reduce((sum, p) => sum + getRangePercent(p), 0) / initializedParams.length).toFixed(1)
              : 0}%
          </p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Validation</p>
          <p className={clsx(
            'font-mono font-semibold',
            Object.keys(validationErrors).length === 0 ? 'text-quanteon-secondary' : 'text-quanteon-error'
          )}>
            {Object.keys(validationErrors).length === 0 ? 'Pass' : 'Fail'}
          </p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Applied Preset</p>
          <p className="text-quanteon-text-primary font-mono font-semibold text-xs">
            {selectedPreset ? presets.find(p => p.id === selectedPreset)?.name ?? selectedPreset : 'Custom'}
          </p>
        </div>
      </div>
    </motion.div>
  );
};

export default ParameterPerturbation;