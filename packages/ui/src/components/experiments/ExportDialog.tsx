import React, {
  forwardRef,
  useState,
  useCallback,
  type ReactNode,
} from "react";
import { cn } from "@/utils/cn";
import {
  Download,
  FileJson,
  FileSpreadsheet,
  FileText,
  Code,
  Copy,
  Check,
  X,
  Loader2,
  AlertCircle,
  Info,
  File,
  Database,
  Settings,
  Layers,
  ChevronRight,
  CheckCircle,
} from "lucide-react";
import type {
  StoredExperiment,
  ExperimentModel,
  SimulationResults,
  ExportFormat,
  ExportOptions,
} from "@quanteon/core";
import {
  Modal,
  Button,
  Card,
  CardHeader,
  CardContent,
  CardFooter,
  Badge,
  Toggle,
  Input,
  Select,
  type SelectOption,
  Tooltip,
  LinearProgress,
  Textarea,
  ModalFooter,
} from "@/components/ui";

export interface ExportDialogProps {
  open: boolean;
  onClose: () => void;
  experiments: StoredExperiment[];
  onExport: (
    experiments: StoredExperiment[],
    options: ExportOptions,
  ) => Promise<void>;
  title?: string;
  className?: string;
}

const FORMAT_OPTIONS: SelectOption[] = [
  { value: "json", label: "JSON (.json)" },
  { value: "csv", label: "CSV (.csv)" },
  { value: "html", label: "HTML Report (.html)" },
  { value: "markdown", label: "Markdown (.md)" },
];

const FORMAT_ICONS: Record<ExportFormat, React.ReactNode> = {
  json: <FileJson className="h-4 w-4" />,
  csv: <FileSpreadsheet className="h-4 w-4" />,
  html: <FileText className="h-4 w-4" />,
  markdown: <FileText className="h-4 w-4" />,
};

const FORMAT_COLORS: Record<ExportFormat, string> = {
  json: "text-blue-500",
  csv: "text-green-500",
  html: "text-orange-500",
  markdown: "text-purple-500",
};

export const ExportDialog = forwardRef<HTMLDivElement, ExportDialogProps>(
  ({ open, onClose, experiments, onExport, title, className }, ref) => {
    const [format, setFormat] = useState<ExportFormat>("json");
    const [options, setOptions] = useState<ExportOptions>({
      format: "json",
      includeResults: true,
      includeConfig: true,
      includeMetadata: true,
      precision: 6,
    });
    const [isExporting, setIsExporting] = useState(false);
    const [exportProgress, setExportProgress] = useState(0);
    const [exportError, setExportError] = useState<string | null>(null);
    const [exportSuccess, setExportSuccess] = useState(false);
    const [selectedExperiments, setSelectedExperiments] = useState<Set<string>>(
      new Set(experiments.map((e) => e.id)),
    );

    const selectedExperimentsList = experiments.filter((e) =>
      selectedExperiments.has(e.id),
    );
    const hasResults = selectedExperimentsList.some((e) => e.results);
    const totalIterations = selectedExperimentsList.reduce(
      (sum, e) => sum + (e.results?.iterationsCompleted || 0),
      0,
    );

    const handleFormatChange = useCallback((value: string) => {
      const newFormat = value as ExportFormat;
      setFormat(newFormat);
      setOptions((prev) => ({ ...prev, format: newFormat }));

      // Auto-adjust options based on format
      if (newFormat === "csv") {
        setOptions((prev) => ({
          ...prev,
          includeConfig: false,
          includeMetadata: false,
        }));
      } else if (newFormat === "markdown") {
        setOptions((prev) => ({
          ...prev,
          includeResults: true,
          includeConfig: true,
          includeMetadata: true,
        }));
      }
    }, []);

    const toggleExperiment = useCallback((id: string) => {
      setSelectedExperiments((prev) => {
        const next = new Set(prev);
        if (next.has(id)) {
          next.delete(id);
        } else {
          next.add(id);
        }
        return next;
      });
    }, []);

    const toggleAllExperiments = useCallback(() => {
      if (selectedExperiments.size === experiments.length) {
        setSelectedExperiments(new Set());
      } else {
        setSelectedExperiments(new Set(experiments.map((e) => e.id)));
      }
    }, [experiments, selectedExperiments.size]);

    const handleExport = async () => {
      if (selectedExperimentsList.length === 0) {
        setExportError("Please select at least one experiment");
        return;
      }

      setIsExporting(true);
      setExportProgress(0);
      setExportError(null);
      setExportSuccess(false);

      let progressInterval: ReturnType<typeof setInterval> | null = null;
      try {
        // Simulate progress
        progressInterval = setInterval(() => {
          setExportProgress((prev) => Math.min(prev + 10, 90));
        }, 100);

        await onExport(selectedExperimentsList, options);

        if (progressInterval) clearInterval(progressInterval);
        setExportProgress(100);
        setExportSuccess(true);

        setTimeout(() => {
          onClose();
        }, 1500);
      } catch (error) {
        if (progressInterval) clearInterval(progressInterval);
        setExportError(
          error instanceof Error ? error.message : "Export failed",
        );
        setExportProgress(0);
      } finally {
        setIsExporting(false);
      }
    };

    const getFormatDescription = (fmt: ExportFormat) => {
      const descriptions: Record<ExportFormat, string> = {
        json: "Complete experiment data including model, configuration, and simulation results. Best for backup, sharing, and programmatic use.",
        csv: "Tabular simulation results only (mean, std dev, percentiles, samples). Best for spreadsheet analysis and statistical software.",
        html: "Interactive report with embedded charts, tables, and metadata. Best for sharing with stakeholders and documentation.",
        markdown:
          "Human-readable summary with key metrics and configuration. Best for documentation, GitHub, and Notion.",
      };
      return descriptions[fmt];
    };

    const getEstimatedSize = () => {
      const baseSize = selectedExperimentsList.reduce((sum, e) => {
        let size = JSON.stringify(e.model).length;
        if (e.results && options.includeResults) {
          size += JSON.stringify(e.results).length;
        }
        return sum + size;
      }, 0);
      return (baseSize / 1024).toFixed(1);
    };

    return (
      <Modal
        ref={ref}
        open={open}
        onClose={onClose}
        title={title || "Export Experiments"}
        description={`Export ${selectedExperimentsList.length} of ${experiments.length} selected experiment(s) as ${format.toUpperCase()}`}
        size="lg"
        closeOnOverlayClick={!isExporting}
        closeOnEscape={!isExporting}
        className={cn("max-w-3xl", className)}
      >
        <div className="space-y-0">
          {/* Format Selection */}
          <Card
            variant="bordered"
            className="m-6 mb-0 rounded-xl border-quanteon-border/50"
          >
            <CardHeader
              title="Export Format"
              subtitle="Choose the output format for your export"
              className="pb-4"
            />
            <CardContent className="pt-0">
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
                {FORMAT_OPTIONS.map((opt) => (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() => handleFormatChange(opt.value)}
                    disabled={isExporting}
                    className={cn(
                      "relative p-4 rounded-xl border-2 transition-all duration-200",
                      "flex flex-col items-center gap-2 text-left",
                      format === opt.value
                        ? "border-quanteon-primary bg-quanteon-primary/5"
                        : "border-quanteon-border/50 bg-quanteon-bg-secondary/30 hover:border-quanteon-primary/50 hover:bg-quanteon-primary/5",
                      isExporting && "opacity-50 cursor-not-allowed",
                    )}
                  >
                    <div
                      className={cn(
                        "p-2 rounded-lg",
                        FORMAT_COLORS[opt.value as ExportFormat],
                        format === opt.value ? "bg-current/10" : "bg-current/5",
                      )}
                    >
                      {FORMAT_ICONS[opt.value as ExportFormat]}
                    </div>
                    <span className="font-medium text-sm text-quanteon-text-primary">
                      {opt.label}
                    </span>
                    {format === opt.value && (
                      <div className="absolute top-2 right-2">
                        <Check className="h-4 w-4 text-quanteon-primary" />
                      </div>
                    )}
                  </button>
                ))}
              </div>
            </CardContent>
          </Card>

          {/* Format Description */}
          <div className="mx-6 mb-4 p-3 rounded-lg bg-quanteon-bg-secondary/50 border border-quanteon-border/50">
            <div className="flex items-start gap-3">
              <Info className="h-5 w-5 text-quanteon-primary mt-0.5 flex-shrink-0" />
              <p className="text-sm text-quanteon-text-secondary">
                {getFormatDescription(format)}
              </p>
            </div>
          </div>

          {/* Options */}
          <Card
            variant="bordered"
            className="mx-6 mb-4 rounded-xl border-quanteon-border/50"
          >
            <CardHeader
              title="Export Options"
              subtitle="Configure what data to include in the export"
              className="pb-4"
            />
            <CardContent className="pt-0 space-y-4">
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div className="flex items-center justify-between">
                  <div>
                    <p className="font-medium text-quanteon-text-primary">
                      Include Results
                    </p>
                    <p className="text-xs text-quanteon-text-secondary">
                      Simulation outputs, statistics, histograms
                    </p>
                  </div>
                  <Toggle
                    variant="checkbox"
                    checked={options.includeResults}
                    onChange={(e) =>
                      setOptions((prev) => ({
                        ...prev,
                        includeResults: e.target.checked,
                      }))
                    }
                    disabled={!hasResults || isExporting || format === "csv"}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <div>
                    <p className="font-medium text-quanteon-text-primary">
                      Include Configuration
                    </p>
                    <p className="text-xs text-quanteon-text-secondary">
                      Simulation settings, sampling method, seed
                    </p>
                  </div>
                  <Toggle
                    variant="checkbox"
                    checked={options.includeConfig}
                    onChange={(e) =>
                      setOptions((prev) => ({
                        ...prev,
                        includeConfig: e.target.checked,
                      }))
                    }
                    disabled={isExporting || format === "csv"}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <div>
                    <p className="font-medium text-quanteon-text-primary">
                      Include Metadata
                    </p>
                    <p className="text-xs text-quanteon-text-secondary">
                      Timestamps, version, tags, execution info
                    </p>
                  </div>
                  <Toggle
                    variant="checkbox"
                    checked={options.includeMetadata}
                    onChange={(e) =>
                      setOptions((prev) => ({
                        ...prev,
                        includeMetadata: e.target.checked,
                      }))
                    }
                    disabled={isExporting || format === "csv"}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <div>
                    <p className="font-medium text-quanteon-text-primary">
                      Precision (decimals)
                    </p>
                    <p className="text-xs text-quanteon-text-secondary">
                      Decimal places for numeric values
                    </p>
                  </div>
                  <Input
                    type="number"
                    min={0}
                    max={15}
                    value={options.precision}
                    onChange={(e) =>
                      setOptions((prev) => ({
                        ...prev,
                        precision: parseInt(e.target.value) || 6,
                      }))
                    }
                    disabled={isExporting}
                    className="w-24 text-center"
                  />
                </div>
              </div>

              {format === "html" && (
                <div className="pt-2 border-t border-quanteon-border/50">
                  <div className="flex items-center justify-between">
                    <div>
                      <p className="font-medium text-quanteon-text-primary">
                        Embed Charts
                      </p>
                      <p className="text-xs text-quanteon-text-secondary">
                        Include interactive Plotly.js charts (increases file
                        size)
                      </p>
                    </div>
                    <Toggle
                      variant="checkbox"
                      checked={options.includeResults}
                      onChange={(e) =>
                        setOptions((prev) => ({
                          ...prev,
                          includeResults: e.target.checked,
                        }))
                      }
                      disabled={isExporting}
                    />
                  </div>
                </div>
              )}

              {format === "csv" && (
                <div className="pt-2 border-t border-quanteon-border/50">
                  <div className="flex items-center justify-between">
                    <div>
                      <p className="font-medium text-quanteon-text-primary">
                        Include Raw Samples
                      </p>
                      <p className="text-xs text-quanteon-text-secondary">
                        Export all simulation samples (very large files)
                      </p>
                    </div>
                    <Toggle
                      variant="checkbox"
                      checked={false}
                      onChange={() => {}}
                      disabled={true}
                    />
                  </div>
                  <p className="text-xs text-quanteon-text-secondary mt-2">
                    CSV exports only summary statistics by default. Raw samples
                    would create very large files.
                  </p>
                </div>
              )}
            </CardContent>
          </Card>

          {/* Experiment Selection */}
          <Card
            variant="bordered"
            className="mx-6 mb-4 rounded-xl border-quanteon-border/50"
          >
            <CardHeader
              title={
                <div className="flex items-center justify-between w-full">
                  <span>
                    Experiments to Export ({selectedExperimentsList.length}/
                    {experiments.length})
                  </span>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={toggleAllExperiments}
                    disabled={isExporting}
                    className="gap-1.5"
                  >
                    {selectedExperiments.size === experiments.length
                      ? "Deselect All"
                      : "Select All"}
                  </Button>
                </div>
              }
              subtitle="Choose which experiments to include in the export"
              className="pb-4"
            />
            <CardContent className="pt-0 max-h-60 overflow-y-auto">
              {experiments.length === 0 ? (
                <p className="text-quanteon-text-secondary text-center py-8">
                  No experiments available
                </p>
              ) : (
                <div className="space-y-2">
                  {experiments.map((exp) => (
                    <label
                      key={exp.id}
                      className={cn(
                        "flex items-center gap-3 p-3 rounded-lg border transition-all duration-200 cursor-pointer",
                        selectedExperiments.has(exp.id)
                          ? "border-quanteon-primary/50 bg-quanteon-primary/5"
                          : "border-quanteon-border/50 hover:border-quanteon-primary/30 hover:bg-quanteon-bg-secondary/30",
                      )}
                    >
                      <Toggle
                        variant="checkbox"
                        checked={selectedExperiments.has(exp.id)}
                        onChange={() => toggleExperiment(exp.id)}
                        disabled={isExporting}
                        className="flex-shrink-0"
                      />
                      <div className="flex-1 min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="font-medium text-quanteon-text-primary truncate">
                            {exp.model.name}
                          </span>
                          {exp.isFavorite && (
                            <span className="text-warning">★</span>
                          )}
                          {exp.results && (
                            <Badge variant="success" size="sm">
                              Computed
                            </Badge>
                          )}
                        </div>
                        <div className="flex items-center gap-3 text-xs text-quanteon-text-secondary mt-1">
                          <span className="font-mono">
                            {exp.model.variables.length} variables
                          </span>
                          <span className="font-mono">
                            {exp.model.expressions.length} expressions
                          </span>
                          {exp.results && (
                            <span className="font-mono">
                              {exp.results.iterationsCompleted.toLocaleString()}{" "}
                              iterations
                            </span>
                          )}
                          <span>
                            {new Date(exp.model.updatedAt).toLocaleDateString()}
                          </span>
                        </div>
                      </div>
                    </label>
                  ))}
                </div>
              )}
            </CardContent>
          </Card>

          {/* Export Summary */}
          <Card
            variant="bordered"
            className="mx-6 mb-4 rounded-xl border-quanteon-border/50 bg-quanteon-bg-secondary/30"
          >
            <CardContent className="py-4 px-6">
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-4 text-center">
                <div>
                  <p className="text-2xl font-bold text-quanteon-text-primary">
                    {selectedExperimentsList.length}
                  </p>
                  <p className="text-xs text-quanteon-text-secondary">
                    Experiments
                  </p>
                </div>
                <div>
                  <p className="text-2xl font-bold text-quanteon-text-primary">
                    {totalIterations.toLocaleString()}
                  </p>
                  <p className="text-xs text-quanteon-text-secondary">
                    Total Iterations
                  </p>
                </div>
                <div>
                  <p className="text-2xl font-bold text-quanteon-text-primary">
                    {getEstimatedSize()} KB
                  </p>
                  <p className="text-xs text-quanteon-text-secondary">
                    Est. Size (JSON)
                  </p>
                </div>
                <div>
                  <p className="text-2xl font-bold text-quanteon-text-primary">
                    {format.toUpperCase()}
                  </p>
                  <p className="text-xs text-quanteon-text-secondary">Format</p>
                </div>
              </div>
            </CardContent>
          </Card>

          {/* Error/Success State */}
          {exportError && (
            <div className="mx-6 mb-4 p-3 rounded-lg bg-quanteon-error/10 border border-quanteon-error/30 flex items-center gap-3">
              <AlertCircle className="h-5 w-5 text-quanteon-error flex-shrink-0" />
              <p className="text-sm text-quanteon-error">{exportError}</p>
            </div>
          )}

          {exportSuccess && (
            <div className="mx-6 mb-4 p-3 rounded-lg bg-quanteon-success/10 border border-quanteon-success/30 flex items-center gap-3">
              <CheckCircle className="h-5 w-5 text-quanteon-success flex-shrink-0" />
              <p className="text-sm text-quanteon-success">
                Export completed successfully!
              </p>
            </div>
          )}

          {/* Progress Bar */}
          {isExporting && (
            <div className="mx-6 mb-4">
              <div className="flex items-center justify-between text-xs text-quanteon-text-secondary mb-1">
                <span>Exporting {format.toUpperCase()}...</span>
                <span>{exportProgress}%</span>
              </div>
              <LinearProgress value={exportProgress} className="h-2" />
            </div>
          )}

          {/* Footer */}
          <ModalFooter>
            <Button
              variant="ghost"
              onClick={onClose}
              disabled={isExporting}
              leftIcon={<X className="h-4 w-4" />}
            >
              Cancel
            </Button>
            <Button
              variant="primary"
              onClick={handleExport}
              disabled={isExporting || selectedExperimentsList.length === 0}
              loading={isExporting}
              leftIcon={<Download className="h-4 w-4" />}
            >
              {isExporting
                ? "Exporting..."
                : `Export as ${format.toUpperCase()}`}
            </Button>
          </ModalFooter>
        </div>
      </Modal>
    );
  },
);

ExportDialog.displayName = "ExportDialog";
