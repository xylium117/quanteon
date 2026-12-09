import React, {
  forwardRef,
  useState,
  useRef,
  useEffect,
  type InputHTMLAttributes,
  type ReactNode,
} from "react";
import { cn } from "@/utils/cn";
import { Minus, Plus, ChevronDown, ChevronUp } from "lucide-react";

export type NumberInputSize = "sm" | "md" | "lg";
export type NumberInputVariant = "default" | "compact" | "spacious";

export interface NumberInputProps extends Omit<
  InputHTMLAttributes<HTMLInputElement>,
  | "type"
  | "size"
  | "onChange"
  | "onBlur"
  | "value"
  | "defaultValue"
  | "min"
  | "max"
  | "step"
  | "prefix"
  | "suffix"
> {
  label?: string;
  error?: string;
  helperText?: string;
  prefix?: ReactNode;
  suffix?: ReactNode;
  size?: NumberInputSize;
  variant?: NumberInputVariant;
  fullWidth?: boolean;
  min?: number;
  max?: number;
  step?: number;
  precision?: number;
  value?: number | string;
  defaultValue?: number | string;
  onChange?: (value: number | null) => void;
  onBlur?: (value: number | null) => void;
  disabled?: boolean;
  required?: boolean;
  id?: string;
  className?: string;
  showControls?: boolean;
  controlPosition?: "inline" | "stacked";
  parse?: (value: string) => number | null;
  format?: (value: number | null) => string;
}

const sizeStyles: Record<
  NumberInputSize,
  { input: string; button: string; icon: string }
> = {
  sm: { input: "px-2.5 py-1 text-sm", button: "p-1", icon: "w-3.5 h-3.5" },
  md: { input: "px-3 py-1.5 text-base", button: "p-1.5", icon: "w-4 h-4" },
  lg: { input: "px-4 py-2 text-lg", button: "p-2", icon: "w-5 h-5" },
};

const variantStyles: Record<
  NumberInputVariant,
  { wrapper: string; gap: string }
> = {
  default: { wrapper: "gap-1", gap: "gap-1" },
  compact: { wrapper: "gap-0.5", gap: "gap-0.5" },
  spacious: { wrapper: "gap-2", gap: "gap-2" },
};

function parseValue(
  value: string | number | null | undefined,
  min: number,
  max: number,
  precision: number,
  parse?: (v: string) => number | null,
): number | null {
  if (value === null || value === undefined || value === "") return null;
  const str = String(value).trim();
  if (!str) return null;

  let parsed: number | null;
  if (parse) {
    parsed = parse(str);
  } else {
    parsed = Number(str.replace(/,/g, ""));
  }

  if (parsed === null || Number.isNaN(parsed)) return null;

  // Apply precision
  if (precision > 0) {
    const factor = Math.pow(10, precision);
    parsed = Math.round(parsed * factor) / factor;
  }

  // Clamp to min/max
  if (min !== undefined && parsed < min) parsed = min;
  if (max !== undefined && parsed > max) parsed = max;

  return parsed;
}

function formatValue(
  value: number | null,
  precision: number,
  format?: (v: number | null) => string,
): string {
  if (value === null) return "";
  if (format) return format(value);
  if (precision > 0) return value.toFixed(precision);
  return String(value);
}

export const NumberInput = forwardRef<HTMLDivElement, NumberInputProps>(
  (
    {
      label,
      error,
      helperText,
      prefix,
      suffix,
      size = "md",
      variant = "default",
      fullWidth = false,
      min = -Number.MAX_SAFE_INTEGER,
      max = Number.MAX_SAFE_INTEGER,
      step = 1,
      precision = 0,
      value,
      defaultValue,
      onChange,
      onBlur,
      disabled = false,
      required = false,
      id,
      className,
      showControls = true,
      controlPosition = "inline",
      parse,
      format,
      ...props
    },
    ref,
  ) => {
    const [internalValue, setInternalValue] = useState<number | null>(() =>
      parseValue(defaultValue ?? value ?? null, min, max, precision, parse),
    );
    const [isFocused, setIsFocused] = useState(false);
    const [displayValue, setDisplayValue] = useState(() =>
      formatValue(internalValue, precision, format),
    );
    const inputRef = useRef<HTMLInputElement>(null);
    const generatedId = React.useId();
    const inputId = id || `number-input-${generatedId}`;
    const errorId = error ? `${inputId}-error` : undefined;
    const helperId = helperText && !error ? `${inputId}-helper` : undefined;

    // Sync internal value with props
    useEffect(() => {
      if (value !== undefined) {
        const parsed = parseValue(value, min, max, precision, parse);
        setInternalValue(parsed);
        setDisplayValue(formatValue(parsed, precision, format));
      }
    }, [value, min, max, precision, parse, format]);

    const handleChange = (newValue: number | null) => {
      setInternalValue(newValue);
      setDisplayValue(formatValue(newValue, precision, format));
      onChange?.(newValue);
    };

    const handleInputChange = (e: React.ChangeEvent<HTMLInputElement>) => {
      const rawValue = e.target.value;
      const parsed = parseValue(rawValue, min, max, precision, parse);
      setInternalValue(parsed);
      setDisplayValue(rawValue); // Keep user's raw input while typing
      onChange?.(parsed);
    };

    const handleBlur = () => {
      // On blur, format the value properly
      const formatted = formatValue(internalValue, precision, format);
      setDisplayValue(formatted);
      if (inputRef.current) inputRef.current.value = formatted;
      onBlur?.(internalValue);
      setIsFocused(false);
    };

    const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
      if (disabled) return;

      const stepMultiplier = e.shiftKey
        ? step * 10
        : e.ctrlKey
          ? step * 100
          : step;

      switch (e.key) {
        case "ArrowUp":
          e.preventDefault();
          handleChange(
            internalValue !== null
              ? Math.min(max, internalValue + stepMultiplier)
              : min,
          );
          break;
        case "ArrowDown":
          e.preventDefault();
          handleChange(
            internalValue !== null
              ? Math.max(min, internalValue - stepMultiplier)
              : min,
          );
          break;
        case "Home":
          e.preventDefault();
          handleChange(min);
          break;
        case "End":
          e.preventDefault();
          handleChange(max);
          break;
        case "Enter":
          handleBlur();
          break;
        case "Escape":
          if (inputRef.current) inputRef.current.blur();
          break;
      }
    };

    const increment = () => {
      const newVal =
        internalValue !== null ? Math.min(max, internalValue + step) : min;
      handleChange(newVal);
      inputRef.current?.focus();
    };

    const decrement = () => {
      const newVal =
        internalValue !== null ? Math.max(min, internalValue - step) : min;
      handleChange(newVal);
      inputRef.current?.focus();
    };

    const handleWheel = (e: React.WheelEvent<HTMLInputElement>) => {
      if (!isFocused || disabled) return;
      e.preventDefault();
      if (e.deltaY < 0) increment();
      else decrement();
    };

    const {
      input: inputSizeStyle,
      button: buttonSizeStyle,
      icon: iconSizeStyle,
    } = sizeStyles[size];
    const { wrapper: variantWrapperStyle, gap: variantGapStyle } =
      variantStyles[variant];

    const isInteractive = !disabled;
    const isInvalid = !!error;

    return (
      <div
        ref={ref}
        className={cn(
          "flex flex-col gap-1.5",
          fullWidth && "w-full",
          className,
        )}
        {...props}
      >
        {label && (
          <label
            htmlFor={inputId}
            className={cn(
              "font-medium text-quanteon-text-primary",
              size === "sm" && "text-xs",
              size === "md" && "text-sm",
              size === "lg" && "text-base",
              disabled && "opacity-50",
            )}
          >
            {label}
            {required && (
              <span className="text-quanteon-error ml-1" aria-hidden="true">
                *
              </span>
            )}
          </label>
        )}

        <div
          className={cn(
            "relative flex items-center",
            variantWrapperStyle,
            controlPosition === "stacked" && "flex-col items-stretch",
          )}
        >
          {prefix && (
            <span
              className={cn(
                "flex-shrink-0 text-quanteon-text-secondary pointer-events-none",
                size === "sm" && "text-sm",
                size === "md" && "text-base",
                size === "lg" && "text-lg",
                controlPosition === "inline" && "mr-2",
                controlPosition === "stacked" && "mb-1",
              )}
              aria-hidden="true"
            >
              {prefix}
            </span>
          )}

          <div
            className={cn(
              "relative flex-1 min-w-0",
              showControls && controlPosition === "inline" && "pr-10",
            )}
          >
            <input
              ref={inputRef}
              id={inputId}
              type="text"
              value={displayValue}
              onChange={handleInputChange}
              onBlur={handleBlur}
              onFocus={() => setIsFocused(true)}
              onKeyDown={handleKeyDown}
              onWheel={handleWheel}
              disabled={disabled}
              required={required}
              aria-invalid={isInvalid}
              aria-describedby={cn(errorId, helperId)}
              aria-valuemin={min !== -Number.MAX_SAFE_INTEGER ? min : undefined}
              aria-valuemax={max !== Number.MAX_SAFE_INTEGER ? max : undefined}
              aria-valuenow={internalValue ?? undefined}
              className={cn(
                "input-neon",
                "text-right font-mono tabular-nums",
                (prefix || controlPosition === "stacked") && "pl-3",
                isInvalid &&
                  "border-quanteon-error focus:border-quanteon-error focus:ring-quanteon-error/40",
              )}
              {...props}
            />

            {showControls && controlPosition === "inline" && (
              <div
                className="absolute right-1 top-1/2 -translate-y-1/2 flex flex-col items-center justify-center gap-0.5 pointer-events-none"
                role="group"
                aria-label="Value controls"
              >
                <button
                  type="button"
                  onClick={increment}
                  onMouseDown={(e) => e.preventDefault()}
                  disabled={
                    isInteractive &&
                    internalValue !== null &&
                    internalValue >= max
                  }
                  className={cn(
                    "rounded-lg border bg-quanteon-bg-elevated/80 backdrop-blur-md text-quanteon-text-secondary pointer-events-auto",
                    isInteractive
                      ? "border-quanteon-primary/30 hover:border-quanteon-primary/60 hover:bg-quanteon-primary/20 hover:text-quanteon-primary active:bg-quanteon-primary/30 active:text-quanteon-primary"
                      : "border-quanteon-border/30",
                    "disabled:opacity-30 disabled:cursor-not-allowed",
                    "transition-all duration-150",
                    "shadow-sm",
                    buttonSizeStyle,
                  )}
                  aria-label="Increment"
                  aria-disabled={internalValue !== null && internalValue >= max}
                >
                  <ChevronUp className={iconSizeStyle} aria-hidden="true" />
                </button>
                <div className="h-px w-full bg-quanteon-border/30" />
                <button
                  type="button"
                  onClick={decrement}
                  onMouseDown={(e) => e.preventDefault()}
                  disabled={
                    isInteractive &&
                    internalValue !== null &&
                    internalValue <= min
                  }
                  className={cn(
                    "rounded-lg border bg-quanteon-bg-elevated/80 backdrop-blur-md text-quanteon-text-secondary pointer-events-auto",
                    isInteractive
                      ? "border-quanteon-primary/30 hover:border-quanteon-primary/60 hover:bg-quanteon-primary/20 hover:text-quanteon-primary active:bg-quanteon-primary/30 active:text-quanteon-primary"
                      : "border-quanteon-border/30",
                    "disabled:opacity-30 disabled:cursor-not-allowed",
                    "transition-all duration-150",
                    "shadow-sm",
                    buttonSizeStyle,
                  )}
                  aria-label="Decrement"
                  aria-disabled={internalValue !== null && internalValue <= min}
                >
                  <ChevronDown className={iconSizeStyle} aria-hidden="true" />
                </button>
              </div>
            )}

            {showControls && controlPosition === "stacked" && (
              <div
                className="flex gap-1 w-full"
                role="group"
                aria-label="Value controls"
              >
                <button
                  type="button"
                  onClick={increment}
                  onMouseDown={(e) => e.preventDefault()}
                  disabled={internalValue !== null && internalValue >= max}
                  className={cn(
                    "flex-1 flex items-center justify-center rounded-lg border bg-quanteon-bg-elevated/60 backdrop-blur-sm text-quanteon-text-secondary",
                    isInteractive
                      ? "border-quanteon-border/50 hover:border-quanteon-primary/60 hover:bg-quanteon-primary/10 hover:text-quanteon-primary active:bg-quanteon-primary/20 active:text-quanteon-primary"
                      : "border-quanteon-border/30",
                    "disabled:opacity-30 disabled:cursor-not-allowed",
                    "transition-all duration-150",
                    "shadow-sm",
                    size === "sm" && "py-1",
                    size === "md" && "py-1.5",
                    size === "lg" && "py-2",
                  )}
                  aria-label="Increment"
                  aria-disabled={internalValue !== null && internalValue >= max}
                >
                  <Plus className={iconSizeStyle} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  onClick={decrement}
                  onMouseDown={(e) => e.preventDefault()}
                  disabled={internalValue !== null && internalValue <= min}
                  className={cn(
                    "flex-1 flex items-center justify-center rounded-lg border bg-quanteon-bg-elevated/60 backdrop-blur-sm text-quanteon-text-secondary",
                    isInteractive
                      ? "border-quanteon-border/50 hover:border-quanteon-primary/60 hover:bg-quanteon-primary/10 hover:text-quanteon-primary active:bg-quanteon-primary/20 active:text-quanteon-primary"
                      : "border-quanteon-border/30",
                    "disabled:opacity-30 disabled:cursor-not-allowed",
                    "transition-all duration-150",
                    "shadow-sm",
                    size === "sm" && "py-1",
                    size === "md" && "py-1.5",
                    size === "lg" && "py-2",
                  )}
                  aria-label="Decrement"
                  aria-disabled={internalValue !== null && internalValue <= min}
                >
                  <Minus className={iconSizeStyle} aria-hidden="true" />
                </button>
              </div>
            )}
          </div>

          {suffix && (
            <span
              className={cn(
                "flex-shrink-0 text-quanteon-text-secondary pointer-events-none",
                size === "sm" && "text-sm",
                size === "md" && "text-base",
                size === "lg" && "text-lg",
                controlPosition === "inline" && "ml-2",
                controlPosition === "stacked" && "mt-1",
              )}
              aria-hidden="true"
            >
              {suffix}
            </span>
          )}
        </div>

        {error && (
          <p
            id={errorId}
            className={cn(
              "text-quanteon-error flex items-center gap-1",
              size === "sm" && "text-xs",
              size === "md" && "text-sm",
              size === "lg" && "text-base",
            )}
            role="alert"
          >
            <svg
              className="h-3.5 w-3.5 flex-shrink-0"
              viewBox="0 0 24 24"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm1 15h-2v-2h2v2zm0-4h-2V7h2v6z" />
            </svg>
            {error}
          </p>
        )}
        {helperText && !error && (
          <p
            id={helperId}
            className={cn(
              "text-quanteon-text-secondary",
              size === "sm" && "text-xs",
              size === "md" && "text-sm",
              size === "lg" && "text-base",
            )}
          >
            {helperText}
          </p>
        )}
      </div>
    );
  },
);

NumberInput.displayName = "NumberInput";

export default NumberInput;
