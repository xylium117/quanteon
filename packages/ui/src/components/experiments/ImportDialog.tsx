import React, {
  forwardRef,
  useState,
  useCallback,
  useRef,
  type ReactNode,
  type ChangeEvent,
  type DragEvent,
} from "react";
import { cn } from "@/utils/cn";
import {
  Upload,
  FileJson,
  FileSpreadsheet,
  FileText,
  CheckCircle,
  AlertCircle,
  X,
  Loader2,
  Trash2,
  Eye,
  Download,
  Plus,
  Minus,
  ChevronDown,
  ChevronUp,
  ChevronLeft,
  ChevronRight,
  Check,
  Database,
  Zap,
  ExternalLink,
  Tag,
  Copy,
  Search,
  Filter,
} from "lucide-react";
import type {
  StoredExperiment,
  ExperimentModel,
  SimulationConfig,
} from "@quanteon/core";
import {
  Modal,
  Button,
  Card,
  CardHeader,
  CardContent,
  CardFooter,
  Badge,
  StatusBadge,
  Input,
  Textarea,
  Select,
  type SelectOption,
  Tabs,
  TabsTrigger,
  TabsContent,
  Table,
  type Column,
  Dropdown,
  DropdownTrigger,
  DropdownMenu,
  type DropdownItem,
  Tooltip,
  LinearProgress,
  Toggle,
} from "@/components/ui";

interface ParsedExperiment {
  id: string;
  model: ExperimentModel;
  results?: any;
  tags: string[];
  isFavorite: boolean;
  source: "json" | "csv";
  valid: boolean;
  errors: string[];
  warnings: string[];
}

export interface ImportDialogProps {
  open: boolean;
  onClose: () => void;
  onImport: (experiments: StoredExperiment[]) => Promise<void>;
  existingExperiments?: StoredExperiment[];
  className?: string;
}

const FILE_TYPES = [
  {
    value: "json",
    label: "JSON (.json)",
    accept: ".json",
    icon: FileJson,
    color: "text-blue-500",
  },
  {
    value: "csv",
    label: "CSV (.csv)",
    accept: ".csv",
    icon: FileSpreadsheet,
    color: "text-green-500",
  },
];

export const ImportDialog = forwardRef<HTMLDivElement, ImportDialogProps>(
  ({ open, onClose, onImport, existingExperiments = [], className }, ref) => {
    const [step, setStep] = useState<
      "upload" | "review" | "mapping" | "complete"
    >("upload");
    const [files, setFiles] = useState<File[]>([]);
    const [parsedExperiments, setParsedExperiments] = useState<
      ParsedExperiment[]
    >([]);
    const [selectedExperiments, setSelectedExperiments] = useState<Set<string>>(
      new Set(),
    );
    const [importOptions, setImportOptions] = useState({
      mergeStrategy: "skip" as "skip" | "overwrite" | "rename",
      importTags: true,
      importFavorites: true,
      importResults: true,
      validateOnly: false,
    });
    const [isImporting, setIsImporting] = useState(false);
    const [importProgress, setImportProgress] = useState(0);
    const [importError, setImportError] = useState<string | null>(null);
    const [importSuccess, setImportSuccess] = useState(false);
    const [importedCount, setImportedCount] = useState(0);
    const [skippedCount, setSkippedCount] = useState(0);
    const [dragActive, setDragActive] = useState(false);
    const [expandedExperiment, setExpandedExperiment] = useState<string | null>(
      null,
    );
    const [searchTerm, setSearchTerm] = useState("");
    const [showOnlyValid, setShowOnlyValid] = useState(false);
    const fileInputRef = useRef<HTMLInputElement>(null);

    const handleDrag = useCallback((e: DragEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.type === "dragenter" || e.type === "dragover") {
        setDragActive(true);
      } else if (e.type === "dragleave") {
        setDragActive(false);
      }
    }, []);

    const handleDrop = useCallback((e: DragEvent) => {
      e.preventDefault();
      e.stopPropagation();
      setDragActive(false);

      if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
        const newFiles = Array.from(e.dataTransfer.files).filter(
          (file) => file.name.endsWith(".json") || file.name.endsWith(".csv"),
        );
        if (newFiles.length > 0) {
          setFiles((prev) => [...prev, ...newFiles]);
          parseFiles(newFiles);
        }
      }
    }, []);

    const handleFileSelect = useCallback((e: ChangeEvent<HTMLInputElement>) => {
      if (e.target.files && e.target.files.length > 0) {
        const newFiles = Array.from(e.target.files);
        setFiles((prev) => [...prev, ...newFiles]);
        parseFiles(newFiles);
      }
      e.target.value = "";
    }, []);

    const parseFiles = async (fileList: File[]) => {
      const results: ParsedExperiment[] = [];

      for (const file of fileList) {
        try {
          const text = await file.text();

          if (file.name.endsWith(".json")) {
            const parsed = parseJSON(text, file.name);
            results.push(...parsed);
          } else if (file.name.endsWith(".csv")) {
            const parsed = parseCSV(text, file.name);
            results.push(...parsed);
          }
        } catch (error) {
          results.push({
            id: `error-${Date.now()}`,
            model: {
              id: "",
              name: file.name,
              description: "",
              variables: [],
              parameters: [],
              expressions: [],
              outputVariables: [],
              createdAt: Date.now(),
              updatedAt: Date.now(),
              version: 1,
            },
            tags: [],
            isFavorite: false,
            source: file.name.endsWith(".json") ? "json" : "csv",
            valid: false,
            errors: [error instanceof Error ? error.message : "Parse failed"],
            warnings: [],
          });
        }
      }

      setParsedExperiments((prev) => [...prev, ...results]);
      setStep("review");
    };

    const parseJSON = (text: string, filename: string): ParsedExperiment[] => {
      const data = JSON.parse(text);
      const experiments: ParsedExperiment[] = [];

      const processExperiment = (exp: any, index: number): ParsedExperiment => {
        const errors: string[] = [];
        const warnings: string[] = [];

        // Validate required fields
        if (!exp.model) {
          errors.push("Missing model object");
        } else {
          if (!exp.model.name) errors.push("Experiment name is required");
          if (!exp.model.variables || !Array.isArray(exp.model.variables)) {
            errors.push("Variables array is required");
          }
          if (!exp.model.expressions || !Array.isArray(exp.model.expressions)) {
            errors.push("Expressions array is required");
          }
          if (
            !exp.model.outputVariables ||
            !Array.isArray(exp.model.outputVariables)
          ) {
            errors.push("Output variables array is required");
          }

          // Check for duplicate symbols
          const symbols = new Set<string>();
          exp.model.variables?.forEach((v: any, i: number) => {
            if (symbols.has(v.symbol))
              errors.push(`Duplicate variable symbol: ${v.symbol}`);
            symbols.add(v.symbol);
          });
          exp.model.parameters?.forEach((p: any, i: number) => {
            if (symbols.has(p.symbol))
              errors.push(`Duplicate parameter symbol: ${p.symbol}`);
            symbols.add(p.symbol);
          });
          exp.model.expressions?.forEach((e: any, i: number) => {
            if (symbols.has(e.symbol))
              errors.push(`Duplicate expression symbol: ${e.symbol}`);
            symbols.add(e.symbol);
          });
        }

        // Check for conflicts with existing experiments
        const existingName = existingExperiments.find(
          (e) => e.model.name === exp.model?.name,
        );
        if (existingName) {
          warnings.push(`Experiment "${exp.model.name}" already exists`);
        }

        return {
          id: exp.id || `import-${Date.now()}-${index}`,
          model: exp.model || {
            id: "",
            name: "",
            description: "",
            variables: [],
            parameters: [],
            expressions: [],
            outputVariables: [],
            createdAt: Date.now(),
            updatedAt: Date.now(),
            version: 1,
          },
          results: exp.results,
          tags: exp.tags || [],
          isFavorite: exp.isFavorite || false,
          source: "json",
          valid: errors.length === 0,
          errors,
          warnings,
        };
      };

      if (Array.isArray(data)) {
        data.forEach((exp, i) => experiments.push(processExperiment(exp, i)));
      } else if (data && typeof data === "object") {
        experiments.push(processExperiment(data, 0));
      } else {
        throw new Error("Invalid JSON structure: expected object or array");
      }

      return experiments;
    };

    const parseCSV = (text: string, filename: string): ParsedExperiment[] => {
      const lines = text.trim().split("\n");
      if (lines.length < 2) {
        throw new Error("CSV must have at least a header row and one data row");
      }

      const headers = lines[0]
        .split(",")
        .map((h) => h.trim().replace(/^"|"$/g, ""));
      const requiredHeaders = ["name", "description"];
      const missingHeaders = requiredHeaders.filter(
        (h) => !headers.includes(h),
      );
      if (missingHeaders.length > 0) {
        throw new Error(
          `Missing required columns: ${missingHeaders.join(", ")}`,
        );
      }

      const experiments: ParsedExperiment[] = [];

      for (let i = 1; i < lines.length; i++) {
        const values = lines[i]
          .split(",")
          .map((v) => v.trim().replace(/^"|"$/g, ""));
        const row: Record<string, string> = {};
        headers.forEach((h, idx) => {
          row[h] = values[idx] || "";
        });

        const errors: string[] = [];
        const warnings: string[] = [];

        if (!row.name) errors.push("Name is required");

        const existingName = existingExperiments.find(
          (e) => e.model.name === row.name,
        );
        if (existingName) {
          warnings.push(`Experiment "${row.name}" already exists`);
        }

        // Create a minimal experiment model from CSV row
        const model: ExperimentModel = {
          id: `import-${Date.now()}-${i}`,
          name: row.name,
          description: row.description || "",
          variables: [],
          parameters: [],
          expressions: [],
          outputVariables: [],
          tags: row.tags ? row.tags.split(";").map((t) => t.trim()) : [],
          createdAt: Date.now(),
          updatedAt: Date.now(),
          version: 1,
        };

        experiments.push({
          id: model.id,
          model,
          tags: model.tags || [],
          isFavorite: false,
          source: "csv",
          valid: errors.length === 0,
          errors,
          warnings,
        });
      }

      return experiments;
    };

    const removeFile = useCallback((index: number) => {
      setFiles((prev) => prev.filter((_, i) => i !== index));
      setParsedExperiments((prev) => prev.filter((_, i) => i !== index));
    }, []);

    const clearAll = useCallback(() => {
      setFiles([]);
      setParsedExperiments([]);
      setSelectedExperiments(new Set());
      setStep("upload");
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
      const validExperiments = parsedExperiments.filter((e) => e.valid);
      if (selectedExperiments.size === validExperiments.length) {
        setSelectedExperiments(new Set());
      } else {
        setSelectedExperiments(new Set(validExperiments.map((e) => e.id)));
      }
    }, [parsedExperiments, selectedExperiments.size]);

    const handleImport = async () => {
      const toImport = parsedExperiments.filter(
        (e) => selectedExperiments.has(e.id) && e.valid,
      );
      if (toImport.length === 0) {
        setImportError("No valid experiments selected for import");
        return;
      }

      setIsImporting(true);
      setImportProgress(0);
      setImportError(null);
      setImportedCount(0);
      setSkippedCount(0);

      try {
        const experimentsToImport: StoredExperiment[] = toImport.map((exp) => ({
          id: exp.id,
          model: exp.model,
          results: importOptions.importResults ? exp.results : undefined,
          tags: importOptions.importTags ? exp.tags : [],
          isFavorite: importOptions.importFavorites ? exp.isFavorite : false,
        }));

        // Check for conflicts based on merge strategy
        let finalExperiments = experimentsToImport;
        if (importOptions.mergeStrategy !== "rename") {
          finalExperiments = experimentsToImport
            .map((exp) => {
              const existing = existingExperiments.find(
                (e) => e.model.name === exp.model.name,
              );
              if (existing) {
                if (importOptions.mergeStrategy === "skip") {
                  setSkippedCount((c) => c + 1);
                  return null;
                } else if (importOptions.mergeStrategy === "overwrite") {
                  return { ...exp, id: existing.id };
                }
              }
              return exp;
            })
            .filter((e): e is StoredExperiment => e !== null);
        }

        // Simulate progress
        const progressInterval = setInterval(() => {
          setImportProgress((prev) => Math.min(prev + 15, 90));
        }, 100);

        await onImport(finalExperiments);

        clearInterval(progressInterval);
        setImportProgress(100);
        setImportedCount(finalExperiments.length);
        setImportSuccess(true);

        setTimeout(() => {
          onClose();
        }, 1500);
      } catch (error) {
        setImportError(
          error instanceof Error ? error.message : "Import failed",
        );
        setImportProgress(0);
      } finally {
        setIsImporting(false);
      }
    };

    const filteredExperiments = parsedExperiments.filter((exp) => {
      const matchesSearch =
        !searchTerm ||
        exp.model.name.toLowerCase().includes(searchTerm.toLowerCase()) ||
        exp.model.description
          .toLowerCase()
          .includes(searchTerm.toLowerCase()) ||
        exp.tags.some((t) =>
          t.toLowerCase().includes(searchTerm.toLowerCase()),
        );
      const matchesValid = !showOnlyValid || exp.valid;
      return matchesSearch && matchesValid;
    });

    const validCount = parsedExperiments.filter((e) => e.valid).length;
    const invalidCount = parsedExperiments.filter((e) => !e.valid).length;

    const renderUploadStep = () => (
      <div className="space-y-6">
        <div
          className={cn(
            "border-2 border-dashed rounded-xl p-8 text-center transition-all duration-200",
            "cursor-pointer",
            dragActive
              ? "border-quanteon-primary bg-quanteon-primary/5"
              : "border-quanteon-border/50 hover:border-quanteon-primary/50 hover:bg-quanteon-bg-secondary/30",
          )}
          onDragEnter={handleDrag}
          onDragLeave={handleDrag}
          onDragOver={handleDrag}
          onDrop={handleDrop}
          onClick={() => fileInputRef.current?.click()}
        >
          <input
            ref={fileInputRef}
            type="file"
            multiple
            accept=".json,.csv"
            onChange={handleFileSelect}
            className="hidden"
          />
          <Upload className="h-12 w-12 mx-auto text-quanteon-text-secondary/50 mb-4" />
          <h3 className="text-lg font-medium text-quanteon-text-primary mb-2">
            Drag & drop experiment files here
          </h3>
          <p className="text-quanteon-text-secondary mb-4">
            Or click to browse. Supports JSON and CSV formats.
          </p>
          <div className="flex items-center justify-center gap-4 text-sm text-quanteon-text-secondary">
            {FILE_TYPES.map((type) => (
              <span key={type.value} className="flex items-center gap-1.5">
                <type.icon className={cn("h-4 w-4", type.color)} />
                {type.label}
              </span>
            ))}
          </div>
        </div>

        {files.length > 0 && (
          <div className="space-y-2">
            <h4 className="text-sm font-medium text-quanteon-text-secondary">
              Selected Files
            </h4>
            {files.map((file, idx) => (
              <div
                key={idx}
                className="flex items-center justify-between p-3 rounded-lg bg-quanteon-bg-secondary/50 border border-quanteon-border/50"
              >
                <div className="flex items-center gap-3">
                  <FileJson className="h-5 w-5 text-blue-500" />
                  <div>
                    <p className="font-medium text-quanteon-text-primary">
                      {file.name}
                    </p>
                    <p className="text-xs text-quanteon-text-secondary">
                      {(file.size / 1024).toFixed(1)} KB
                    </p>
                  </div>
                </div>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => removeFile(idx)}
                  className="text-quanteon-error"
                >
                  <Trash2 className="h-4 w-4" />
                </Button>
              </div>
            ))}
            <Button
              variant="primary"
              onClick={() => setStep("review")}
              className="w-full"
              leftIcon={<ChevronRight className="h-4 w-4" />}
            >
              Review & Import ({parsedExperiments.length} experiments)
            </Button>
          </div>
        )}
      </div>
    );

    const renderReviewStep = () => (
      <div className="space-y-4">
        {/* Summary */}
        <Card variant="bordered" className="bg-quanteon-bg-secondary/30">
          <CardContent className="py-4">
            <div className="grid grid-cols-2 sm:grid-cols-4 gap-4 text-center">
              <div>
                <p className="text-2xl font-bold text-quanteon-text-primary">
                  {parsedExperiments.length}
                </p>
                <p className="text-xs text-quanteon-text-secondary">
                  Total Experiments
                </p>
              </div>
              <div>
                <p className="text-2xl font-bold text-quanteon-success">
                  {validCount}
                </p>
                <p className="text-xs text-quanteon-text-secondary">Valid</p>
              </div>
              <div>
                <p className="text-2xl font-bold text-quanteon-error">
                  {invalidCount}
                </p>
                <p className="text-xs text-quanteon-text-secondary">Invalid</p>
              </div>
              <div>
                <p className="text-2xl font-bold text-quanteon-primary">
                  {selectedExperiments.size}
                </p>
                <p className="text-xs text-quanteon-text-secondary">Selected</p>
              </div>
            </div>
          </CardContent>
        </Card>

        {/* Search & Filters */}
        <div className="flex flex-col sm:flex-row gap-3 items-stretch sm:items-center">
          <div className="relative flex-1">
            <Search className="h-4 w-4 absolute left-3 top-1/2 -translate-y-1/2 text-quanteon-text-secondary" />
            <Input
              placeholder="Search experiments..."
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              className="pl-9"
            />
          </div>
          <div className="flex items-center gap-2">
            <Toggle
              variant="checkbox"
              checked={showOnlyValid}
              onChange={(e) => setShowOnlyValid(e.target.checked)}
              label="Valid only"
              size="sm"
            />
            <Button variant="ghost" size="sm" onClick={toggleAllExperiments}>
              {selectedExperiments.size === validCount
                ? "Deselect All"
                : "Select All Valid"}
            </Button>
            {files.length > 0 && (
              <Button
                variant="ghost"
                size="sm"
                onClick={clearAll}
                leftIcon={<X className="h-3.5 w-3.5" />}
              >
                Clear All
              </Button>
            )}
          </div>
        </div>

        {/* Experiment List */}
        <div className="max-h-[500px] overflow-y-auto border border-quanteon-border/50 rounded-xl">
          {filteredExperiments.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-12 text-center">
              <FileJson className="h-12 w-12 text-quanteon-text-secondary/50 mb-4" />
              <p className="text-quanteon-text-secondary">
                No experiments match your filters
              </p>
            </div>
          ) : (
            <div className="divide-y divide-quanteon-border/50">
              {filteredExperiments.map((exp) => (
                <label
                  key={exp.id}
                  className={cn(
                    "flex items-start gap-4 p-4 transition-colors cursor-pointer",
                    selectedExperiments.has(exp.id)
                      ? "bg-quanteon-primary/5"
                      : "hover:bg-quanteon-bg-secondary/30",
                  )}
                >
                  <Toggle
                    variant="checkbox"
                    checked={selectedExperiments.has(exp.id)}
                    onChange={() => toggleExperiment(exp.id)}
                    disabled={!exp.valid || isImporting}
                  />
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="font-medium text-quanteon-text-primary truncate">
                        {exp.model.name}
                      </span>
                      {exp.valid ? (
                        <StatusBadge status="success" size="sm" label="Valid" />
                      ) : (
                        <StatusBadge status="error" size="sm" label="Invalid" />
                      )}
                      <Badge
                        variant="outline"
                        size="sm"
                        className={cn(
                          exp.source === "json"
                            ? "text-blue-500"
                            : "text-green-500",
                        )}
                      >
                        {exp.source.toUpperCase()}
                      </Badge>
                      {exp.isFavorite && (
                        <span className="text-warning">★</span>
                      )}
                    </div>
                    <p className="text-sm text-quanteon-text-secondary truncate mt-1">
                      {exp.model.description || "No description"}
                    </p>
                    <div className="flex flex-wrap gap-2 mt-2 text-xs text-quanteon-text-secondary">
                      <span className="font-mono">
                        {exp.model.variables.length} variables
                      </span>
                      <span className="font-mono">
                        {exp.model.parameters.length} params
                      </span>
                      <span className="font-mono">
                        {exp.model.expressions.length} expressions
                      </span>
                      <span className="font-mono">
                        {exp.model.outputVariables.length} outputs
                      </span>
                      {exp.tags.length > 0 && (
                        <span className="flex items-center gap-1">
                          <Tag className="h-3 w-3" />
                          {exp.tags.slice(0, 3).join(", ")}
                          {exp.tags.length > 3 && ` +${exp.tags.length - 3}`}
                        </span>
                      )}
                    </div>
                    {exp.warnings.length > 0 && (
                      <div className="mt-2 flex flex-wrap gap-1.5">
                        {exp.warnings.map((w, idx) => (
                          <Badge
                            key={idx}
                            variant="warning"
                            size="sm"
                            className="text-[10px]"
                          >
                            <AlertCircle className="h-2.5 w-2.5 mr-1" />
                            {w}
                          </Badge>
                        ))}
                      </div>
                    )}
                    {exp.errors.length > 0 && (
                      <div className="mt-2 flex flex-wrap gap-1.5">
                        {exp.errors.map((e, idx) => (
                          <Badge
                            key={idx}
                            variant="error"
                            size="sm"
                            className="text-[10px]"
                          >
                            <AlertCircle className="h-2.5 w-2.5 mr-1" />
                            {e}
                          </Badge>
                        ))}
                      </div>
                    )}
                  </div>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                      setExpandedExperiment(
                        expandedExperiment === exp.id ? null : exp.id,
                      )
                    }
                    className="flex-shrink-0"
                  >
                    {expandedExperiment === exp.id ? (
                      <ChevronUp className="h-4 w-4" />
                    ) : (
                      <ChevronDown className="h-4 w-4" />
                    )}
                  </Button>
                </label>
              ))}
            </div>
          )}
        </div>

        {/* Expanded Details */}
        {expandedExperiment && (
          <div className="p-4 bg-quanteon-bg-secondary/50 border border-quanteon-border/50 rounded-xl animate-in slide-in-from-top-2">
            {filteredExperiments.find((e) => e.id === expandedExperiment)
              ?.model && (
              <div>
                <h4 className="font-medium text-quanteon-text-primary mb-3">
                  Experiment Details
                </h4>
                <div className="grid grid-cols-2 gap-4 text-sm">
                  <div>
                    <p className="text-quanteon-text-secondary">Variables</p>
                    <pre className="font-mono text-xs text-quanteon-text-primary bg-quanteon-bg p-2 rounded max-h-40 overflow-auto">
                      {JSON.stringify(
                        filteredExperiments.find(
                          (e) => e.id === expandedExperiment,
                        )?.model.variables,
                        null,
                        2,
                      )}
                    </pre>
                  </div>
                  <div>
                    <p className="text-quanteon-text-secondary">Expressions</p>
                    <pre className="font-mono text-xs text-quanteon-text-primary bg-quanteon-bg p-2 rounded max-h-40 overflow-auto">
                      {JSON.stringify(
                        filteredExperiments.find(
                          (e) => e.id === expandedExperiment,
                        )?.model.expressions,
                        null,
                        2,
                      )}
                    </pre>
                  </div>
                </div>
              </div>
            )}
          </div>
        )}

        {/* Import Options */}
        <Card variant="bordered">
          <CardHeader title="Import Options" className="pb-4" />
          <CardContent className="pt-0 space-y-4">
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <div>
                <label className="block text-sm font-medium text-quanteon-text-secondary mb-2">
                  Merge Strategy
                </label>
                <Select
                  value={importOptions.mergeStrategy}
                  onChange={(v: string | string[] | null) =>
                    setImportOptions((prev) => ({
                      ...prev,
                      mergeStrategy: v as any,
                    }))
                  }
                  options={[
                    {
                      value: "skip",
                      label: "Skip duplicates",
                    },
                    {
                      value: "overwrite",
                      label: "Overwrite duplicates",
                    },
                    {
                      value: "rename",
                      label: "Rename duplicates",
                    },
                  ]}
                />
              </div>
              <div className="flex flex-col gap-3 justify-center">
                <Toggle
                  variant="checkbox"
                  checked={importOptions.importTags}
                  onChange={(e) =>
                    setImportOptions((prev) => ({
                      ...prev,
                      importTags: e.target.checked,
                    }))
                  }
                  label="Import tags"
                />
                <Toggle
                  variant="checkbox"
                  checked={importOptions.importFavorites}
                  onChange={(e) =>
                    setImportOptions((prev) => ({
                      ...prev,
                      importFavorites: e.target.checked,
                    }))
                  }
                  label="Import favorites"
                />
                <Toggle
                  variant="checkbox"
                  checked={importOptions.importResults}
                  onChange={(e) =>
                    setImportOptions((prev) => ({
                      ...prev,
                      importResults: e.target.checked,
                    }))
                  }
                  label="Import simulation results"
                />
              </div>
            </div>
          </CardContent>
        </Card>

        {/* Action Buttons */}
        <div className="flex justify-end gap-3 pt-4 border-t border-quanteon-border/50">
          <Button
            variant="ghost"
            onClick={() => setStep("upload")}
            leftIcon={<ChevronLeft className="h-4 w-4" />}
          >
            Back
          </Button>
          <Button
            variant="primary"
            onClick={handleImport}
            disabled={
              isImporting || selectedExperiments.size === 0 || validCount === 0
            }
            leftIcon={<Database className="h-4 w-4" />}
          >
            {isImporting
              ? "Importing..."
              : `Import ${selectedExperiments.size} Experiment(s)`}
          </Button>
        </div>
      </div>
    );

    const renderCompleteStep = () => (
      <div className="flex flex-col items-center justify-center py-16 text-center">
        <div
          className={cn(
            "h-16 w-16 rounded-full flex items-center justify-center mb-6",
            importSuccess ? "bg-quanteon-success/10" : "bg-quanteon-error/10",
          )}
        >
          {importSuccess ? (
            <CheckCircle className="h-8 w-8 text-quanteon-success" />
          ) : (
            <AlertCircle className="h-8 w-8 text-quanteon-error" />
          )}
        </div>
        <h3 className="text-xl font-semibold text-quanteon-text-primary mb-2">
          {importSuccess ? "Import Complete" : "Import Failed"}
        </h3>
        {importSuccess && (
          <div className="space-y-2 text-quanteon-text-secondary mb-6">
            <p>
              Successfully imported{" "}
              <span className="font-bold text-quanteon-text-primary">
                {importedCount}
              </span>{" "}
              experiment(s)
            </p>
            {skippedCount > 0 && (
              <p>
                Skipped{" "}
                <span className="font-bold text-quanteon-warning">
                  {skippedCount}
                </span>{" "}
                duplicate(s)
              </p>
            )}
          </div>
        )}
        {importError && (
          <p className="text-quanteon-error mb-6 max-w-md">{importError}</p>
        )}
        <div className="flex gap-3">
          {importSuccess && (
            <Button
              variant="secondary"
              onClick={() => {
                clearAll();
                setStep("upload");
              }}
              leftIcon={<Plus className="h-4 w-4" />}
            >
              Import More
            </Button>
          )}
          <Button
            variant="primary"
            onClick={onClose}
            leftIcon={<Check className="h-4 w-4" />}
          >
            {importSuccess ? "Done" : "Close"}
          </Button>
        </div>
      </div>
    );

    return (
      <Modal
        ref={ref}
        open={open}
        onClose={onClose}
        title="Import Experiments"
        description={
          step === "upload"
            ? "Upload JSON or CSV files to import experiments"
            : undefined
        }
        size="xl"
        closeOnOverlayClick={!isImporting && step !== "complete"}
        closeOnEscape={!isImporting && step !== "complete"}
        className={cn("max-w-4xl", className)}
      >
        <div className="h-full flex flex-col">
          {/* Step Indicator */}
          <div className="flex items-center justify-between px-6 py-4 border-b border-quanteon-border/50 bg-quanteon-bg-secondary/30">
            {["upload", "review", "complete"].map((s, idx) => (
              <div key={s} className="flex items-center gap-2">
                <div
                  className={cn(
                    "w-8 h-8 rounded-full flex items-center justify-center text-sm font-medium transition-colors",
                    step === s || (step === "complete" && idx < 2)
                      ? "bg-quanteon-primary text-quanteon-bg"
                      : "bg-quanteon-bg-secondary text-quanteon-text-secondary",
                  )}
                >
                  {step === s || (step === "complete" && idx < 2) ? (
                    <Check className="h-4 w-4" />
                  ) : (
                    idx + 1
                  )}
                </div>
                <span
                  className={cn(
                    "text-sm font-medium hidden sm:block",
                    step === s
                      ? "text-quanteon-primary"
                      : "text-quanteon-text-secondary",
                  )}
                >
                  {s.charAt(0).toUpperCase() + s.slice(1)}
                </span>
                {idx < 2 && (
                  <div
                    className={cn(
                      "h-0.5 w-16 hidden sm:block",
                      step === "review" || step === "complete"
                        ? "bg-quanteon-primary"
                        : "bg-quanteon-border",
                    )}
                  />
                )}
              </div>
            ))}
          </div>

          {/* Step Content */}
          <div className="flex-1 overflow-y-auto p-6">
            {step === "upload" && renderUploadStep()}
            {step === "review" && renderReviewStep()}
            {step === "complete" && renderCompleteStep()}
          </div>

          {/* Progress Bar during import */}
          {isImporting && (
            <div className="px-6 py-4 border-t border-quanteon-border/50 bg-quanteon-bg-secondary/30">
              <div className="flex items-center justify-between text-xs text-quanteon-text-secondary mb-2">
                <span>Importing experiments...</span>
                <span>{importProgress}%</span>
              </div>
              <LinearProgress value={importProgress} className="h-2" />
            </div>
          )}
        </div>
      </Modal>
    );
  },
);

ImportDialog.displayName = "ImportDialog";
