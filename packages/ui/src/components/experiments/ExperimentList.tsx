import React, {
  forwardRef,
  useState,
  useMemo,
  useCallback,
  useEffect,
  useRef,
  type HTMLAttributes,
  type ReactNode,
  type ChangeEvent,
  type KeyboardEvent,
} from "react";
import { motion, AnimatePresence } from "framer-motion";
import { cn } from "@/utils/cn";
import {
  Search,
  ChevronUp,
  ChevronDown,
  ChevronsUpDown,
  Filter,
  X,
  Columns,
  Download,
  Play,
  Copy,
  Trash2,
  FileJson,
  FileSpreadsheet,
  FileText,
  Tag,
  Star,
  MoreVertical,
  ArrowUpDown,
  Minus,
  Plus,
} from "lucide-react";
import { Table, type Column, type SortDirection } from "@/components/ui/Table";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { Select, type SelectOption } from "@/components/ui/Select";
import { Badge, StatusBadge, type BadgeVariant } from "@/components/ui/Badge";
import {
  Dropdown,
  DropdownTrigger,
  type DropdownProps,
  type DropdownItem,
} from "@/components/ui/Dropdown";
import { Modal } from "@/components/ui/Modal";
import type {
  StoredExperiment,
  ExperimentModel,
  SamplingMethod,
} from "@quanteon/core";

export interface ExperimentListProps extends Omit<
  HTMLAttributes<HTMLDivElement>,
  "onChange"
> {
  experiments: StoredExperiment[];
  height?: number;
  virtualized?: boolean;
  rowHeight?: number;
  showSelection?: boolean;
  showActions?: boolean;
  showTags?: boolean;
  showFavorite?: boolean;
  showStatus?: boolean;
  showFilters?: boolean;
  showSearch?: boolean;
  showColumnSelector?: boolean;
  onSelectionChange?: (ids: string[]) => void;
  onRun?: (experiment: StoredExperiment) => void;
  onDuplicate?: (id: string) => void;
  onDelete?: (id: string) => void;
  onExportJson?: (experiment: StoredExperiment) => void;
  onExportCsv?: (experiment: StoredExperiment) => void;
  onExportReport?: (experiment: StoredExperiment) => void;
  onToggleFavorite?: (id: string, isFavorite: boolean) => void;
  onTagClick?: (tag: string) => void;
  onOpenDetail?: (experiment: StoredExperiment) => void;
  onColumnVisibilityChange?: (visibleColumns: string[]) => void;
  defaultSortColumn?: string;
  defaultSortDirection?: SortDirection;
  emptyMessage?: ReactNode;
  loading?: boolean;
  className?: string;
}

export interface ExperimentListState {
  searchTerm: string;
  selectedTags: string[];
  selectedStatuses: string[];
  sortColumn: string;
  sortDirection: SortDirection;
  visibleColumns: string[];
  columnFilters: Record<string, string>;
}

const ALL_COLUMNS: Column<StoredExperiment>[] = [
  {
    key: "select",
    header: "",
    width: 48,
    cell: () => null,
  },
  {
    key: "favorite",
    header: "",
    width: 40,
    cell: (row) => (
      <button
        type="button"
        onClick={(e) => {
          e.stopPropagation();
        }}
        className="p-1 rounded text-quanteon-text-secondary hover:text-quanteon-warning transition-colors"
        aria-label={
          row.isFavorite ? "Remove from favorites" : "Add to favorites"
        }
      >
        <Star
          className={cn(
            "h-4 w-4",
            row.isFavorite ? "fill-current text-quanteon-warning" : "",
          )}
        />
      </button>
    ),
  },
  {
    key: "status",
    header: "Status",
    width: 100,
    cell: (row) => {
      const hasResults = !!row.results;
      return (
        <StatusBadge
          status={hasResults ? "success" : "idle"}
          size="sm"
          label={hasResults ? "Computed" : "Saved"}
        />
      );
    },
  },
  {
    key: "name",
    header: "Experiment",
    minWidth: 200,
    accessor: (row) => (
      <div className="flex flex-col min-w-0">
        <span className="font-semibold text-quanteon-text-primary truncate">
          {row.model.name}
        </span>
        <span className="text-xs text-quanteon-text-secondary truncate">
          {row.model.description}
        </span>
      </div>
    ),
    sortable: true,
  },
  {
    key: "variables",
    header: "Variables",
    width: 160,
    accessor: (row) => (
      <span className="font-mono text-xs text-quanteon-text-secondary">
        {row.model.variables.map((v) => v.symbol).join(", ")}
      </span>
    ),
    sortable: true,
  },
  {
    key: "parameters",
    header: "Parameters",
    width: 100,
    accessor: (row) => row.model.parameters.length,
    sortable: true,
  },
  {
    key: "expressions",
    header: "Expressions",
    width: 100,
    accessor: (row) => row.model.expressions.length,
    sortable: true,
  },
  {
    key: "sampling",
    header: "Sampling",
    width: 140,
    accessor: (row) =>
      row.results?.metadata.samplingMethod ||
      row.model.variables[0]?.distribution ||
      "monte-carlo",
    sortable: true,
  },
  {
    key: "iterations",
    header: "Iterations",
    width: 120,
    accessor: (row) => {
      const count = row.results?.iterationsCompleted || 10000;
      return count >= 1000000
        ? `${(count / 1000000).toFixed(1)}M`
        : count >= 1000
          ? `${(count / 1000).toFixed(1)}K`
          : count.toString();
    },
    align: "right",
    sortable: true,
  },
  {
    key: "mean",
    header: "Mean",
    width: 120,
    accessor: (row) =>
      row.results?.outputs[0]
        ? row.results.outputs[0].statistics.mean.toFixed(4)
        : "—",
    align: "right",
    sortable: true,
  },
  {
    key: "stdDev",
    header: "Std Dev",
    width: 120,
    accessor: (row) =>
      row.results?.outputs[0]
        ? row.results.outputs[0].statistics.standardDeviation.toFixed(4)
        : "—",
    align: "right",
    sortable: true,
  },
  {
    key: "ci",
    header: "95% CI",
    width: 180,
    accessor: (row) => {
      if (!row.results?.outputs[0]) return "—";
      const ci = row.results.outputs[0].statistics.confidenceInterval;
      return `[${ci.lower.toFixed(3)}, ${ci.upper.toFixed(3)}]`;
    },
    align: "right",
  },
  {
    key: "runtime",
    header: "Runtime",
    width: 100,
    accessor: (row) => (row.results ? `${row.results.executionTimeMs}ms` : "—"),
    align: "right",
    sortable: true,
  },
  {
    key: "tags",
    header: "Tags",
    width: 200,
    cell: (row) => (
      <div className="flex flex-wrap gap-1">
        {row.tags.slice(0, 3).map((tag) => (
          <Badge
            key={tag}
            variant="outline"
            size="sm"
            shape="pill"
            className="text-[10px] cursor-pointer hover:bg-quanteon-primary/10 hover:text-quanteon-primary"
          >
            <Tag className="h-2.5 w-2.5 mr-1" />
            {tag}
          </Badge>
        ))}
        {row.tags.length > 3 && (
          <Badge
            variant="subtle"
            size="sm"
            shape="pill"
            className="text-[10px]"
          >
            +{row.tags.length - 3}
          </Badge>
        )}
      </div>
    ),
  },
  {
    key: "created",
    header: "Created",
    width: 140,
    accessor: (row) => new Date(row.model.createdAt).toLocaleDateString(),
    sortable: true,
  },
  {
    key: "updated",
    header: "Updated",
    width: 140,
    accessor: (row) => new Date(row.model.updatedAt).toLocaleDateString(),
    sortable: true,
  },
  {
    key: "version",
    header: "Version",
    width: 80,
    accessor: (row) => `v${row.model.version}`,
    align: "center",
    sortable: true,
  },
  {
    key: "actions",
    header: "Actions",
    width: 160,
    cell: (row) => (
      <div className="flex items-center justify-end gap-1">
        <button
          type="button"
          title="Open in Studio"
          className="p-1.5 rounded bg-quanteon-primary/10 text-quanteon-primary hover:bg-quanteon-primary hover:text-quanteon-bg transition-colors"
        >
          <Play className="h-3.5 w-3.5 fill-current" />
        </button>
        <button
          type="button"
          title="Duplicate"
          className="p-1.5 rounded hover:bg-quanteon-bg text-quanteon-text-secondary hover:text-quanteon-text-primary"
        >
          <Copy className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          title="Export JSON"
          className="p-1.5 rounded hover:bg-quanteon-bg text-quanteon-text-secondary hover:text-quanteon-text-primary"
        >
          <FileJson className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          title="Export CSV"
          className="p-1.5 rounded hover:bg-quanteon-bg text-quanteon-text-secondary hover:text-quanteon-text-primary"
          disabled={!row.results}
        >
          <FileSpreadsheet className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          title="Generate Report"
          className="p-1.5 rounded hover:bg-quanteon-bg text-quanteon-text-secondary hover:text-quanteon-text-primary"
          disabled={!row.results}
        >
          <FileText className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          title="Delete"
          className="p-1.5 rounded hover:bg-quanteon-bg text-quanteon-text-secondary hover:text-quanteon-error"
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      </div>
    ),
  },
];

const DEFAULT_VISIBLE_COLUMNS = [
  "select",
  "favorite",
  "status",
  "name",
  "variables",
  "sampling",
  "iterations",
  "mean",
  "stdDev",
  "runtime",
  "tags",
  "updated",
  "actions",
];

const STATUS_OPTIONS: SelectOption[] = [
  { value: "all", label: "All Statuses" },
  { value: "computed", label: "Computed" },
  { value: "saved", label: "Saved Only" },
];

const SAMPLING_OPTIONS: SelectOption[] = [
  { value: "all", label: "All Methods" },
  { value: "monte-carlo", label: "Monte Carlo" },
  { value: "stratified", label: "Stratified" },
  { value: "latin-hypercube", label: "Latin Hypercube" },
  { value: "antithetic", label: "Antithetic" },
  { value: "importance", label: "Importance" },
];

function ColumnSelector({
  columns,
  visibleColumns,
  onChange,
}: {
  columns: Column<StoredExperiment>[];
  visibleColumns: string[];
  onChange: (columns: string[]) => void;
}) {
  const [isOpen, setIsOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (
        triggerRef.current &&
        !triggerRef.current.contains(e.target as Node)
      ) {
        if (listRef.current && !listRef.current.contains(e.target as Node)) {
          setIsOpen(false);
        }
      }
    };

    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  const toggleColumn = (key: string) => {
    const newColumns = visibleColumns.includes(key)
      ? visibleColumns.filter((c) => c !== key)
      : [...visibleColumns, key];
    onChange(newColumns);
  };

  const movableColumns = columns.filter(
    (c) => c.key !== "select" && c.key !== "actions",
  );

  return (
    <div className="relative">
      <button
        ref={triggerRef}
        type="button"
        onClick={() => setIsOpen(!isOpen)}
        className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-quanteon-border bg-quanteon-bg-secondary text-quanteon-text-secondary hover:bg-quanteon-bg-elevated hover:text-quanteon-text-primary transition-colors text-sm"
        aria-haspopup="listbox"
        aria-expanded={isOpen}
      >
        <Columns className="h-4 w-4" />
        <span>Columns ({visibleColumns.length})</span>
        <ChevronsUpDown className="h-4 w-4" />
      </button>

      {isOpen && (
        <motion.div
          ref={listRef}
          initial={{ opacity: 0, y: -8 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -8 }}
          transition={{ duration: 0.15 }}
          className="absolute right-0 top-full z-50 mt-1.5 w-64 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg shadow-lg overflow-hidden"
          role="listbox"
        >
          <div className="p-2 border-b border-quanteon-border">
            <input
              type="text"
              placeholder="Search columns..."
              className="w-full px-3 py-1.5 rounded bg-quanteon-bg-secondary border border-quanteon-border text-quanteon-text-primary placeholder:text-quanteon-text-secondary/50 focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40 focus:border-transparent text-sm"
              onChange={(e) => {
                // Filter handled in render
              }}
            />
          </div>
          <div className="max-h-96 overflow-y-auto p-1">
            {movableColumns.map((col) => (
              <label
                key={col.key}
                className="flex items-center gap-2 px-3 py-2 rounded-lg hover:bg-quanteon-bg-secondary cursor-pointer"
              >
                <input
                  type="checkbox"
                  checked={visibleColumns.includes(col.key)}
                  onChange={() => toggleColumn(col.key)}
                  className="w-4 h-4 rounded border-quanteon-border text-quanteon-primary focus:ring-quanteon-primary/40"
                />
                <span className="text-sm text-quanteon-text-primary capitalize">
                  {String(col.header)}
                </span>
              </label>
            ))}
          </div>
        </motion.div>
      )}
    </div>
  );
}

export const ExperimentList = forwardRef<HTMLDivElement, ExperimentListProps>(
  (
    {
      experiments,
      height = 600,
      virtualized = true,
      rowHeight = 52,
      showSelection = true,
      showActions = true,
      showTags = true,
      showFavorite = true,
      showStatus = true,
      showFilters = true,
      showSearch = true,
      showColumnSelector = true,
      onSelectionChange,
      onRun,
      onDuplicate,
      onDelete,
      onExportJson,
      onExportCsv,
      onExportReport,
      onToggleFavorite,
      onTagClick,
      onOpenDetail,
      onColumnVisibilityChange,
      defaultSortColumn = "updated",
      defaultSortDirection = "desc",
      emptyMessage = "No experiments found",
      loading = false,
      className,
    },
    ref,
  ) => {
    const [searchTerm, setSearchTerm] = useState("");
    const [selectedTags, setSelectedTags] = useState<string[]>([]);
    const [selectedStatuses, setSelectedStatuses] = useState<string[]>(["all"]);
    const [selectedSampling, setSelectedSampling] = useState<string>("all");
    const [sortColumn, setSortColumn] = useState<string>(defaultSortColumn);
    const [sortDirection, setSortDirection] =
      useState<SortDirection>(defaultSortDirection);
    const [visibleColumns, setVisibleColumns] = useState<string[]>(
      DEFAULT_VISIBLE_COLUMNS,
    );
    const [selectedRows, setSelectedRows] = useState<Set<string>>(new Set());

    const allTags = useMemo(() => {
      const tags = new Set<string>();
      experiments.forEach((exp) => exp.tags.forEach((t) => tags.add(t)));
      return Array.from(tags).sort();
    }, [experiments]);

    const handleSort = useCallback(
      (column: string, direction: SortDirection) => {
        setSortColumn(column);
        setSortDirection(direction);
      },
      [],
    );

    const handleSelectionChange = useCallback(
      (keys: Set<string>) => {
        setSelectedRows(keys);
        onSelectionChange?.(Array.from(keys));
      },
      [onSelectionChange],
    );

    const handleRowClick = useCallback(
      (row: StoredExperiment) => {
        onOpenDetail?.(row);
      },
      [onOpenDetail],
    );

    const filteredExperiments = useMemo(() => {
      let result = experiments;

      // Search filter
      if (searchTerm) {
        const term = searchTerm.toLowerCase();
        result = result.filter(
          (exp) =>
            exp.model.name.toLowerCase().includes(term) ||
            exp.model.description.toLowerCase().includes(term) ||
            exp.tags.some((t) => t.toLowerCase().includes(term)) ||
            exp.model.variables.some((v) =>
              v.name.toLowerCase().includes(term),
            ) ||
            exp.model.expressions.some((e) =>
              e.formula.toLowerCase().includes(term),
            ),
        );
      }

      // Tag filter
      if (selectedTags.length > 0) {
        result = result.filter((exp) =>
          selectedTags.some((t) => exp.tags.includes(t)),
        );
      }

      // Status filter
      if (selectedStatuses.length > 0 && !selectedStatuses.includes("all")) {
        result = result.filter((exp) => {
          const hasResults = !!exp.results;
          if (selectedStatuses.includes("computed") && hasResults) return true;
          if (selectedStatuses.includes("saved") && !hasResults) return true;
          return false;
        });
      }

      // Sampling filter
      if (selectedSampling !== "all") {
        result = result.filter(
          (exp) => exp.results?.metadata.samplingMethod === selectedSampling,
        );
      }

      // Sort
      const sortCol = ALL_COLUMNS.find((c) => c.key === sortColumn);
      if (sortCol && sortCol.sortable && sortDirection) {
        result = [...result].sort((a, b) => {
          const getValue = (row: StoredExperiment) => {
            if (typeof sortCol.accessor === "function") {
              return sortCol.accessor(row);
            }
            return (row as any)[sortColumn];
          };
          const aVal = getValue(a);
          const bVal = getValue(b);

          if (aVal === null || aVal === undefined) return 1;
          if (bVal === null || bVal === undefined) return -1;

          const comparison = aVal < bVal ? -1 : aVal > bVal ? 1 : 0;
          return sortDirection === "asc" ? comparison : -comparison;
        });
      }

      return result;
    }, [
      experiments,
      searchTerm,
      selectedTags,
      selectedStatuses,
      selectedSampling,
      sortColumn,
      sortDirection,
    ]);

    const columns = useMemo(() => {
      return ALL_COLUMNS.filter((col) => visibleColumns.includes(col.key)).map(
        (col) => ({
          ...col,
          header: (
            <div className="flex items-center gap-1.5">
              {col.header}
              {col.sortable && (
                <button
                  type="button"
                  onClick={() => {
                    const newDirection =
                      sortColumn === col.key
                        ? sortDirection === "asc"
                          ? "desc"
                          : "asc"
                        : "asc";
                    handleSort(col.key, newDirection);
                  }}
                  className={cn(
                    "p-0.5 rounded transition-colors",
                    "hover:bg-quanteon-primary/10",
                    sortColumn === col.key && "text-quanteon-primary",
                  )}
                  aria-label={`Sort by ${col.header}`}
                  aria-sort={
                    sortColumn === col.key
                      ? sortDirection === "asc"
                        ? "ascending"
                        : "descending"
                      : "none"
                  }
                >
                  {sortColumn === col.key ? (
                    sortDirection === "asc" ? (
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
          ),
        }),
      );
    }, [visibleColumns, sortColumn, sortDirection, handleSort]);

    const handleActionClick = useCallback(
      (action: string, experiment: StoredExperiment) => {
        switch (action) {
          case "run":
            onRun?.(experiment);
            break;
          case "duplicate":
            onDuplicate?.(experiment.id);
            break;
          case "delete":
            onDelete?.(experiment.id);
            break;
          case "export-json":
            onExportJson?.(experiment);
            break;
          case "export-csv":
            onExportCsv?.(experiment);
            break;
          case "export-report":
            onExportReport?.(experiment);
            break;
          case "toggle-favorite":
            onToggleFavorite?.(experiment.id, !experiment.isFavorite);
            break;
        }
      },
      [
        onRun,
        onDuplicate,
        onDelete,
        onExportJson,
        onExportCsv,
        onExportReport,
        onToggleFavorite,
      ],
    );

    const handleTagClick = useCallback(
      (tag: string) => {
        setSelectedTags((prev) =>
          prev.includes(tag) ? prev.filter((t) => t !== tag) : [...prev, tag],
        );
        onTagClick?.(tag);
      },
      [onTagClick],
    );

    const clearFilters = useCallback(() => {
      setSearchTerm("");
      setSelectedTags([]);
      setSelectedStatuses(["all"]);
      setSelectedSampling("all");
    }, []);

    const hasActiveFilters =
      searchTerm ||
      selectedTags.length > 0 ||
      (selectedStatuses.length > 0 && !selectedStatuses.includes("all")) ||
      selectedSampling !== "all";

    return (
      <div ref={ref} className={cn("flex flex-col gap-4", className)}>
        {/* Toolbar */}
        <div className="flex flex-col sm:flex-row gap-4 items-stretch sm:items-center justify-between">
          <div className="flex flex-col sm:flex-row gap-3 items-stretch sm:items-center flex-1 min-w-0">
            {showSearch && (
              <div className="relative flex-1 max-w-sm sm:max-w-md">
                <Search className="h-4 w-4 absolute left-3 top-1/2 -translate-y-1/2 text-quanteon-text-secondary" />
                <input
                  type="text"
                  value={searchTerm}
                  onChange={(e: ChangeEvent<HTMLInputElement>) =>
                    setSearchTerm(e.target.value)
                  }
                  placeholder="Search experiments..."
                  className="w-full rounded-xl bg-quanteon-bg-elevated pl-9 pr-4 py-2 text-sm text-quanteon-text-primary border border-quanteon-border focus:border-quanteon-primary"
                />
              </div>
            )}

            {showFilters && (
              <>
                <Select
                  placeholder="Status"
                  options={STATUS_OPTIONS}
                  value={selectedStatuses[0] || "all"}
                  onChange={(value: string | string[] | null) =>
                    setSelectedStatuses(value ? [value as string] : ["all"])
                  }
                  size="sm"
                  className="w-40"
                />
                <Select
                  placeholder="Sampling"
                  options={SAMPLING_OPTIONS}
                  value={selectedSampling}
                  onChange={(value: string | string[] | null) => setSelectedSampling(value as string)}
                  size="sm"
                  className="w-44"
                />
                <Select
                  placeholder="Tags"
                  options={allTags.map((t) => ({ value: t, label: t }))}
                  value={selectedTags}
                  onChange={(value: string | string[] | null) => setSelectedTags(value as string[])}
                  multiple
                  searchable
                  size="sm"
                  className="w-48"
                  maxHeight={200}
                />
              </>
            )}
          </div>

          <div className="flex items-center gap-2">
            {showColumnSelector && (
              <ColumnSelector
                columns={ALL_COLUMNS}
                visibleColumns={visibleColumns}
                onChange={(cols) => {
                  setVisibleColumns(cols);
                  onColumnVisibilityChange?.(cols);
                }}
              />
            )}

            {hasActiveFilters && (
              <Button
                variant="ghost"
                size="sm"
                onClick={clearFilters}
                className="gap-1.5"
              >
                <X className="h-3.5 w-3.5" />
                <span>Clear</span>
              </Button>
            )}

            <Button
              variant="outline"
              size="sm"
              leftIcon={<Download className="h-3.5 w-3.5" />}
              onClick={() => {
                // Export all filtered experiments
              }}
            >
              Export
            </Button>
          </div>
        </div>

        {/* Active filters chips */}
        {(selectedTags.length > 0 ||
          (selectedStatuses.length > 0 && !selectedStatuses.includes("all")) ||
          selectedSampling !== "all") && (
          <div className="flex flex-wrap gap-2">
            {selectedTags.map((tag) => (
              <Badge
                key={tag}
                variant="primary"
                size="sm"
                removable
                onRemove={() =>
                  setSelectedTags((prev) => prev.filter((t) => t !== tag))
                }
                className="gap-1"
              >
                <Tag className="h-3 w-3" />
                {tag}
              </Badge>
            ))}
            {selectedStatuses
              .filter((s) => s !== "all")
              .map((status) => (
                <Badge
                  key={status}
                  variant="secondary"
                  size="sm"
                  removable
                  onRemove={() => setSelectedStatuses(["all"])}
                >
                  {status === "computed" ? "Computed" : "Saved Only"}
                </Badge>
              ))}
            {selectedSampling !== "all" && (
              <Badge
                variant="info"
                size="sm"
                removable
                onRemove={() => setSelectedSampling("all")}
              >
                {selectedSampling}
              </Badge>
            )}
          </div>
        )}

        {/* Table */}
        <div className="flex-1 overflow-hidden rounded-xl border border-quanteon-border bg-quanteon-bg-secondary">
          <Table
            ref={ref}
            columns={columns}
            data={filteredExperiments}
            rowKey="id"
            selection={
              showSelection
                ? {
                    mode: "multiple",
                    selectedKeys: selectedRows,
                    onSelectionChange: handleSelectionChange,
                    getRowKey: (row) => row.id,
                  }
                : undefined
            }
            sortColumn={sortColumn}
            sortDirection={sortDirection}
            onSort={handleSort}
            onRowClick={handleRowClick}
            hoverable={true}
            striped={true}
            compact={true}
            loading={loading}
            emptyMessage={emptyMessage}
            virtualized={virtualized}
            rowHeight={rowHeight}
            overscan={5}
            style={{ height }}
            className="h-full"
          />
        </div>

        {/* Footer stats */}
        <div className="flex items-center justify-between text-xs text-quanteon-text-secondary px-2">
          <span>
            Showing {filteredExperiments.length} of {experiments.length}{" "}
            experiments
          </span>
          {showSelection && selectedRows.size > 0 && (
            <span className="text-quanteon-primary">
              {selectedRows.size} selected
            </span>
          )}
        </div>
      </div>
    );
  },
);

ExperimentList.displayName = "ExperimentList";
