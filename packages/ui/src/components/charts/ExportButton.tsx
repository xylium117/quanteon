/**
 * Export Button Component for Charts
 * Provides PNG/SVG export functionality with keyboard accessibility
 */

import { useRef, useCallback, useState } from 'react';
import { Download, MoreHorizontal } from 'lucide-react';
import { exportChartAsPNG, exportChartAsSVG } from './chartUtils';
import clsx from 'clsx';

interface ExportButtonProps {
  chartRef?: React.RefObject<SVGSVGElement | null>;
  containerRef?: React.RefObject<HTMLDivElement | null>;
  filename?: string;
  className?: string;
  onCustomExport?: (format: 'png' | 'svg') => void;
  'aria-label'?: string;
}

export const ExportButton: React.FC<ExportButtonProps> = ({
  chartRef,
  containerRef,
  filename = 'chart',
  className,
  'aria-label': ariaLabel = 'Export chart',
}) => {
  const dropdownRef = useRef<HTMLDivElement>(null);
  const [isOpen, setIsOpen] = useState(false);

  const handleExport = useCallback(
    async (format: 'png' | 'svg') => {
      const svg = chartRef?.current || containerRef?.current?.querySelector('svg');
      if (!svg) return;

      try {
        if (format === 'svg') {
          exportChartAsSVG(svg, { filename: `${filename}.svg`, format: 'svg' });
        } else {
          await exportChartAsPNG(svg, { filename: `${filename}.png`, format: 'png' });
        }
      } catch (error) {
        console.error(`Failed to export as ${format.toUpperCase()}:`, error);
      }
    },
    [chartRef, containerRef, filename]
  );

  const handleKeyDown = useCallback(
    (event: React.KeyboardEvent) => {
      if (event.key === 'Escape') {
        setIsOpen(false);
        dropdownRef.current?.querySelector('button')?.focus();
      }
    },
    []
  );

  const handleClickOutside = useCallback(
    (event: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setIsOpen(false);
      }
    },
    []
  );

  // Note: In a real app, you'd use a portal or proper dropdown library
  // This is a simplified version for demonstration

  return (
    <div
      ref={dropdownRef}
      className={clsx('relative inline-block', className)}
      onKeyDown={handleKeyDown}
      onMouseLeave={() => setIsOpen(false)}
    >
      <button
        type="button"
        className={clsx(
          'flex items-center gap-2 px-3 py-1.5 rounded-xl',
          'glass-panel border border-quanteon-border',
          'text-quanteon-text-secondary hover:text-quanteon-text-primary',
          'hover:border-quanteon-primary/60 hover:shadow-[0_0_12px_rgba(var(--quanteon-primary-rgb),0.25)]',
          'transition-all duration-200',
          'focus:outline-none focus:ring-2 focus:ring-quanteon-primary',
          'text-xs sm:text-sm font-medium'
        )}
        aria-label={ariaLabel}
        aria-expanded={isOpen}
        aria-haspopup="menu"
        onClick={() => setIsOpen((prev) => !prev)}
      >
        <Download className="w-4 h-4" aria-hidden="true" />
        <span>Export</span>
        <MoreHorizontal className="w-4 h-4" aria-hidden="true" />
      </button>

      {isOpen && (
        <>
          <div
            className="fixed inset-0 z-40"
            onClick={() => setIsOpen(false)}
            aria-hidden="true"
          />
          <div
            className="absolute right-0 top-full z-50 mt-1 min-w-[140px]"
            role="menu"
            aria-label="Export options"
          >
            <div
              className="bg-quanteon-bg-elevated border border-quanteon-border rounded-lg shadow-lg overflow-hidden"
            >
              <button
                type="button"
                role="menuitem"
                className={clsx(
                  'w-full px-4 py-2 text-left flex items-center gap-3',
                  'text-quanteon-text-primary hover:bg-quanteon-primary/10',
                  'transition-colors duration-150',
                  'focus:outline-none focus:bg-quanteon-primary/10'
                )}
                onClick={() => {
                  handleExport('svg');
                  setIsOpen(false);
                }}
              >
                <svg
                  className="w-5 h-5 text-quanteon-secondary"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={1.5}
                    d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
                  />
                </svg>
                <span>Save as SVG</span>
              </button>
              <button
                type="button"
                role="menuitem"
                className={clsx(
                  'w-full px-4 py-2 text-left flex items-center gap-3',
                  'text-quanteon-text-primary hover:bg-quanteon-primary/10',
                  'transition-colors duration-150',
                  'focus:outline-none focus:bg-quanteon-primary/10'
                )}
                onClick={() => {
                  handleExport('png');
                  setIsOpen(false);
                }}
              >
                <svg
                  className="w-5 h-5 text-quanteon-highlight"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={1.5}
                    d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
                  />
                </svg>
                <span>Save as PNG</span>
              </button>
            </div>
          </div>
        </>
      )}
    </div>
  );
};

export default ExportButton;