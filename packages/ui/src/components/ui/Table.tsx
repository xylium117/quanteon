import React, {
  forwardRef,
  useState,
  useRef,
  useEffect,
  useMemo,
  useCallback,
  type HTMLAttributes,
  type ReactNode,
  type CSSProperties,
} from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { cn } from '@/utils/cn';
import { ChevronUp, ChevronDown, ChevronsUpDown, GripVertical, Check, Minus } from 'lucide-react';

export type SortDirection = 'asc' | 'desc' | null;

export interface Column<T = any> {
  key: string;
  header: ReactNode;
  accessor?: string | ((row: T) => ReactNode);
  cell?: (row: T, index: number) => ReactNode;
  width?: string | number;
  minWidth?: string | number;
  maxWidth?: string | number;
  align?: 'left' | 'center' | 'right';
  sortable?: boolean;
  resizable?: boolean;
  sticky?: 'left' | 'right';
  renderHeader?: (column: Column<T>) => ReactNode;
}

export interface TableRowSelection {
  mode: 'single' | 'multiple';
  selectedKeys: Set<string>;
  onSelectionChange: (keys: Set<string>) => void;
  getRowKey: (row: any) => string;
}

export interface TableProps<T = any> extends HTMLAttributes<HTMLDivElement> {
  columns: Column<T>[];
  data: T[];
  rowKey: string | ((row: T) => string);
  selection?: TableRowSelection;
  sortColumn?: string;
  sortDirection?: SortDirection;
  onSort?: (column: string, direction: SortDirection) => void;
  onRowClick?: (row: T, index: number) => void;
  striped?: boolean;
  hoverable?: boolean;
  bordered?: boolean;
  compact?: boolean;
  loading?: boolean;
  emptyMessage?: ReactNode;
  virtualized?: boolean;
  rowHeight?: number;
  overscan?: number;
  className?: string;
}

interface TableHeaderProps<T = any> extends HTMLAttributes<HTMLTableSectionElement> {
  columns: Column<T>[];
  data?: T[];
  sortColumn?: string;
  sortDirection?: SortDirection;
  onSort?: (column: string, direction: SortDirection) => void;
  selection?: TableRowSelection;
  onResizeStart?: (columnKey: string, startX: number, startWidth: number) => void;
  compact?: boolean;
}

interface TableBodyProps<T = any> extends HTMLAttributes<HTMLTableSectionElement> {
  columns: Column<T>[];
  data: T[];
  rowKey: string | ((row: T) => string);
  selection?: TableRowSelection;
  onRowClick?: (row: T, index: number) => void;
  striped?: boolean;
  hoverable?: boolean;
  compact?: boolean;
  emptyMessage?: ReactNode;
}

interface TableRowProps<T = any> extends HTMLAttributes<HTMLTableRowElement> {
  row: T;
  index: number;
  columns: Column<T>[];
  rowKey: string | ((row: T) => string);
  selected?: boolean;
  onClick?: () => void;
  onSelectionChange?: (selected: boolean) => void;
  striped?: boolean;
  hoverable?: boolean;
  compact?: boolean;
}

interface TableCellProps extends HTMLAttributes<HTMLTableCellElement> {
  column: Column<any>;
  row: any;
  index: number;
  compact?: boolean;
}

interface VirtualizedTableProps<T = any> extends Omit<TableProps<T>, 'virtualized'> {
  height: number;
  itemHeight: number;
  overscan?: number;
}

const SORT_ICONS = {
  asc: ChevronUp,
  desc: ChevronDown,
  null: ChevronsUpDown,
};

export const Table = forwardRef<HTMLDivElement, TableProps>(
  (
    {
      columns,
      data,
      rowKey,
      selection,
      sortColumn,
      sortDirection,
      onSort,
      onRowClick,
      striped = false,
      hoverable = true,
      bordered = true,
      compact = false,
      loading = false,
      emptyMessage = 'No data available',
      virtualized = false,
      rowHeight = 48,
      overscan = 5,
      className,
      children,
      ...props
    },
    ref,
  ) => {
    const [columnWidths, setColumnWidths] = useState<Record<string, number>>({});
    const [isResizing, setIsResizing] = useState<{ columnKey: string; startX: number; startWidth: number } | null>(null);
    const tableRef = useRef<HTMLTableElement>(null);
    const containerRef = useRef<HTMLDivElement>(null);

    const getRowKey = useCallback(
      (row: any) => (typeof rowKey === 'function' ? rowKey(row) : (row as any)[rowKey]),
      [rowKey],
    );

    const handleResizeStart = useCallback((columnKey: string, startX: number, startWidth: number) => {
      setIsResizing({ columnKey, startX, startWidth });
    }, []);

    useEffect(() => {
      const handleMouseMove = (e: MouseEvent) => {
        if (!isResizing) return;
        const newWidth = Math.max(50, isResizing.startWidth + (e.clientX - isResizing.startX));
        setColumnWidths((prev) => ({ ...prev, [isResizing.columnKey]: newWidth }));
      };

      const handleMouseUp = () => {
        setIsResizing(null);
      };

      if (isResizing) {
        document.addEventListener('mousemove', handleMouseMove);
        document.addEventListener('mouseup', handleMouseUp);
      }

      return () => {
        document.removeEventListener('mousemove', handleMouseMove);
        document.removeEventListener('mouseup', handleMouseUp);
      };
    }, [isResizing]);

    const sortedColumns = useMemo(() => {
      return columns.map((col) => ({
        ...col,
        width: columnWidths[col.key] || col.width,
      }));
    }, [columns, columnWidths]);

    if (virtualized) {
      return (
        <VirtualizedTable
          ref={ref}
          columns={sortedColumns}
          data={data}
          rowKey={rowKey}
          selection={selection}
          sortColumn={sortColumn}
          sortDirection={sortDirection}
          onSort={onSort}
          onRowClick={onRowClick}
          striped={striped}
          hoverable={hoverable}
          compact={compact}
          loading={loading}
          emptyMessage={emptyMessage}
          height={typeof props.style === 'object' && props.style && 'height' in props.style
            ? (props.style as CSSProperties).height as number
            : 400}
          itemHeight={rowHeight}
          overscan={overscan}
          className={className}
          {...props}
        />
      );
    }

    return (
      <div
        ref={containerRef}
        className={cn('overflow-auto rounded-lg border border-quanteon-border bg-quanteon-bg-secondary', className)}
        {...props}
      >
        {loading && (
          <div className="absolute inset-0 bg-quanteon-bg-secondary/80 flex items-center justify-center z-10">
            <div className="animate-spin rounded-full h-8 w-8 border-2 border-quanteon-primary border-t-transparent" />
          </div>
        )}
        <table ref={tableRef} className="w-full border-collapse" role="grid">
          <TableHeader
            columns={sortedColumns}
            sortColumn={sortColumn}
            sortDirection={sortDirection}
            onSort={onSort}
            selection={selection}
            onResizeStart={handleResizeStart}
            compact={compact}
          />
          <TableBody
            columns={sortedColumns}
            data={data}
            rowKey={getRowKey}
            selection={selection}
            onRowClick={onRowClick}
            striped={striped}
            hoverable={hoverable}
            compact={compact}
            emptyMessage={emptyMessage}
          />
        </table>
        {isResizing && (
          <div
            className="fixed top-0 left-0 w-full h-full cursor-col-resize z-50"
            style={{ background: 'transparent' }}
          />
        )}
      </div>
    );
  },
);

Table.displayName = 'Table';

const TableHeader = forwardRef<HTMLTableSectionElement, TableHeaderProps>(
  (
    { columns, data = [], sortColumn, sortDirection, onSort, selection, onResizeStart, compact, ...props },
    ref,
  ) => (
    <thead ref={ref} className="bg-quanteon-bg-elevated/50 sticky top-0 z-10" {...props}>
      <tr className="border-b border-quanteon-border">
        {selection && (
          <th
            className={cn(
              'px-4 py-3 text-left w-12',
              compact && 'py-2',
            )}
          >
            <Checkbox
              checked={selection.selectedKeys.size === data.length && data.length > 0}
              indeterminate={selection.selectedKeys.size > 0 && selection.selectedKeys.size < data.length}
              onChange={(checked) => {
                if (checked) {
                  selection.onSelectionChange(new Set(data.map(selection.getRowKey)));
                } else {
                  selection.onSelectionChange(new Set());
                }
              }}
              aria-label="Select all rows"
            />
          </th>
        )}
        {columns.map((column) => (
          <th
            key={column.key}
            className={cn(
              'px-4 py-3 text-left font-medium text-quanteon-text-secondary',
              'whitespace-nowrap',
              'select-none',
              column.align === 'center' && 'text-center',
              column.align === 'right' && 'text-right',
              column.sticky === 'left' && 'sticky left-0 z-10 bg-quanteon-bg-elevated',
              column.sticky === 'right' && 'sticky right-0 z-10 bg-quanteon-bg-elevated',
              compact && 'py-2',
              column.resizable && 'cursor-col-resize relative',
            )}
            style={{
              width: column.width,
              minWidth: column.minWidth,
              maxWidth: column.maxWidth,
            } as CSSProperties}
          >
            <div className="flex items-center gap-2">
              {column.renderHeader ? column.renderHeader(column) : column.header}
              {column.sortable && (
                <button
                  type="button"
                  onClick={() => {
                    const newDirection = sortColumn === column.key
                      ? sortDirection === 'asc'
                        ? 'desc'
                        : 'asc'
                      : 'asc';
                    onSort?.(column.key, newDirection);
                  }}
                  className={cn(
                    'p-0.5 rounded transition-colors',
                    'hover:bg-quanteon-primary/10',
                    sortColumn === column.key && 'text-quanteon-primary',
                  )}
                  aria-label={`Sort by ${column.header}`}
                  aria-sort={sortColumn === column.key ? (sortDirection === 'asc' ? 'ascending' : 'descending') : 'none'}
                >
                  {sortColumn === column.key ? (
                    sortDirection === 'asc' ? (
                      <ChevronUp className="h-4 w-4" />
                    ) : (
                      <ChevronDown className="h-4 w-4" />
                    )
                  ) : (
                    <ChevronsUpDown className="h-4 w-4" />
                  )}
                </button>
              )}
            </div>
            {column.resizable && (
              <div
                className="absolute right-0 top-0 bottom-0 w-1 cursor-col-resize hover:bg-quanteon-primary/20"
                onMouseDown={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  const th = e.currentTarget.parentElement as HTMLTableCellElement;
                  onResizeStart?.(column.key, e.clientX, th.offsetWidth);
                }}
              />
            )}
          </th>
        ))}
      </tr>
    </thead>
  ),
);

TableHeader.displayName = 'TableHeader';

const TableBody = forwardRef<HTMLTableSectionElement, TableBodyProps>(
  (
    { columns, data, rowKey, selection, onRowClick, striped, hoverable, compact, emptyMessage, ...props },
    ref,
  ) => (
    <tbody ref={ref} {...props}>
      {data.length === 0 ? (
        <tr>
          <td colSpan={columns.length + (selection ? 1 : 0)} className="px-4 py-12 text-center text-quanteon-text-secondary">
            {emptyMessage}
          </td>
        </tr>
      ) : (
        data.map((row, index) => {
          const resolvedKey = typeof rowKey === 'function' ? rowKey(row) : String((row as any)[rowKey]);
          return (
            <TableRow
              key={resolvedKey}
              row={row}
              index={index}
              columns={columns}
              rowKey={rowKey}
              selected={selection?.selectedKeys.has(resolvedKey)}
              onClick={onRowClick ? () => onRowClick(row, index) : undefined}
              onSelectionChange={selection ? (selected) => {
                const newKeys = new Set(selection.selectedKeys);
                if (selected) newKeys.add(resolvedKey);
                else newKeys.delete(resolvedKey);
                selection.onSelectionChange(newKeys);
              } : undefined}
              striped={striped}
              hoverable={hoverable}
              compact={compact}
            />
          );
        })
      )}
    </tbody>
  ),
);

TableBody.displayName = 'TableBody';

const TableRow = forwardRef<HTMLTableRowElement, TableRowProps>(
  (
    { row, index, columns, rowKey, selected, onClick, onSelectionChange, striped, hoverable, compact, ...props },
    ref,
  ) => (
    <tr
      ref={ref}
      className={cn(
        'border-b border-quanteon-border/50 transition-colors',
        'last:border-none',
        selected && 'bg-quanteon-primary/5',
        hoverable && !selected && 'hover:bg-quanteon-bg-elevated/50',
        striped && index % 2 === 1 && 'bg-quanteon-bg-elevated/30',
        onClick && 'cursor-pointer',
        compact && 'h-10',
      )}
      onClick={onClick}
      {...props}
    >
      {onSelectionChange && (
        <td className={cn('px-4 py-3', compact && 'py-2')}>
          <Checkbox
            checked={Boolean(selected)}
            onChange={onSelectionChange}
            aria-label="Select row"
          />
        </td>
      )}
      {columns.map((column) => (
        <TableCell
          key={column.key}
          column={column}
          row={row}
          index={index}
          compact={compact}
        />
      ))}
    </tr>
  ),
);

TableRow.displayName = 'TableRow';

const TableCell = ({ column, row, index, compact }: TableCellProps) => {
  const content = column.cell ? column.cell(row, index) : column.accessor
    ? typeof column.accessor === 'function'
      ? column.accessor(row)
      : (row as any)[column.accessor]
    : null;

  return (
    <td
      className={cn(
        'px-4 py-3 text-quanteon-text-primary',
        'whitespace-nowrap',
        column.align === 'center' && 'text-center',
        column.align === 'right' && 'text-right',
        column.sticky === 'left' && 'sticky left-0 z-10 bg-quanteon-bg-secondary',
        column.sticky === 'right' && 'sticky right-0 z-10 bg-quanteon-bg-secondary',
        compact && 'py-2',
      )}
      style={{
        width: column.width,
        minWidth: column.minWidth,
        maxWidth: column.maxWidth,
      } as CSSProperties}
    >
      {content}
    </td>
  );
};

const Checkbox = forwardRef<HTMLInputElement, { checked: boolean; indeterminate?: boolean; onChange: (checked: boolean) => void }>(
  ({ checked, indeterminate, onChange, ...props }, ref) => {
    const inputRef = useRef<HTMLInputElement>(null);

    useEffect(() => {
      if (inputRef.current) {
        inputRef.current.indeterminate = indeterminate || false;
      }
    }, [indeterminate]);

    return (
      <label className="inline-flex items-center justify-center">
        <input
          ref={(el) => {
            inputRef.current = el;
            if (typeof ref === 'function') ref(el);
            else if (ref) ref.current = el;
          }}
          type="checkbox"
          checked={checked}
          onChange={(e) => onChange(e.target.checked)}
          className="w-4 h-4 rounded border-quanteon-border text-quanteon-primary focus:ring-quanteon-primary/40 focus:ring-2 focus:ring-offset-2 focus:ring-offset-quanteon-bg"
          {...props}
        />
      </label>
    );
  },
);

Checkbox.displayName = 'Checkbox';

const VirtualizedTable = forwardRef<HTMLDivElement, VirtualizedTableProps>(
  (
    {
      columns,
      data,
      rowKey,
      selection,
      sortColumn,
      sortDirection,
      onSort,
      onRowClick,
      striped,
      hoverable,
      compact,
      loading,
      emptyMessage,
      height,
      itemHeight,
      overscan = 5,
      className,
      ...props
    },
    ref,
  ) => {
    const [scrollTop, setScrollTop] = useState(0);
    const containerRef = useRef<HTMLDivElement>(null);

    const visibleCount = Math.ceil(height / itemHeight);
    const startIndex = Math.max(0, Math.floor(scrollTop / itemHeight) - overscan);
    const endIndex = Math.min(data.length, startIndex + visibleCount + overscan * 2);
    const visibleData = data.slice(startIndex, endIndex);
    const offsetY = startIndex * itemHeight;

    const handleScroll = (e: React.UIEvent<HTMLDivElement>) => {
      setScrollTop(e.currentTarget.scrollTop);
    };

    const getRowKeyFn = useCallback(
      (row: any) => (typeof rowKey === 'function' ? rowKey(row) : (row as any)[rowKey]),
      [rowKey],
    );

    return (
      <div
        ref={(el) => {
          containerRef.current = el;
          if (typeof ref === 'function') ref(el);
          else if (ref) ref.current = el;
        }}
        className={cn('overflow-auto rounded-lg border border-quanteon-border bg-quanteon-bg-secondary', className)}
        style={{ height } as CSSProperties}
        onScroll={handleScroll}
        {...props}
      >
        {loading && (
          <div className="absolute inset-0 bg-quanteon-bg-secondary/80 flex items-center justify-center z-10">
            <div className="animate-spin rounded-full h-8 w-8 border-2 border-quanteon-primary border-t-transparent" />
          </div>
        )}
        <div style={{ height: data.length * itemHeight, position: 'relative' }}>
          <table className="w-full border-collapse" role="grid">
            <TableHeader
              columns={columns}
              sortColumn={sortColumn}
              sortDirection={sortDirection}
              onSort={onSort}
              selection={selection}
              compact={compact}
            />
            <tbody
              className={cn(
                'transition-transform duration-0',
                'transform-gpu',
              )}
              style={{ transform: `translateY(${offsetY}px)` }}
            >
              {visibleData.length === 0 ? (
                <tr>
                  <td colSpan={columns.length + (selection ? 1 : 0)} className="px-4 py-12 text-center text-quanteon-text-secondary">
                    {emptyMessage}
                  </td>
                </tr>
              ) : (
                visibleData.map((row, relativeIndex) => {
                  const absoluteIndex = startIndex + relativeIndex;
                  return (
                    <TableRow
                      key={getRowKeyFn(row)}
                      row={row}
                      index={absoluteIndex}
                      columns={columns}
                      rowKey={getRowKeyFn}
                      selected={selection?.selectedKeys.has(getRowKeyFn(row))}
                      onClick={onRowClick ? () => onRowClick(row, absoluteIndex) : undefined}
                      onSelectionChange={selection ? (selected) => {
                        const newKeys = new Set(selection.selectedKeys);
                        const key = getRowKeyFn(row);
                        if (selected) newKeys.add(key);
                        else newKeys.delete(key);
                        selection.onSelectionChange(newKeys);
                      } : undefined}
                      striped={striped}
                      hoverable={hoverable}
                      compact={compact}
                    />
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
    );
  },
);

VirtualizedTable.displayName = 'VirtualizedTable';

export { TableHeader, TableBody, TableRow, TableCell };