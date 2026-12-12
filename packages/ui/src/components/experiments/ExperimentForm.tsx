import React, {
  forwardRef,
  useState,
  useEffect,
  useCallback,
  type ChangeEvent,
  type FormEvent,
} from "react";
import { cn } from "@/utils/cn";
import {
  Save,
  X,
  Loader2,
  AlertCircle,
  CheckCircle,
  Tag,
  Plus,
  Trash2,
  ArrowUp,
  ArrowDown,
  GripVertical,
} from "lucide-react";
import type {
  ExperimentModel,
  RandomVariable,
  DeterministicParameter,
  Expression,
  OutputVariable,
  DistributionType,
  DistributionParameter,
} from "@quanteon/core";
import {
  Button,
  Input,
  Textarea,
  Select,
  type SelectOption,
  Badge,
  Card,
  CardHeader,
  CardContent,
  CardFooter,
  Tabs,
  Tooltip,
  Dropdown,
  DropdownTrigger,
} from "@/components/ui";
import {
  DISTRIBUTION_DEFINITIONS,
  DEFAULT_DISTRIBUTIONS,
  DISTRIBUTION_OPTIONS,
} from "./distributions";

export interface ExperimentFormProps {
  initialData?: Partial<ExperimentModel>;
  onSubmit: (data: ExperimentModel) => void | Promise<void>;
  onCancel: () => void;
  isLoading?: boolean;
  title?: string;
  submitLabel?: string;
  mode?: "create" | "edit";
  distributions?: DistributionType[];
  availableVariables?: string[];
  className?: string;
}

interface VariableFormData extends RandomVariable {
  _tempId: string;
}

interface ParameterFormData extends DeterministicParameter {
  _tempId: string;
}

interface ExpressionFormData extends Expression {
  _tempId: string;
}

interface OutputFormData extends OutputVariable {
  _tempId: string;
}

interface FormData extends Omit<
  ExperimentModel,
  "variables" | "parameters" | "expressions" | "outputVariables"
> {
  variables: VariableFormData[];
  parameters: ParameterFormData[];
  expressions: ExpressionFormData[];
  outputVariables: OutputFormData[];
}

const generateId = (prefix: string) =>
  `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;

const createEmptyVariable = (): VariableFormData => ({
  id: generateId("var"),
  name: "",
  symbol: "",
  distribution: "normal",
  parameters: {},
  description: "",
  _tempId: generateId("var"),
});

const createEmptyParameter = (): ParameterFormData => ({
  id: generateId("param"),
  name: "",
  symbol: "",
  value: 0,
  description: "",
  _tempId: generateId("param"),
});

const createEmptyExpression = (): ExpressionFormData => ({
  id: generateId("expr"),
  name: "",
  symbol: "",
  formula: "",
  dependencies: [],
  description: "",
  _tempId: generateId("expr"),
});

const createEmptyOutput = (): OutputFormData => ({
  id: generateId("out"),
  name: "",
  symbol: "",
  expressionId: "",
  description: "",
  _tempId: generateId("out"),
});

export const ExperimentForm = forwardRef<HTMLFormElement, ExperimentFormProps>(
  (
    {
      initialData,
      onSubmit,
      onCancel,
      isLoading = false,
      title,
      submitLabel,
      mode = "create",
      distributions = DEFAULT_DISTRIBUTIONS,
      availableVariables = [],
      className,
    },
    ref,
  ) => {
    const [formData, setFormData] = useState<FormData>({
      id: initialData?.id || generateId("exp"),
      name: initialData?.name || "",
      description: initialData?.description || "",
      variables:
        initialData?.variables?.map((v) => ({ ...v, _tempId: v.id })) || [],
      parameters:
        initialData?.parameters?.map((p) => ({ ...p, _tempId: p.id })) || [],
      expressions:
        initialData?.expressions?.map((e) => ({ ...e, _tempId: e.id })) || [],
      outputVariables:
        initialData?.outputVariables?.map((o) => ({ ...o, _tempId: o.id })) ||
        [],
      constraints: initialData?.constraints || [],
      version: initialData?.version || 1,
      createdAt: initialData?.createdAt || Date.now(),
      updatedAt: Date.now(),
    });

    const [errors, setErrors] = useState<Record<string, string>>({});
    const [touched, setTouched] = useState<Record<string, boolean>>({});
    const [activeTab, setActiveTab] = useState<
      "basic" | "variables" | "parameters" | "expressions" | "outputs"
    >("basic");
    const [showDistributionParams, setShowDistributionParams] = useState<
      string | null
    >(null);

    // Validate form
    const validate = useCallback(() => {
      const newErrors: Record<string, string> = {};

      if (!formData.name?.trim()) {
        newErrors.name = "Experiment name is required";
      }

      if (!formData.description?.trim()) {
        newErrors.description = "Description is required";
      }

      // Validate variables
      formData.variables?.forEach((v: VariableFormData, idx: number) => {
        if (!v.name?.trim()) {
          newErrors[`variables.${idx}.name`] = "Variable name is required";
        }
        if (!v.symbol?.trim()) {
          newErrors[`variables.${idx}.symbol`] = "Symbol is required";
        }
        if (!v.distribution) {
          newErrors[`variables.${idx}.distribution`] =
            "Distribution is required";
        }
        // Check for duplicate symbols
        const duplicateIdx = formData.variables?.findIndex(
          (other: VariableFormData, i: number) =>
            i !== idx && other.symbol === v.symbol,
        );
        if (duplicateIdx !== -1 && duplicateIdx !== undefined) {
          newErrors[`variables.${idx}.symbol`] =
            `Symbol "${v.symbol}" is already used`;
        }
      });

      // Validate parameters
      formData.parameters?.forEach((p: ParameterFormData, idx: number) => {
        if (!p.name?.trim()) {
          newErrors[`parameters.${idx}.name`] = "Parameter name is required";
        }
        if (!p.symbol?.trim()) {
          newErrors[`parameters.${idx}.symbol`] = "Symbol is required";
        }
        // Check for duplicate symbols across variables and parameters
        const varDuplicate = formData.variables?.find(
          (v: VariableFormData) => v.symbol === p.symbol,
        );
        const paramDuplicate = formData.parameters?.findIndex(
          (other: ParameterFormData, i: number) =>
            i !== idx && other.symbol === p.symbol,
        );
        if (
          varDuplicate ||
          (paramDuplicate !== -1 && paramDuplicate !== undefined)
        ) {
          newErrors[`parameters.${idx}.symbol`] =
            `Symbol "${p.symbol}" is already used`;
        }
      });

      // Validate expressions
      formData.expressions?.forEach((e: ExpressionFormData, idx: number) => {
        if (!e.name?.trim()) {
          newErrors[`expressions.${idx}.name`] = "Expression name is required";
        }
        if (!e.symbol?.trim()) {
          newErrors[`expressions.${idx}.symbol`] = "Symbol is required";
        }
        if (!e.formula?.trim()) {
          newErrors[`expressions.${idx}.formula`] = "Formula is required";
        }
        // Check for duplicate symbols
        const duplicateIdx = formData.expressions?.findIndex(
          (other: ExpressionFormData, i: number) =>
            i !== idx && other.symbol === e.symbol,
        );
        if (duplicateIdx !== -1 && duplicateIdx !== undefined) {
          newErrors[`expressions.${idx}.symbol`] =
            `Symbol "${e.symbol}" is already used`;
        }
      });

      // Validate outputs
      formData.outputVariables?.forEach((o: OutputFormData, idx: number) => {
        if (!o.name?.trim()) {
          newErrors[`outputs.${idx}.name`] = "Output name is required";
        }
        if (!o.symbol?.trim()) {
          newErrors[`outputs.${idx}.symbol`] = "Symbol is required";
        }
        if (!o.expressionId) {
          newErrors[`outputs.${idx}.expressionId`] =
            "Must select an expression";
        }
      });

      setErrors(newErrors);
      return Object.keys(newErrors).length === 0;
    }, [formData]);

    const handleSubmit = async (e: FormEvent) => {
      e.preventDefault();
      setTouched({
        name: true,
        description: true,
      });

      if (!validate()) return;

      const submitData: ExperimentModel = {
        id: formData.id!,
        name: formData.name!,
        description: formData.description!,
        variables: (formData.variables || []).map(({ _tempId, ...v }) => v),
        parameters: (formData.parameters || []).map(({ _tempId, ...p }) => p),
        expressions: (formData.expressions || []).map(({ _tempId, ...e }) => e),
        outputVariables: (formData.outputVariables || []).map(
          ({ _tempId, ...o }) => o,
        ),
        constraints: formData.constraints || [],
        version: (formData.version || 0) + 1,
        createdAt: formData.createdAt || Date.now(),
        updatedAt: Date.now(),
      };

      await onSubmit(submitData);
    };

    const updateField = useCallback(
      (field: keyof ExperimentModel, value: any) => {
        setFormData((prev) => ({ ...prev, [field]: value }));
      },
      [],
    );

    const updateNestedField = useCallback(
      (
        arrayField: keyof ExperimentModel,
        index: number,
        field: string,
        value: any,
      ) => {
        setFormData((prev) => {
          const arr = [...((prev[arrayField] as any[]) || [])];
          arr[index] = { ...arr[index], [field]: value };
          return { ...prev, [arrayField]: arr };
        });
      },
      [],
    );

    const addItem = useCallback(
      (arrayField: keyof ExperimentModel, creator: () => any) => {
        setFormData((prev) => {
          const arr = [...((prev[arrayField] as any[]) || [])];
          arr.push(creator());
          return { ...prev, [arrayField]: arr };
        });
      },
      [],
    );

    const removeItem = useCallback(
      (arrayField: keyof ExperimentModel, index: number) => {
        setFormData((prev) => {
          const arr = [...((prev[arrayField] as any[]) || [])];
          arr.splice(index, 1);
          return { ...prev, [arrayField]: arr };
        });
      },
      [],
    );

    const moveItem = useCallback(
      (
        arrayField: keyof ExperimentModel,
        fromIndex: number,
        toIndex: number,
      ) => {
        setFormData((prev) => {
          const arr = [...((prev[arrayField] as any[]) || [])];
          const [item] = arr.splice(fromIndex, 1);
          arr.splice(toIndex, 0, item);
          return { ...prev, [arrayField]: arr };
        });
      },
      [],
    );

    const getDistributionParams = (
      distribution: DistributionType,
    ): DistributionParameter[] => {
      const def = DISTRIBUTION_DEFINITIONS.find(
        (d: (typeof DISTRIBUTION_DEFINITIONS)[0]) => d.type === distribution,
      );
      return def?.parameters || [];
    };

    const renderDistributionParams = (variable: VariableFormData) => {
      const params = getDistributionParams(variable.distribution);
      const currentParams = variable.parameters || {};

      return (
        <div className="mt-3 p-3 rounded-lg bg-quanteon-bg-secondary/50 border border-quanteon-border/50 space-y-3">
          <h5 className="text-xs font-medium text-quanteon-text-secondary uppercase tracking-wider">
            Distribution Parameters
          </h5>
          {params.map((param) => (
            <div
              key={param.name}
              className="flex flex-col sm:flex-row gap-3 items-start sm:items-center"
            >
              <label className="text-sm text-quanteon-text-secondary min-w-[140px] flex items-center gap-1">
                {param.label}
                {param.type === "probability" && (
                  <span className="text-xs text-quanteon-text-secondary">
                    (0-1)
                  </span>
                )}
                {param.type === "positive" && (
                  <span className="text-xs text-quanteon-text-secondary">
                    {"(>0)"}
                  </span>
                )}
                {param.type === "integer" && (
                  <span className="text-xs text-quanteon-text-secondary">
                    (int)
                  </span>
                )}
              </label>
              <Input
                type={param.type === "integer" ? "number" : "text"}
                value={
                  currentParams[param.name]?.toString() ||
                  param.defaultValue.toString()
                }
                onChange={(e) => {
                  const rawValue = e.target.value;
                  let value: number | number[];
                  if (param.type === "array") {
                    value = rawValue
                      .split(",")
                      .map((v) => parseFloat(v.trim()))
                      .filter((v) => !isNaN(v));
                  } else {
                    value = parseFloat(rawValue);
                  }
                  if (
                    (Array.isArray(value) && value.length > 0) ||
                    (!Array.isArray(value) && !isNaN(value))
                  ) {
                    const varIdx =
                      formData.variables?.findIndex(
                        (v: VariableFormData) => v._tempId === variable._tempId,
                      ) ?? 0;
                    updateNestedField(
                      "variables",
                      varIdx,
                      `parameters.${param.name}`,
                      value,
                    );
                  }
                }}
                placeholder={param.defaultValue.toString()}
                className="flex-1"
              />
              <span className="text-xs text-quanteon-text-secondary">
                {param.description}
              </span>
            </div>
          ))}
        </div>
      );
    };

    // Define tabs for the UI Tabs component
    const tabs = [
      { value: "basic", label: "Basic Info" },
      {
        value: "variables",
        label: `Variables (${formData.variables?.length || 0})`,
      },
      {
        value: "parameters",
        label: `Parameters (${formData.parameters?.length || 0})`,
      },
      {
        value: "expressions",
        label: `Expressions (${formData.expressions?.length || 0})`,
      },
      {
        value: "outputs",
        label: `Outputs (${formData.outputVariables?.length || 0})`,
      },
    ];

    return (
      <Card variant="elevated" className={cn("max-w-4xl mx-auto", className)}>
        <CardHeader
          title={
            title ||
            (mode === "create" ? "Create Experiment" : "Edit Experiment")
          }
          subtitle={
            mode === "create"
              ? "Define your simulation model with variables, parameters, and expressions"
              : `Editing ${initialData?.name || "experiment"}`
          }
        />

        <form ref={ref} onSubmit={handleSubmit} className="space-y-0">
          <Tabs
            tabs={tabs}
            value={activeTab}
            onChange={(value: string) =>
              setActiveTab(
                value as
                  | "basic"
                  | "variables"
                  | "parameters"
                  | "expressions"
                  | "outputs",
              )
            }
            className="border-b border-quanteon-border"
          >
            <div style={{ display: "none" }} />
          </Tabs>

          {/* Basic Info Tab */}
          {activeTab === "basic" && (
            <CardContent className="p-6 space-y-4">
              <div>
                <label
                  htmlFor="name"
                  className="block text-sm font-medium text-quanteon-text-secondary mb-1"
                >
                  Experiment Name <span className="text-quanteon-error">*</span>
                </label>
                <Input
                  id="name"
                  value={formData.name || ""}
                  onChange={(e) => updateField("name", e.target.value)}
                  onBlur={() => setTouched((prev) => ({ ...prev, name: true }))}
                  placeholder="e.g., Portfolio Loss Model"
                  error={touched.name ? errors.name : undefined}
                  className="w-full"
                />
                {touched.name && errors.name && (
                  <p className="mt-1 text-sm text-quanteon-error flex items-center gap-1">
                    <AlertCircle className="h-3.5 w-3.5" /> {errors.name}
                  </p>
                )}
              </div>

              <div>
                <label
                  htmlFor="description"
                  className="block text-sm font-medium text-quanteon-text-secondary mb-1"
                >
                  Description <span className="text-quanteon-error">*</span>
                </label>
                <Textarea
                  id="description"
                  value={formData.description || ""}
                  onChange={(e) => updateField("description", e.target.value)}
                  onBlur={() =>
                    setTouched((prev) => ({ ...prev, description: true }))
                  }
                  placeholder="Describe your experiment model..."
                  rows={3}
                  error={touched.description ? errors.description : undefined}
                  className="w-full"
                />
                {touched.description && errors.description && (
                  <p className="mt-1 text-sm text-quanteon-error flex items-center gap-1">
                    <AlertCircle className="h-3.5 w-3.5" /> {errors.description}
                  </p>
                )}
              </div>
            </CardContent>
          )}

          {/* Variables Tab */}
          {activeTab === "variables" && (
            <CardContent className="p-6 space-y-4">
              <div className="flex items-center justify-between">
                <h4 className="font-medium text-quanteon-text-primary">
                  Random Variables
                </h4>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => addItem("variables", createEmptyVariable)}
                  leftIcon={<Plus className="h-3.5 w-3.5" />}
                >
                  Add Variable
                </Button>
              </div>

              {formData.variables?.length === 0 ? (
                <div className="text-center py-12 text-quanteon-text-secondary">
                  <p>
                    No variables defined yet. Click "Add Variable" to create
                    one.
                  </p>
                </div>
              ) : (
                <div className="space-y-4">
                  {formData.variables?.map(
                    (variable: VariableFormData, idx) => (
                      <Card
                        key={variable._tempId || idx}
                        variant="bordered"
                        className="p-4"
                      >
                        <div className="flex items-start justify-between gap-4 mb-4">
                          <div className="flex-1">
                            <div className="flex items-center gap-2 mb-3">
                              <Badge
                                variant="outline"
                                size="sm"
                                className="font-mono"
                              >
                                {variable.symbol || `var_${idx + 1}`}
                              </Badge>
                              <span className="text-xs text-quanteon-text-secondary">
                                Variable #{idx + 1}
                              </span>
                            </div>
                          </div>
                          <div className="flex items-center gap-2">
                            <Tooltip content="Move up">
                              <button
                                type="button"
                                onClick={() =>
                                  idx > 0 && moveItem("variables", idx, idx - 1)
                                }
                                disabled={idx === 0}
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary disabled:opacity-50"
                              >
                                <ArrowUp className="h-4 w-4" />
                              </button>
                            </Tooltip>
                            <Tooltip content="Move down">
                              <button
                                type="button"
                                onClick={() =>
                                  idx < (formData.variables?.length || 0) - 1 &&
                                  moveItem("variables", idx, idx + 1)
                                }
                                disabled={
                                  idx >= (formData.variables?.length || 0) - 1
                                }
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary disabled:opacity-50"
                              >
                                <ArrowDown className="h-4 w-4" />
                              </button>
                            </Tooltip>
                            <Tooltip content="Delete">
                              <button
                                type="button"
                                onClick={() => removeItem("variables", idx)}
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-error hover:bg-quanteon-error/10"
                              >
                                <Trash2 className="h-4 w-4" />
                              </button>
                            </Tooltip>
                          </div>
                        </div>

                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                          <div>
                            <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                              Name *
                            </label>
                            <Input
                              value={variable.name}
                              onChange={(e) =>
                                updateNestedField(
                                  "variables",
                                  idx,
                                  "name",
                                  e.target.value,
                                )
                              }
                              placeholder="Variable name"
                              error={errors[`variables.${idx}.name`]}
                              className="w-full"
                            />
                          </div>
                          <div>
                            <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                              Symbol *
                            </label>
                            <Input
                              value={variable.symbol}
                              onChange={(e) =>
                                updateNestedField(
                                  "variables",
                                  idx,
                                  "symbol",
                                  e.target.value,
                                )
                              }
                              placeholder="e.g., X, sigma, mu"
                              error={errors[`variables.${idx}.symbol`]}
                              className="w-full font-mono"
                            />
                          </div>
                          <div>
                            <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                              Distribution *
                            </label>
                            <Select
                              value={variable.distribution}
                              onChange={(value: string | string[] | null) => {
                                updateNestedField(
                                  "variables",
                                  idx,
                                  "distribution",
                                  value as DistributionType,
                                );
                                // Reset parameters when distribution changes
                                const def = DISTRIBUTION_DEFINITIONS.find(
                                  (d) => d.type === value,
                                );
                                if (def) {
                                  const newParams: Record<string, number> = {};
                                  def.parameters.forEach((p) => {
                                    newParams[p.name] =
                                      p.defaultValue as number;
                                  });
                                  updateNestedField(
                                    "variables",
                                    idx,
                                    "parameters",
                                    newParams,
                                  );
                                }
                              }}
                              options={DISTRIBUTION_OPTIONS.filter((o) =>
                                distributions.includes(
                                  o.value as DistributionType,
                                ),
                              )}
                              error={errors[`variables.${idx}.distribution`]}
                              className="w-full"
                            />
                          </div>
                          <div>
                            <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                              Description
                            </label>
                            <Input
                              value={variable.description || ""}
                              onChange={(e) =>
                                updateNestedField(
                                  "variables",
                                  idx,
                                  "description",
                                  e.target.value,
                                )
                              }
                              placeholder="Optional description"
                              className="w-full"
                            />
                          </div>
                        </div>

                        {showDistributionParams === variable._tempId &&
                          renderDistributionParams(variable)}

                        <div className="mt-3 flex items-center gap-2">
                          <Button
                            variant="ghost"
                            size="sm"
                            onClick={() =>
                              setShowDistributionParams(
                                showDistributionParams === variable._tempId
                                  ? null
                                  : variable._tempId!,
                              )
                            }
                            leftIcon={<GripVertical className="h-3.5 w-3.5" />}
                          >
                            {showDistributionParams === variable._tempId
                              ? "Hide"
                              : "Show"}{" "}
                            Parameters
                          </Button>
                        </div>
                      </Card>
                    ),
                  )}
                </div>
              )}
            </CardContent>
          )}

          {/* Parameters Tab */}
          {activeTab === "parameters" && (
            <CardContent className="p-6 space-y-4">
              <div className="flex items-center justify-between">
                <h4 className="font-medium text-quanteon-text-primary">
                  Deterministic Parameters
                </h4>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => addItem("parameters", createEmptyParameter)}
                  leftIcon={<Plus className="h-3.5 w-3.5" />}
                >
                  Add Parameter
                </Button>
              </div>

              {formData.parameters?.length === 0 ? (
                <div className="text-center py-12 text-quanteon-text-secondary">
                  <p>
                    No parameters defined yet. Click "Add Parameter" to create
                    one.
                  </p>
                </div>
              ) : (
                <div className="space-y-3">
                  {formData.parameters?.map(
                    (parameter: ParameterFormData, idx) => (
                      <Card
                        key={parameter._tempId || idx}
                        variant="bordered"
                        className="p-4"
                      >
                        <div className="flex items-center justify-between gap-4">
                          <div className="flex-1 grid grid-cols-1 sm:grid-cols-3 gap-4">
                            <div>
                              <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                                Name *
                              </label>
                              <Input
                                value={parameter.name}
                                onChange={(e) =>
                                  updateNestedField(
                                    "parameters",
                                    idx,
                                    "name",
                                    e.target.value,
                                  )
                                }
                                placeholder="Parameter name"
                                error={errors[`parameters.${idx}.name`]}
                                className="w-full"
                              />
                            </div>
                            <div>
                              <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                                Symbol *
                              </label>
                              <Input
                                value={parameter.symbol}
                                onChange={(e) =>
                                  updateNestedField(
                                    "parameters",
                                    idx,
                                    "symbol",
                                    e.target.value,
                                  )
                                }
                                placeholder="e.g., K, r, T"
                                error={errors[`parameters.${idx}.symbol`]}
                                className="w-full font-mono"
                              />
                            </div>
                            <div>
                              <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                                Value *
                              </label>
                              <Input
                                type="number"
                                step="any"
                                value={parameter.value}
                                onChange={(e) =>
                                  updateNestedField(
                                    "parameters",
                                    idx,
                                    "value",
                                    parseFloat(e.target.value) || 0,
                                  )
                                }
                                placeholder="0"
                                className="w-full font-mono"
                              />
                            </div>
                          </div>
                          <div className="flex items-center gap-2">
                            <Tooltip content="Move up">
                              <button
                                type="button"
                                onClick={() =>
                                  idx > 0 &&
                                  moveItem("parameters", idx, idx - 1)
                                }
                                disabled={idx === 0}
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary disabled:opacity-50"
                              >
                                <ArrowUp className="h-4 w-4" />
                              </button>
                            </Tooltip>
                            <Tooltip content="Move down">
                              <button
                                type="button"
                                onClick={() =>
                                  idx <
                                    (formData.parameters?.length || 0) - 1 &&
                                  moveItem("parameters", idx, idx + 1)
                                }
                                disabled={
                                  idx >= (formData.parameters?.length || 0) - 1
                                }
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary disabled:opacity-50"
                              >
                                <ArrowDown className="h-4 w-4" />
                              </button>
                            </Tooltip>
                            <Tooltip content="Delete">
                              <button
                                type="button"
                                onClick={() => removeItem("parameters", idx)}
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-error hover:bg-quanteon-error/10"
                              >
                                <Trash2 className="h-4 w-4" />
                              </button>
                            </Tooltip>
                          </div>
                        </div>
                        <div className="mt-3">
                          <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                            Description
                          </label>
                          <Input
                            value={parameter.description || ""}
                            onChange={(e) =>
                              updateNestedField(
                                "parameters",
                                idx,
                                "description",
                                e.target.value,
                              )
                            }
                            placeholder="Optional description"
                            className="w-full"
                          />
                        </div>
                      </Card>
                    ),
                  )}
                </div>
              )}
            </CardContent>
          )}

          {/* Expressions Tab */}
          {activeTab === "expressions" && (
            <CardContent className="p-6 space-y-4">
              <div className="flex items-center justify-between">
                <h4 className="font-medium text-quanteon-text-primary">
                  Expressions
                </h4>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => addItem("expressions", createEmptyExpression)}
                  leftIcon={<Plus className="h-3.5 w-3.5" />}
                >
                  Add Expression
                </Button>
              </div>

              <div className="text-sm text-quanteon-text-secondary p-3 rounded-lg bg-quanteon-bg-secondary/50 border border-quanteon-border/50">
                <strong>Available symbols:</strong>{" "}
                {[
                  ...(formData.variables || []).map((v) => v.symbol),
                  ...(formData.parameters || []).map((p) => p.symbol),
                ].join(", ") || "None defined yet"}
              </div>

              {formData.expressions?.length === 0 ? (
                <div className="text-center py-12 text-quanteon-text-secondary">
                  <p>
                    No expressions defined yet. Click "Add Expression" to create
                    one.
                  </p>
                </div>
              ) : (
                <div className="space-y-4">
                  {formData.expressions?.map(
                    (expression: ExpressionFormData, idx) => (
                      <Card
                        key={expression._tempId || idx}
                        variant="bordered"
                        className="p-4"
                      >
                        <div className="flex items-start justify-between gap-4 mb-4">
                          <div className="flex-1">
                            <div className="flex items-center gap-2 mb-3">
                              <Badge
                                variant="outline"
                                size="sm"
                                className="font-mono"
                              >
                                {expression.symbol || `expr_${idx + 1}`}
                              </Badge>
                              <span className="text-xs text-quanteon-text-secondary">
                                Expression #{idx + 1}
                              </span>
                            </div>
                          </div>
                          <div className="flex items-center gap-2">
                            <Tooltip content="Move up">
                              <button
                                type="button"
                                onClick={() =>
                                  idx > 0 &&
                                  moveItem("expressions", idx, idx - 1)
                                }
                                disabled={idx === 0}
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary disabled:opacity-50"
                              >
                                <ArrowUp className="h-4 w-4" />
                              </button>
                            </Tooltip>
                            <Tooltip content="Move down">
                              <button
                                type="button"
                                onClick={() =>
                                  idx <
                                    (formData.expressions?.length || 0) - 1 &&
                                  moveItem("expressions", idx, idx + 1)
                                }
                                disabled={
                                  idx >= (formData.expressions?.length || 0) - 1
                                }
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary disabled:opacity-50"
                              >
                                <ArrowDown className="h-4 w-4" />
                              </button>
                            </Tooltip>
                            <Tooltip content="Delete">
                              <button
                                type="button"
                                onClick={() => removeItem("expressions", idx)}
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-error hover:bg-quanteon-error/10"
                              >
                                <Trash2 className="h-4 w-4" />
                              </button>
                            </Tooltip>
                          </div>
                        </div>

                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                          <div>
                            <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                              Name *
                            </label>
                            <Input
                              value={expression.name}
                              onChange={(e) =>
                                updateNestedField(
                                  "expressions",
                                  idx,
                                  "name",
                                  e.target.value,
                                )
                              }
                              placeholder="Expression name"
                              error={errors[`expressions.${idx}.name`]}
                              className="w-full"
                            />
                          </div>
                          <div>
                            <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                              Symbol *
                            </label>
                            <Input
                              value={expression.symbol}
                              onChange={(e) =>
                                updateNestedField(
                                  "expressions",
                                  idx,
                                  "symbol",
                                  e.target.value,
                                )
                              }
                              placeholder="e.g., portfolio_value, payoff"
                              error={errors[`expressions.${idx}.symbol`]}
                              className="w-full font-mono"
                            />
                          </div>
                        </div>

                        <div className="mt-3">
                          <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                            Formula *
                          </label>
                          <Textarea
                            value={expression.formula}
                            onChange={(e) =>
                              updateNestedField(
                                "expressions",
                                idx,
                                "formula",
                                e.target.value,
                              )
                            }
                            placeholder="e.g., max(S_T - K, 0) or S_T * exp(r * T)"
                            rows={2}
                            error={errors[`expressions.${idx}.formula`]}
                            className="w-full font-mono text-sm"
                          />
                          {errors[`expressions.${idx}.formula`] && (
                            <p className="mt-1 text-sm text-quanteon-error flex items-center gap-1">
                              <AlertCircle className="h-3.5 w-3.5" />{" "}
                              {errors[`expressions.${idx}.formula`]}
                            </p>
                          )}
                        </div>

                        <div className="mt-3">
                          <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                            Description
                          </label>
                          <Input
                            value={expression.description || ""}
                            onChange={(e) =>
                              updateNestedField(
                                "expressions",
                                idx,
                                "description",
                                e.target.value,
                              )
                            }
                            placeholder="Optional description"
                            className="w-full"
                          />
                        </div>

                        <div className="mt-3">
                          <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                            Dependencies (auto-detected from formula)
                          </label>
                          <div className="flex flex-wrap gap-1.5">
                            {expression.dependencies?.map((dep, dIdx) => (
                              <Badge
                                key={dIdx}
                                variant="outline"
                                size="sm"
                                className="font-mono"
                              >
                                {dep}
                              </Badge>
                            ))}
                            {(!expression.dependencies ||
                              expression.dependencies.length === 0) && (
                              <span className="text-xs text-quanteon-text-secondary">
                                None detected
                              </span>
                            )}
                          </div>
                        </div>
                      </Card>
                    ),
                  )}
                </div>
              )}
            </CardContent>
          )}

          {/* Outputs Tab */}
          {activeTab === "outputs" && (
            <CardContent className="p-6 space-y-4">
              <div className="flex items-center justify-between">
                <h4 className="font-medium text-quanteon-text-primary">
                  Output Variables
                </h4>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => addItem("outputVariables", createEmptyOutput)}
                  leftIcon={<Plus className="h-3.5 w-3.5" />}
                >
                  Add Output
                </Button>
              </div>

              <div className="text-sm text-quanteon-text-secondary p-3 rounded-lg bg-quanteon-bg-secondary/50 border border-quanteon-border/50">
                <strong>Available expressions:</strong>{" "}
                {formData.expressions?.map((e) => e.symbol).join(", ") ||
                  "None defined yet"}
              </div>

              {formData.outputVariables?.length === 0 ? (
                <div className="text-center py-12 text-quanteon-text-secondary">
                  <p>
                    No outputs defined yet. Click "Add Output" to create one.
                  </p>
                </div>
              ) : (
                <div className="space-y-3">
                  {formData.outputVariables?.map(
                    (output: OutputFormData, idx) => (
                      <Card
                        key={output._tempId || idx}
                        variant="bordered"
                        className="p-4"
                      >
                        <div className="flex items-center justify-between gap-4">
                          <div className="flex-1 grid grid-cols-1 sm:grid-cols-3 gap-4">
                            <div>
                              <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                                Name *
                              </label>
                              <Input
                                value={output.name}
                                onChange={(e) =>
                                  updateNestedField(
                                    "outputVariables",
                                    idx,
                                    "name",
                                    e.target.value,
                                  )
                                }
                                placeholder="Output name"
                                error={errors[`outputs.${idx}.name`]}
                                className="w-full"
                              />
                            </div>
                            <div>
                              <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                                Symbol *
                              </label>
                              <Input
                                value={output.symbol}
                                onChange={(e) =>
                                  updateNestedField(
                                    "outputVariables",
                                    idx,
                                    "symbol",
                                    e.target.value,
                                  )
                                }
                                placeholder="e.g., Y, result"
                                error={errors[`outputs.${idx}.symbol`]}
                                className="w-full font-mono"
                              />
                            </div>
                            <div>
                              <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                                Expression *
                              </label>
                              <Select
                                value={output.expressionId}
                                onChange={(value: string | string[] | null) =>
                                  updateNestedField(
                                    "outputVariables",
                                    idx,
                                    "expressionId",
                                    value,
                                  )
                                }
                                options={
                                  formData.expressions?.map((e) => ({
                                    value: e.id,
                                    label: `${e.symbol} = ${e.formula}`,
                                  })) || []
                                }
                                placeholder="Select expression"
                                error={errors[`outputs.${idx}.expressionId`]}
                                className="w-full"
                              />
                            </div>
                          </div>
                          <div className="flex items-center gap-2">
                            <Tooltip content="Move up">
                              <button
                                type="button"
                                onClick={() =>
                                  idx > 0 &&
                                  moveItem("outputVariables", idx, idx - 1)
                                }
                                disabled={idx === 0}
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary disabled:opacity-50"
                              >
                                <ArrowUp className="h-4 w-4" />
                              </button>
                            </Tooltip>
                            <Tooltip content="Move down">
                              <button
                                type="button"
                                onClick={() =>
                                  idx <
                                    (formData.outputVariables?.length || 0) -
                                      1 &&
                                  moveItem("outputVariables", idx, idx + 1)
                                }
                                disabled={
                                  idx >=
                                  (formData.outputVariables?.length || 0) - 1
                                }
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary disabled:opacity-50"
                              >
                                <ArrowDown className="h-4 w-4" />
                              </button>
                            </Tooltip>
                            <Tooltip content="Delete">
                              <button
                                type="button"
                                onClick={() =>
                                  removeItem("outputVariables", idx)
                                }
                                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-error hover:bg-quanteon-error/10"
                              >
                                <Trash2 className="h-4 w-4" />
                              </button>
                            </Tooltip>
                          </div>
                        </div>
                        <div className="mt-3">
                          <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">
                            Description
                          </label>
                          <Input
                            value={output.description || ""}
                            onChange={(e) =>
                              updateNestedField(
                                "outputVariables",
                                idx,
                                "description",
                                e.target.value,
                              )
                            }
                            placeholder="Optional description"
                            className="w-full"
                          />
                        </div>
                      </Card>
                    ),
                  )}
                </div>
              )}
            </CardContent>
          )}

          {/* Form Footer */}
          <CardFooter className="border-t border-quanteon-border/50">
            <div className="flex items-center justify-end gap-3 w-full">
              <Button
                type="button"
                variant="ghost"
                onClick={onCancel}
                disabled={isLoading}
              >
                <X className="h-4 w-4 mr-2" />
                Cancel
              </Button>
              <Button
                type="submit"
                variant="primary"
                loading={isLoading}
                leftIcon={<Save className="h-4 w-4" />}
                disabled={isLoading}
              >
                {submitLabel ||
                  (mode === "create" ? "Create Experiment" : "Save Changes")}
              </Button>
            </div>
          </CardFooter>
        </form>
      </Card>
    );
  },
);

ExperimentForm.displayName = "ExperimentForm";
