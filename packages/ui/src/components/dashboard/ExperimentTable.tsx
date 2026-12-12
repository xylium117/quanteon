import React, {
  useMemo,
  useState,
  useRef,
  useEffect,
  useCallback,
} from "react";
import { cn } from "@/utils/cn";
import {
  ChevronUp,
  ChevronDown,
  ChevronsUpDown,
  Search,
  MoreHorizontal,
  ExternalLink,
  Copy,
  Trash2,
  Eye,
  AlertCircle,
} from "lucide-react";
import type { ExperimentModel } from "@quanteon/core";

export interface ExperimentTableRow {
  id: string;
  name: string;
  description: string;
  variables: string[];
  iterations: number;
  primaryOutput: string;
  mean: number | null;
  status: "computed" | "ready" | "running" | "failed";
  executionTimeMs?: number;
  tags?: string[];
  createdAt: Date | string | number;
  updatedAt: Date | string | number;
}

export interface ExperimentTableProps {
  data: ExperimentTableRow[];
  onRowClick?: (row: ExperimentTableRow) => void;
  onAction?: (
    action: "view" | "duplicate" | "export" | "delete",
    row: ExperimentTableRow,
  ) => void;
  searchable?: boolean;
  sortable?: boolean;
  selectable?: boolean;
  pageSize?: number;
  className?: string;
}

type SortDirection = "asc" | "desc" | null;

interface ColumnDef {
  key: keyof ExperimentTableRow | "actions";
  header: string;
  width?: string;
  sortable?: boolean;
  render?: (row: ExperimentTableRow) => React.ReactNode;
  align?: "left" | "center" | "right";
}

function formatDate(date: Date | string | number): string {
  const d = new Date(date);
  return d.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function formatNumber(num: number | null): string {
  if (num === null) return "—";
  return num.toLocaleString(undefined, { maximumFractionDigits: 3 });
}

export const ExperimentTable: React.FC<ExperimentTableProps> = ({
  data,
  onRowClick,
  onAction,
  searchable = true,
  sortable = true,
  selectable = false,
  pageSize = 10,
  className,
}) => {
  const [searchQuery, setSearchQuery] = useState("");
  const [sortConfig, setSortConfig] = useState<{
    key: string;
    direction: SortDirection;
  }>({ key: "updatedAt", direction: "desc" });
  const [currentPage, setCurrentPage] = useState(1);
  const [selectedRows, setSelectedRows] = useState<Set<string>>(new Set());
  const selectAllRef = useRef<HTMLInputElement>(null);

  const columns: ColumnDef[] = useMemo(
    () => [
      { key: "name", header: "Experiment", width: "30%", sortable: true },
      { key: "variables", header: "Variables", width: "15%", sortable: false },
      {
        key: "iterations",
        header: "Iterations",
        width: "10%",
        sortable: true,
        align: "right",
      },
      { key: "primaryOutput", header: "Output", width: "12%", sortable: true },
      {
        key: "mean",
        header: "Mean",
        width: "10%",
        sortable: true,
        align: "right",
      },
      {
        key: "status",
        header: "Status",
        width: "10%",
        sortable: true,
        align: "center",
      },
      {
        key: "actions",
        header: "",
        width: "13%",
        sortable: false,
        align: "right",
      },
    ],
    [],
  );

  const filteredData = useMemo(() => {
    let result = data;
    if (searchQuery) {
      const q = searchQuery.toLowerCase();
      result = result.filter(
        (row) =>
          row.name.toLowerCase().includes(q) ||
          row.description.toLowerCase().includes(q) ||
          row.variables.some((v) => v.toLowerCase().includes(q)) ||
          row.primaryOutput.toLowerCase().includes(q),
      );
    }
    if (sortConfig.key && sortConfig.direction && sortable) {
      result = [...result].sort((a, b) => {
        const aVal = a[sortConfig.key as keyof ExperimentTableRow];
        const bVal = b[sortConfig.key as keyof ExperimentTableRow];
        if (aVal === null || aVal === undefined) return 1;
        if (bVal === null || bVal === undefined) return -1;
        const comparison = aVal < bVal ? -1 : aVal > bVal ? 1 : 0;
        return sortConfig.direction === "asc" ? comparison : -comparison;
      });
    }
    return result;
  }, [data, searchQuery, sortConfig, sortable]);

  const paginatedData = useMemo(() => {
    const start = (currentPage - 1) * pageSize;
    return filteredData.slice(start, start + pageSize);
  }, [filteredData, currentPage, pageSize]);

  // Update indeterminate state via ref
  useEffect(() => {
    if (selectAllRef.current) {
      const allSelected =
        selectedRows.size === paginatedData.length && paginatedData.length > 0;
      const someSelected =
        selectedRows.size > 0 && selectedRows.size < paginatedData.length;
      selectAllRef.current.checked = allSelected;
      selectAllRef.current.indeterminate = someSelected;
    }
  }, [selectedRows, paginatedData.length]);

  const totalPages = Math.ceil(filteredData.length / pageSize);

  const handleSort = (key: string) => {
    if (!sortable) return;
    setSortConfig((prev) => ({
      key,
      direction: prev.key === key && prev.direction === "asc" ? "desc" : "asc",
    }));
  };

  const handleSelectAll = () => {
    if (selectedRows.size === paginatedData.length) {
      setSelectedRows(new Set());
    } else {
      setSelectedRows(new Set(paginatedData.map((r) => r.id)));
    }
  };

  const handleSelectRow = (id: string) => {
    setSelectedRows((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const statusConfig = {
    computed: {
      icon: "check",
      color:
        "text-quanteon-secondary bg-quanteon-secondary/15 border-quanteon-secondary/30",
      label: "Computed",
    },
    ready: {
      icon: "clock",
      color:
        "text-quanteon-primary bg-quanteon-primary/15 border-quanteon-primary/30",
      label: "Ready",
    },
    running: {
      icon: "rotate",
      color:
        "text-quanteon-warning bg-quanteon-warning/15 border-quanteon-warning/30",
      label: "Running",
    },
    failed: {
      icon: "alert",
      color:
        "text-quanteon-error bg-quanteon-error/15 border-quanteon-error/30",
      label: "Failed",
    },
  };

  if (filteredData.length === 0) {
    return (
      <div
        className={cn(
          "rounded-xl border border-quanteon-border bg-quanteon-bg-elevated/50 p-8 text-center",
          className,
        )}
      >
        <Search className="h-10 w-10 mx-auto text-quanteon-text-secondary/40 mb-3" />
        <p className="text-quanteon-text-secondary">
          {searchQuery
            ? "No experiments match your search"
            : "No experiments yet"}
        </p>
        {searchQuery && (
          <button
            type="button"
            onClick={() => setSearchQuery("")}
            className="mt-2 text-sm text-quanteon-primary hover:underline"
          >
            Clear search
          </button>
        )}
      </div>
    );
  }

  return (
    <div
      className={cn(
        "flex flex-col rounded-xl border border-quanteon-border bg-quanteon-bg-elevated/50 overflow-hidden",
        className,
      )}
    >
      {searchable && (
        <div className="p-4 border-b border-quanteon-border bg-quanteon-bg/50">
          <div className="relative max-w-md">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-quanteon-text-secondary/60" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => {
                setSearchQuery(e.target.value);
                setCurrentPage(1);
              }}
              placeholder="Search experiments..."
              className="w-full pl-10 pr-4 py-2 rounded-lg bg-quanteon-bg border border-quanteon-border text-quanteon-text-primary placeholder:text-quanteon-text-secondary/50 focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40 focus:border-transparent text-sm"
            />
          </div>
        </div>
      )}

      <div className="overflow-x-auto">
        <table className="w-full text-sm" role="grid">
          <thead className="bg-quanteon-bg/60 border-b border-quanteon-border">
            <tr>
              {selectable && (
                <th className="px-4 py-3 w-10">
                  <input
                    ref={selectAllRef}
                    type="checkbox"
                    onChange={handleSelectAll}
                    className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg cursor-pointer"
                    aria-label="Select all"
                  />
                </th>
              )}
              {columns.map((col) => (
                <th
                  key={col.key as string}
                  className={cn(
                    "px-4 py-3 font-medium text-quanteon-text-primary text-left",
                    col.align === "center" && "text-center",
                    col.align === "right" && "text-right",
                    col.sortable &&
                      sortable &&
                      "cursor-pointer hover:text-quanteon-primary select-none",
                  )}
                  style={{ width: col.width }}
                  onClick={() =>
                    col.sortable && sortable && handleSort(col.key as string)
                  }
                  scope="col"
                >
                  <div className="flex items-center justify-center gap-1">
                    {col.header}
                    {col.sortable &&
                      sortable &&
                      sortConfig.key === col.key &&
                      (sortConfig.direction === "asc" ? (
                        <ChevronUp className="h-3.5 w-3.5 text-quanteon-primary" />
                      ) : (
                        <ChevronDown className="h-3.5 w-3.5 text-quanteon-primary" />
                      ))}
                    {col.sortable && sortable && sortConfig.key !== col.key && (
                      <ChevronsUpDown className="h-3.5 w-3.5 text-quanteon-text-secondary/40" />
                    )}
                  </div>
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="divide-y divide-quanteon-border/50">
            {paginatedData.map((row) => {
              const status = statusConfig[row.status];
              const isSelected = selectedRows.has(row.id);

              return (
                <tr
                  key={row.id}
                  className={cn(
                    "transition-colors",
                    "hover:bg-quanteon-bg/40",
                    isSelected && "bg-quanteon-primary/5",
                    onRowClick && "cursor-pointer",
                  )}
                  onClick={() => onRowClick?.(row)}
                  onKeyDown={(e) => {
                    if (onRowClick && (e.key === "Enter" || e.key === " ")) {
                      e.preventDefault();
                      onRowClick(row);
                    }
                  }}
                  tabIndex={onRowClick ? 0 : undefined}
                  style={{ opacity: isSelected ? 1 : undefined }}
                >
                  {selectable && (
                    <td className="px-4 py-3">
                      <input
                        type="checkbox"
                        checked={isSelected}
                        onChange={() => handleSelectRow(row.id)}
                        onClick={(e) => e.stopPropagation()}
                        className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg cursor-pointer"
                        aria-label={`Select ${row.name}`}
                      />
                    </td>
                  )}
                  <td className="px-4 py-3 font-medium text-quanteon-text-primary truncate max-w-xs">
                    <div className="flex items-center gap-2">
                      {isSelected && (
                        <span className="h-1.5 w-1.5 rounded-full bg-quanteon-primary flex-shrink-0" />
                      )}
                      <span className="truncate">{row.name}</span>
                    </div>
                  </td>
                  <td className="px-4 py-3 font-mono text-quanteon-text-secondary">
                    {row.variables.slice(0, 3).join(", ")}
                    {row.variables.length > 3 && (
                      <span className="text-quanteon-text-secondary/60">
                        {" "}
                        +{row.variables.length - 3}
                      </span>
                    )}
                  </td>
                  <td
                    className={cn(
                      "px-4 py-3 font-mono text-quanteon-text-primary",
                      columns[2].align,
                    )}
                  >
                    {row.iterations.toLocaleString()}
                  </td>
                  <td className="px-4 py-3 text-quanteon-text-secondary truncate max-w-xs">
                    {row.primaryOutput}
                  </td>
                  <td className={cn("px-4 py-3 font-mono", columns[4].align)}>
                    {formatNumber(row.mean)}
                  </td>
                  <td className={cn("px-4 py-3", columns[5].align)}>
                    <span
                      className={cn(
                        "inline-flex items-center gap-1 px-2 py-1 rounded-full text-[10px] font-medium border",
                        status.color,
                      )}
                    >
                      {status.label}
                    </span>
                  </td>
                  <td className={cn("px-4 py-3", columns[6].align)}>
                    <div className="flex items-center justify-end gap-1">
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onAction?.("view", row);
                        }}
                        className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg transition-colors"
                        aria-label={`View ${row.name}`}
                      >
                        <Eye className="h-4 w-4" />
                      </button>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onAction?.("duplicate", row);
                        }}
                        className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg transition-colors"
                        aria-label={`Duplicate ${row.name}`}
                      >
                        <Copy className="h-4 w-4" />
                      </button>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onAction?.("export", row);
                        }}
                        className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg transition-colors"
                        aria-label={`Export ${row.name}`}
                      >
                        <ExternalLink className="h-4 w-4" />
                      </button>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onAction?.("delete", row);
                        }}
                        className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-error hover:bg-quanteon-error/10 transition-colors"
                        aria-label={`Delete ${row.name}`}
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      {totalPages > 1 && (
        <div className="px-4 py-3 border-t border-quanteon-border bg-quanteon-bg/50 flex items-center justify-between">
          <p className="text-xs text-quanteon-text-secondary">
            Showing {(currentPage - 1) * pageSize + 1}–
            {Math.min(currentPage * pageSize, filteredData.length)} of{" "}
            {filteredData.length}
          </p>
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => setCurrentPage((p) => Math.max(1, p - 1))}
              disabled={currentPage === 1}
              className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
              aria-label="Previous page"
            >
              <ChevronUp className="h-4 w-4 rotate-90" />
            </button>
            {Array.from({ length: Math.min(totalPages, 5) }, (_, i) => {
              let pageNum: number;
              if (totalPages <= 5) pageNum = i + 1;
              else if (currentPage <= 3) pageNum = i + 1;
              else if (currentPage >= totalPages - 2)
                pageNum = totalPages - 4 + i;
              else pageNum = currentPage - 2 + i;

              return (
                <button
                  key={pageNum}
                  type="button"
                  onClick={() => setCurrentPage(pageNum)}
                  className={cn(
                    "w-8 h-8 rounded-lg text-sm font-medium transition-colors",
                    currentPage === pageNum
                      ? "bg-quanteon-primary text-quanteon-bg"
                      : "text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg",
                  )}
                  aria-label={`Page ${pageNum}`}
                  aria-current={currentPage === pageNum ? "page" : undefined}
                >
                  {pageNum}
                </button>
              );
            })}
            <button
              type="button"
              onClick={() => setCurrentPage((p) => Math.min(totalPages, p + 1))}
              disabled={currentPage === totalPages}
              className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
              aria-label="Next page"
            >
              <ChevronDown className="h-4 w-4 rotate-90" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
};

export default ExperimentTable;
