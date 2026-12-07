/**
 * SensitivityTable - Ranked parameters with sensitivity metrics
 * Features: sortable columns, pagination, row selection, inline charts, export
 */

import { useMemo, useRef, useCallback, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  SensitivityResult,
  QUANTEON_COLORS,
  defaultFormatter,
  percentFormatter,
  mergeChartConfig,
  createChartAriaProps,
  createChartDescription,
  useContainerSize,
  BaseChartProps,
  getDivergingColor,
} from '../charts/chartUtils';
import { ExportButton } from '../charts/ExportButton';
import clsx from 'clsx';
import { ArrowUp, ArrowDown, ChevronLeft, ChevronRight, ChevronUp, ChevronDown, Download, Search, Filter } from 'lucide-react';

export interface SensitivityTableProps extends BaseChartProps {
  data: SensitivityResult[];
  sortable?: boolean;
  pageSize?: number;
  showVarianceBars?: boolean;
  showCorrelationBars?: boolean;
  filterable?: boolean;
  onRowSelect?: (row: SensitivityResult, selected: boolean) => void;
  selectedRows?: Set<string>;
  animationDuration?: number;
}

type SortField = 'variableName' | 'correlation' | 'rankCorrelation' | 'varianceContribution';
type SortDirection = 'asc' | 'desc';

export const SensitivityTable: React.FC<SensitivityTableProps> = ({
  data,
  sortable = true,
  pageSize = 15,
  showVarianceBars = true,
  showCorrelationBars = true,
  filterable = true,
  onRowSelect,
  selectedRows = new Set(),
  width,
  height = 500,
  margin,
  animationDuration = 300,
  className,
  'aria-label': ariaLabel = 'Sensitivity analysis results table',
  'aria-describedby': ariaDescribedBy,
  onExport,
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [sortField, setSortField] = useState<SortField>('varianceContribution');
  const [sortDirection, setSortDirection] = useState<SortDirection>('desc');
  const [currentPage, setCurrentPage] = useState(1);
  const [filterText, setFilterText] = useState('');
  const [expandedRow, setExpandedRow] = useState<string | null>(null);

  // Filter and sort data
  const processedData = useMemo(() => {
    let result = [...data];

    // Filter
    if (filterText) {
      const lowerFilter = filterText.toLowerCase();
      result = result.filter(
        (row) =>
          row.variableName.toLowerCase().includes(lowerFilter) ||
          row.variableId.toLowerCase().includes(lowerFilter)
      );
    }

    // Sort
    if (sortable) {
      result.sort((a, b) => {
        let aVal: number | string = a[sortField];
        let bVal: number | string = b[sortField];

        if (sortField === 'variableName') {
          aVal = (aVal as string).toLowerCase();
          bVal = (bVal as string).toLowerCase();
        }

        if (aVal < bVal) return sortDirection === 'asc' ? -1 : 1;
        if (aVal > bVal) return sortDirection === 'asc' ? 1 : -1;
        return 0;
      });
    }

    return result;
  }, [data, filterText, sortField, sortDirection, sortable]);

  // Pagination
  const totalPages = Math.ceil(processedData.length / pageSize);
  const paginatedData = useMemo(() => {
    const start = (currentPage - 1) * pageSize;
    return processedData.slice(start, start + pageSize);
  }, [processedData, currentPage, pageSize]);

  const maxVariance = useMemo(() =>
    Math.max(...data.map(d => d.varianceContribution), 1),
    [data]
  );

  const maxCorrelation = useMemo(() =>
    Math.max(...data.map(d => Math.abs(d.correlation)), 1),
    [data]
  );

  const handleExport = useCallback(
    (format: 'png' | 'svg') => {
      // For table, we'll export as CSV
      if (format === 'svg') format = 'png'; // fallback
      const csv = [
        ['Variable', 'Correlation', 'Rank Correlation', 'Variance Contribution (%)'].join(','),
        ...processedData.map(row =>
          [row.variableName, row.correlation.toFixed(4), row.rankCorrelation.toFixed(4), row.varianceContribution].join(',')
        ),
      ].join('\n');

      const blob = new Blob([csv], { type: 'text/csv;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = 'sensitivity-table.csv';
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      URL.revokeObjectURL(url);
    },
    [processedData]
  );

  const handleSort = (field: SortField) => {
    if (!sortable) return;
    if (sortField === field) {
      setSortDirection(d => d === 'asc' ? 'desc' : 'asc');
    } else {
      setSortField(field);
      setSortDirection('desc');
    }
  };

  const handleRowClick = (row: SensitivityResult) => {
    const isSelected = selectedRows.has(row.variableId);
    onRowSelect?.(row, !isSelected);
    setExpandedRow(prev => prev === row.variableId ? null : row.variableId);
  };

  const description = useMemo(
    () =>
      createChartDescription(
        'Sensitivity table',
        processedData.length,
        `Showing ${processedData.length} parameters ranked by ${sortField}. Page ${currentPage} of ${totalPages}.`
      ),
    [processedData.length, sortField, currentPage, totalPages]
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  const renderSortIcon = (field: SortField) => {
    if (sortField !== field) return (
      <svg className="w-4 h-4 text-quanteon-text-muted" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M7 16V4m0 0L3 8m4-4l4 4m6 0v12m0 0l4-4m-4 4l-4-4" />
      </svg>
    );
    return sortDirection === 'asc' ? (
      <ArrowUp className="w-4 h-4 text-quanteon-primary" />
    ) : (
      <ArrowDown className="w-4 h-4 text-quanteon-primary" />
    );
  };

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      className={clsx('w-full', className)}
      {...createChartAriaProps(ariaLabel, description, 'sensitivity-table')}
    >
      <div className="flex items-center justify-between mb-4 flex-wrap gap-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">Sensitivity Results</h3>
          {filterable && (
            <div className="relative">
              <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-quanteon-text-muted" />
              <input
                type="text"
                placeholder="Filter variables..."
                value={filterText}
                onChange={(e) => {
                  setFilterText(e.target.value);
                  setCurrentPage(1);
                }}
                className="bg-quanteon-bg-elevated border border-quanteon-border pl-10 pr-4 py-2 rounded-lg text-sm text-quanteon-text-primary placeholder-quanteon-text-muted focus:outline-none focus:ring-2 focus:ring-quanteon-primary w-64"
              />
            </div>
          )}
        </div>
        <div className="flex items-center gap-2">
          <ExportButton
            chartRef={null as any}
            filename="sensitivity-table"
            onCustomExport={handleExport}
          />
        </div>
      </div>

      {/* Table */}
      <div
        className="overflow-x-auto rounded-lg border border-quanteon-border bg-quanteon-bg-elevated"
        style={{ maxHeight: config.height }}
        role="table"
        aria-label={ariaLabel}
      >
        <table className="w-full text-sm" style={{ minWidth: 800 }}>
          <thead className="sticky top-0 bg-quanteon-bg z-10">
            <tr className="border-b border-quanteon-border">
              <th className="w-10 px-3 py-3 text-center">
                <input
                  type="checkbox"
                  ref={(el) => {
                    if (el) el.indeterminate = selectedRows.size > 0 && selectedRows.size < paginatedData.length;
                  }}
                  checked={selectedRows.size === paginatedData.length && paginatedData.length > 0}
                  onChange={() => {
                    if (selectedRows.size === paginatedData.length) {
                      paginatedData.forEach(r => onRowSelect?.(r, false));
                    } else {
                      paginatedData.forEach(r => onRowSelect?.(r, true));
                    }
                  }}
                  className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                  aria-label="Select all"
                />
              </th>
              <th
                className="px-4 py-3 text-left font-medium text-quanteon-text-secondary cursor-pointer hover:text-quanteon-text-primary transition-colors select-none"
                onClick={() => handleSort('variableName')}
                style={{ userSelect: 'none' }}
              >
                <div className="flex items-center gap-2">
                  Variable
                  {renderSortIcon('variableName')}
                </div>
              </th>
              <th
                className="px-4 py-3 text-right font-medium text-quanteon-text-secondary cursor-pointer hover:text-quanteon-text-primary transition-colors select-none"
                onClick={() => handleSort('correlation')}
                style={{ userSelect: 'none' }}
              >
                <div className="flex items-center gap-2 justify-end">
                  Correlation
                  {renderSortIcon('correlation')}
                </div>
              </th>
              <th
                className="px-4 py-3 text-right font-medium text-quanteon-text-secondary cursor-pointer hover:text-quanteon-text-primary transition-colors select-none"
                onClick={() => handleSort('rankCorrelation')}
                style={{ userSelect: 'none' }}
              >
                <div className="flex items-center gap-2 justify-end">
                  Rank Corr.
                  {renderSortIcon('rankCorrelation')}
                </div>
              </th>
              <th
                className="px-4 py-3 text-right font-medium text-quanteon-text-secondary cursor-pointer hover:text-quanteon-text-primary transition-colors select-none"
                onClick={() => handleSort('varianceContribution')}
                style={{ userSelect: 'none' }}
              >
                <div className="flex items-center gap-2 justify-end">
                  Variance %
                  {renderSortIcon('varianceContribution')}
                </div>
              </th>
              <th className="w-10 px-3 py-3 text-center font-medium text-quanteon-text-secondary">
                Details
              </th>
            </tr>
          </thead>
          <tbody>
            {paginatedData.map((row, index) => (
              <motion.tr
                key={row.variableId}
                initial={{ opacity: 0, x: -20 }}
                animate={{ opacity: 1, x: 0 }}
                transition={{ delay: index * 0.03 }}
                className={clsx(
                  'border-b border-quanteon-border/50 transition-colors',
                  'hover:bg-quanteon-primary/5',
                  selectedRows.has(row.variableId) && 'bg-quanteon-primary/10',
                  expandedRow === row.variableId && 'bg-quanteon-primary/5'
                )}
                onClick={() => handleRowClick(row)}
                style={{ cursor: 'pointer' }}
              >
                <td className="px-3 py-3 text-center">
                  <input
                    type="checkbox"
                    checked={selectedRows.has(row.variableId)}
                    onChange={(e) => {
                      e.stopPropagation();
                      onRowSelect?.(row, e.target.checked);
                    }}
                    className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                  />
                </td>
                <td className="px-4 py-3 font-mono text-quanteon-text-primary">
                  {row.variableName}
                </td>
                <td className="px-4 py-3 text-right">
                  <div className="flex items-center justify-end gap-2">
                    <span className={clsx(
                      'font-mono font-medium',
                      row.correlation > 0 ? 'text-quanteon-secondary' :
                      row.correlation < 0 ? 'text-quanteon-error' : 'text-quanteon-text-muted'
                    )}>
                      {row.correlation.toFixed(4)}
                    </span>
                    {showCorrelationBars && (
                      <div
                        className="w-24 h-2 bg-quanteon-bg rounded overflow-hidden"
                        style={{ minWidth: '96px' }}
                      >
                        <div
                          className="h-full rounded"
                          style={{
                            width: `${(Math.abs(row.correlation) / maxCorrelation) * 100}%`,
                            background: row.correlation > 0
                              ? `linear-gradient(90deg, ${QUANTEON_COLORS.secondary}, ${QUANTEON_COLORS.secondaryLight})`
                              : `linear-gradient(90deg, ${QUANTEON_COLORS.error}, ${QUANTEON_COLORS.errorLight})`,
                          }}
                        />
                      </div>
                    )}
                  </div>
                </td>
                <td className="px-4 py-3 text-right">
                  <div className="flex items-center justify-end gap-2">
                    <span className={clsx(
                      'font-mono font-medium',
                      row.rankCorrelation > 0 ? 'text-quanteon-secondary' :
                      row.rankCorrelation < 0 ? 'text-quanteon-error' : 'text-quanteon-text-muted'
                    )}>
                      {row.rankCorrelation.toFixed(4)}
                    </span>
                    {showCorrelationBars && (
                      <div
                        className="w-24 h-2 bg-quanteon-bg rounded overflow-hidden"
                        style={{ minWidth: '96px' }}
                      >
                        <div
                          className="h-full rounded"
                          style={{
                            width: `${(Math.abs(row.rankCorrelation) / maxCorrelation) * 100}%`,
                            background: row.rankCorrelation > 0
                              ? `linear-gradient(90deg, ${QUANTEON_COLORS.highlight}, ${QUANTEON_COLORS.highlightLight})`
                              : `linear-gradient(90deg, ${QUANTEON_COLORS.warning}, ${QUANTEON_COLORS.warningLight})`,
                          }}
                        />
                      </div>
                    )}
                  </div>
                </td>
                <td className="px-4 py-3 text-right">
                  <div className="flex items-center justify-end gap-2">
                    <span className="font-mono font-semibold text-quanteon-primary">
                      {row.varianceContribution}%
                    </span>
                    {showVarianceBars && (
                      <div
                        className="w-28 h-2 bg-quanteon-bg rounded overflow-hidden"
                        style={{ minWidth: '112px' }}
                      >
                        <div
                          className="h-full rounded"
                          style={{
                            width: `${(row.varianceContribution / maxVariance) * 100}%`,
                            background: `linear-gradient(90deg, ${QUANTEON_COLORS.primary}, ${QUANTEON_COLORS.primaryLight})`,
                          }}
                        />
                      </div>
                    )}
                  </div>
                </td>
                <td className="px-3 py-3 text-center">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      setExpandedRow(prev => prev === row.variableId ? null : row.variableId);
                    }}
                    className={clsx(
                      'p-1.5 rounded transition-colors',
                      expandedRow === row.variableId
                        ? 'text-quanteon-primary bg-quanteon-primary/10'
                        : 'text-quanteon-text-muted hover:text-quanteon-text-primary hover:bg-quanteon-bg-elevated'
                    )}
                    aria-label={expandedRow === row.variableId ? 'Collapse' : 'Expand'}
                    aria-expanded={expandedRow === row.variableId}
                  >
                    {expandedRow === row.variableId ? (
                      <ChevronUp className="w-5 h-5" />
                    ) : (
                      <ChevronDown className="w-5 h-5" />
                    )}
                  </button>
                </td>
              </motion.tr>
            ))}

            {paginatedData.length === 0 && (
              <tr>
                <td colSpan={7} className="px-4 py-8 text-center text-quanteon-text-muted">
                  No sensitivity results found
                </td>
              </tr>
            )}
          </tbody>
        </table>

        {/* Expanded Row Details */}
        <AnimatePresence>
          {expandedRow && paginatedData.find(r => r.variableId === expandedRow) && (
            <motion.tr
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: 'auto' }}
              exit={{ opacity: 0, height: 0 }}
            >
              <td colSpan={7} className="px-4 py-4">
                <div className="bg-quanteon-bg border-t border-quanteon-border/50 rounded-b-lg p-4">
                  {(() => {
                    const row = paginatedData.find(r => r.variableId === expandedRow)!;
                    const tornadoData = row.tornadoData?.[0];
                    return (
                      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                          <p className="text-quanteon-text-secondary text-xs mb-1">Variable ID</p>
                          <p className="text-quanteon-text-primary font-mono text-sm">{row.variableId}</p>
                        </div>
                        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                          <p className="text-quanteon-text-secondary text-xs mb-1">Correlation (Pearson)</p>
                          <p className="text-quanteon-text-primary font-mono text-sm">{row.correlation.toFixed(4)}</p>
                        </div>
                        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                          <p className="text-quanteon-text-secondary text-xs mb-1">Rank Correlation (Spearman)</p>
                          <p className="text-quanteon-text-primary font-mono text-sm">{row.rankCorrelation.toFixed(4)}</p>
                        </div>
                        {tornadoData && (
                          <>
                            <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                              <p className="text-quanteon-text-secondary text-xs mb-1">Tornado Low Value</p>
                              <p className="text-quanteon-error font-mono text-sm">{defaultFormatter(tornadoData.lowValue)}</p>
                            </div>
                            <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                              <p className="text-quanteon-text-secondary text-xs mb-1">Tornado High Value</p>
                              <p className="text-quanteon-secondary font-mono text-sm">{defaultFormatter(tornadoData.highValue)}</p>
                            </div>
                            <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                              <p className="text-quanteon-text-secondary text-xs mb-1">Impact</p>
                              <p className="text-quanteon-highlight font-mono text-sm">{defaultFormatter(tornadoData.impact)}</p>
                            </div>
                          </>
                        )}
                        {row.sobolIndex !== undefined && (
                          <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                            <p className="text-quanteon-text-secondary text-xs mb-1">Sobol Index</p>
                            <p className="text-quanteon-text-primary font-mono text-sm">{row.sobolIndex.toFixed(4)}</p>
                          </div>
                        )}
                      </div>
                    );
                  })()}
                </div>
              </td>
            </motion.tr>
          )}
        </AnimatePresence>
      </div>

      {/* Pagination */}
      {totalPages > 1 && (
        <div className="flex items-center justify-between mt-4 pt-4 border-t border-quanteon-border">
          <div className="text-sm text-quanteon-text-secondary">
            Showing {(currentPage - 1) * pageSize + 1} to {Math.min(currentPage * pageSize, processedData.length)} of {processedData.length} results
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setCurrentPage(p => Math.max(1, p - 1))}
              disabled={currentPage === 1}
              className={clsx(
                'p-2 rounded-lg border border-quanteon-border bg-quanteon-bg-elevated',
                'text-quanteon-text-secondary hover:text-quanteon-text-primary',
                'disabled:opacity-50 disabled:cursor-not-allowed',
                'transition-colors'
              )}
              aria-label="Previous page"
            >
              <ChevronLeft className="w-5 h-5" />
            </button>
            {Array.from({ length: Math.min(5, totalPages) }, (_, i) => {
              let pageNum: number;
              if (totalPages <= 5) {
                pageNum = i + 1;
              } else if (currentPage <= 3) {
                pageNum = i + 1;
              } else if (currentPage >= totalPages - 2) {
                pageNum = totalPages - 4 + i;
              } else {
                pageNum = currentPage - 2 + i;
              }
              return (
                <button
                  key={pageNum}
                  type="button"
                  onClick={() => setCurrentPage(pageNum)}
                  className={clsx(
                    'w-8 h-8 rounded-lg font-medium transition-colors',
                    currentPage === pageNum
                      ? 'bg-quanteon-primary text-white'
                      : 'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-elevated'
                  )}
                  aria-label={`Page ${pageNum}`}
                  aria-current={currentPage === pageNum ? 'page' : undefined}
                >
                  {pageNum}
                </button>
              );
            })}
            <button
              type="button"
              onClick={() => setCurrentPage(p => Math.min(totalPages, p + 1))}
              disabled={currentPage === totalPages}
              className={clsx(
                'p-2 rounded-lg border border-quanteon-border bg-quanteon-bg-elevated',
                'text-quanteon-text-secondary hover:text-quanteon-text-primary',
                'disabled:opacity-50 disabled:cursor-not-allowed',
                'transition-colors'
              )}
              aria-label="Next page"
            >
              <ChevronRight className="w-5 h-5" />
            </button>
          </div>
        </div>
      )}

      {/* Summary Stats */}
      <div className="mt-4 grid grid-cols-2 md:grid-cols-4 gap-3 text-sm">
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Total Parameters</p>
          <p className="text-quanteon-text-primary font-mono font-semibold">{data.length}</p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Filtered</p>
          <p className="text-quanteon-text-primary font-mono font-semibold">{processedData.length}</p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Top Variance</p>
          <p className="text-quanteon-primary font-mono font-semibold">{data[0]?.varianceContribution ?? 0}%</p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">Max |Correlation|</p>
          <p className="text-quanteon-text-primary font-mono font-semibold">
            {Math.max(...data.map(d => Math.abs(d.correlation))).toFixed(3)}
          </p>
        </div>
      </div>
    </motion.div>
  );
};

export default SensitivityTable;