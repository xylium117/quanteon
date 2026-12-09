import React, {
  forwardRef,
  useState,
  useRef,
  useEffect,
  useMemo,
  useCallback,
  type InputHTMLAttributes,
} from "react";
import { motion } from "framer-motion";
import { cn } from "@/utils/cn";

export type SliderType = "continuous" | "discrete" | "range";

export interface SliderMark {
  value: number;
  label?: string;
}

export interface SliderProps extends Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "type" | "onChange" | "value" | "size" | "onDrag"
> {
  label?: string;
  error?: string;
  helperText?: string;
  min?: number;
  max?: number;
  step?: number;
  type?: SliderType;
  value?: number | [number, number];
  onChange?: (value: number | [number, number]) => void;
  onDragChange?: (value: number | [number, number]) => void;
  marks?: SliderMark[];
  showTooltip?: boolean;
  tooltipFormatter?: (value: number) => string;
  size?: "sm" | "md" | "lg";
  fullWidth?: boolean;
  disabled?: boolean;
  required?: boolean;
  id?: string;
  className?: string;
}

const trackSizeStyles = {
  sm: "h-1.5",
  md: "h-2",
  lg: "h-2.5",
};

const thumbSizeStyles = {
  sm: "w-4 h-4",
  md: "w-5 h-5",
  lg: "w-6 h-6",
};

const labelSizeStyles = {
  sm: "text-xs",
  md: "text-sm",
  lg: "text-base",
};

function getPercentage(value: number, min: number, max: number): number {
  if (max === min) return 0;
  return ((value - min) / (max - min)) * 100;
}

function getValueFromPercentage(
  percentage: number,
  min: number,
  max: number,
  step: number,
): number {
  const rawValue = min + (percentage / 100) * (max - min);
  // Handle floating point precision issues - round to step precision
  const stepped = Math.round(rawValue / step) * step;
  // Clamp to min/max
  const clamped = Math.max(min, Math.min(max, stepped));
  // Round to step's decimal precision to avoid floating point artifacts (e.g., 32.800000000000004)
  const stepDecimals = Math.max(0, -Math.floor(Math.log10(step)) + 1);
  return Number(clamped.toFixed(stepDecimals));
}

function getClosestStep(value: number, min: number, step: number): number {
  return Math.round((value - min) / step) * step + min;
}

export const Slider = forwardRef<HTMLDivElement, SliderProps>(
  (
    {
      label,
      error,
      helperText,
      min = 0,
      max = 100,
      step = 1,
      type = "continuous",
      value,
      onChange,
      onDragChange,
      marks = [],
      showTooltip = false, // DISABLED by default - no floating numeric display
      tooltipFormatter,
      size = "md",
      fullWidth = false,
      disabled = false,
      required,
      id,
      className,
      ...props
    },
    ref,
  ) => {
    const [isDragging, setIsDragging] = useState<
      "single" | "min" | "max" | null
    >(null);
    const [dragValue, setDragValue] = useState<
      number | [number, number] | null
    >(null);
    const trackRef = useRef<HTMLDivElement>(null);
    const thumbRefs = useRef<(HTMLButtonElement | null)[]>([null, null]);
    // Live percentage during drag for instant thumb positioning (bypasses React state)
    const dragPercentageRef = useRef<number | null>(null);

    // Current values from props (for render when not dragging)
    const propValues = useMemo((): number | [number, number] => {
      if (type === "range") {
        return Array.isArray(value) ? (value as [number, number]) : [min, max];
      }
      return typeof value === "number" ? value : min;
    }, [value, type, min, max]);

    // Use drag value when dragging, otherwise prop value
    const currentValues: number | [number, number] =
      dragValue !== null ? dragValue : propValues;

    // Thumb width in pixels for centering calculation
    const thumbWidth = size === "sm" ? 16 : size === "md" ? 20 : 24;

    // Refs for avoiding stale closures in event handlers
    const dragStateRef = useRef({
      isDragging: null as "single" | "min" | "max" | null,
      dragValue: null as number | [number, number] | null,
      currentValues: propValues,
      min,
      max,
      step,
      type,
      onDragChange: undefined as
        ((value: number | [number, number]) => void) | undefined,
    });

    // Keep ref updated for event handlers to avoid stale closures
    dragStateRef.current = {
      isDragging,
      dragValue,
      currentValues,
      min,
      max,
      step,
      type,
      onDragChange,
    };

    const updateValueFromClientX = useCallback((clientX: number) => {
      if (!trackRef.current) return;

      const rect = trackRef.current.getBoundingClientRect();
      let percentage = ((clientX - rect.left) / rect.width) * 100;
      percentage = Math.max(0, Math.min(100, percentage));

      const { min, max, step, type, currentValues, isDragging } =
        dragStateRef.current;
      const newVal = getValueFromPercentage(percentage, min, max, step);

      // Extra safety: clamp newVal to min/max
      const safeVal = Math.max(min, Math.min(max, newVal));

      let newDragValue: number | [number, number];
      if (type === "range") {
        const [curMin, curMax] = Array.isArray(currentValues)
          ? currentValues
          : [min, max];
        if (isDragging === "min") {
          const clamped = Math.min(safeVal, curMax - step);
          newDragValue = [clamped, curMax];
        } else {
          const clamped = Math.max(safeVal, curMin + step);
          newDragValue = [curMin, clamped];
        }
      } else {
        newDragValue = safeVal;
      }

      setDragValue(newDragValue);
      // Update live percentage ref for instant thumb positioning (no React render wait)
      dragPercentageRef.current = percentage;
      // Fire onDragChange callback for live updates during drag
      dragStateRef.current.onDragChange?.(newDragValue);
    }, []);

    const handleMouseMove = useCallback(
      (e: MouseEvent) => {
        updateValueFromClientX(e.clientX);
      },
      [updateValueFromClientX],
    );

    const handleTouchMove = useCallback(
      (e: TouchEvent) => {
        e.preventDefault();
        updateValueFromClientX(e.touches[0].clientX);
      },
      [updateValueFromClientX],
    );

    const handleMouseUp = useCallback(() => {
      const { dragValue } = dragStateRef.current;
      if (dragValue !== null) {
        onChange?.(dragValue);
      }
      setIsDragging(null);
      setDragValue(null);
      dragPercentageRef.current = null;
      document.removeEventListener("mousemove", handleMouseMove);
      document.removeEventListener("mouseup", handleMouseUp);
    }, [onChange, handleMouseMove]);

    const handleTouchEnd = useCallback(() => {
      const { dragValue } = dragStateRef.current;
      if (dragValue !== null) {
        onChange?.(dragValue);
      }
      setIsDragging(null);
      setDragValue(null);
      dragPercentageRef.current = null;
      document.removeEventListener("touchmove", handleTouchMove);
      document.removeEventListener("touchend", handleTouchEnd);
    }, [onChange, handleTouchMove]);

    const handleMouseDown = useCallback(
      (e: React.MouseEvent, dragType: "single" | "min" | "max") => {
        if (disabled) return;
        e.preventDefault();
        e.stopPropagation();
        setIsDragging(dragType);
        document.addEventListener("mousemove", handleMouseMove);
        document.addEventListener("mouseup", handleMouseUp);
      },
      [disabled, handleMouseMove, handleMouseUp],
    );

    const handleTouchStart = useCallback(
      (e: React.TouchEvent, dragType: "single" | "min" | "max") => {
        if (disabled) return;
        e.preventDefault();
        setIsDragging(dragType);
        document.addEventListener("touchmove", handleTouchMove, {
          passive: false,
        });
        document.addEventListener("touchend", handleTouchEnd);
      },
      [disabled, handleTouchMove, handleTouchEnd],
    );

    const handleKeyDown = useCallback(
      (e: React.KeyboardEvent, index: 0 | 1) => {
        const baseValues = Array.isArray(propValues)
          ? propValues
          : [propValues];
        let newVal = baseValues[index];

        const stepMultiplier = e.shiftKey ? 10 : 1;

        switch (e.key) {
          case "ArrowRight":
          case "ArrowUp":
            e.preventDefault();
            newVal = Math.min(max, newVal + step * stepMultiplier);
            break;
          case "ArrowLeft":
          case "ArrowDown":
            e.preventDefault();
            newVal = Math.max(min, newVal - step * stepMultiplier);
            break;
          case "Home":
            e.preventDefault();
            newVal = min;
            break;
          case "End":
            e.preventDefault();
            newVal = max;
            break;
          default:
            return;
        }

        // Clamp to valid range
        newVal = Number(Math.max(min, Math.min(max, newVal)).toFixed(10));

        if (type === "range") {
          const [curMin, curMax] = baseValues;
          if (index === 0) {
            newVal = Math.min(newVal, curMax - step);
            onChange?.([newVal, curMax]);
          } else {
            newVal = Math.max(newVal, curMin + step);
            onChange?.([curMin, newVal]);
          }
        } else {
          onChange?.(newVal);
        }
      },
      [onChange, min, max, step, type, propValues],
    );

    const handleTrackClick = useCallback(
      (e: React.MouseEvent) => {
        if (disabled || e.currentTarget === e.target) return;

        const rect = e.currentTarget.getBoundingClientRect();
        const percentage = ((e.clientX - rect.left) / rect.width) * 100;
        const newValue = getValueFromPercentage(percentage, min, max, step);

        if (type === "range") {
          const [curMin, curMax] = Array.isArray(propValues)
            ? propValues
            : [min, max];
          const distToMin = Math.abs(newValue - curMin);
          const distToMax = Math.abs(newValue - curMax);

          if (distToMin < distToMax) {
            onChange?.([Math.min(newValue, curMax - step), curMax]);
          } else {
            onChange?.([curMin, Math.max(newValue, curMin + step)]);
          }
        } else {
          onChange?.(newValue);
        }
      },
      [disabled, onChange, min, max, step, type, propValues],
    );

    const generatedId = React.useId();
    const sliderId = id || `slider-${generatedId}`;
    const errorId = error ? `${sliderId}-error` : undefined;
    const helperId = helperText && !error ? `${sliderId}-helper` : undefined;

    // Get display value for tooltip (uses drag value when dragging)
    const getDisplayValue = (
      val: number | [number, number],
      index: 0 | 1,
    ): number => {
      if (type === "range") {
        return Array.isArray(val) ? val[index] : index === 0 ? min : max;
      }
      return typeof val === "number" ? val : min;
    };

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
            htmlFor={sliderId}
            className={cn(
              "font-medium text-quanteon-text-primary",
              labelSizeStyles[size],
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

        <div className="relative" onKeyDown={(e) => handleKeyDown(e, 0)}>
          <div
            ref={trackRef}
            className={cn(
              "relative rounded-full bg-quanteon-border/30",
              trackSizeStyles[size],
              "cursor-pointer",
              "overflow-visible",
            )}
            onClick={handleTrackClick}
            role="slider"
            aria-label={label}
            aria-valuemin={min}
            aria-valuemax={max}
            aria-valuenow={
              type === "range" ? undefined : getDisplayValue(currentValues, 0)
            }
            aria-orientation="horizontal"
            tabIndex={disabled ? -1 : 0}
            onKeyDown={(e) => handleKeyDown(e, 0)}
          >
            {/* Filled track with neon glow - no motion for instant updates during drag */}
            {type === "range" && (
              <div
                className={cn(
                  "absolute top-0 rounded-full",
                  trackSizeStyles[size],
                  "bg-gradient-to-r from-quanteon-secondary to-quanteon-primary",
                )}
                style={{
                  height: "100%",
                  left: `${getPercentage(getDisplayValue(currentValues, 0), min, max)}%`,
                  width: `${getPercentage(getDisplayValue(currentValues, 1), min, max) - getPercentage(getDisplayValue(currentValues, 0), min, max)}%`,
                }}
              />
            )}
            {type !== "range" && (
              <div
                className="absolute top-0 rounded-full bg-gradient-to-r from-quanteon-primary to-quanteon-secondary"
                style={{
                  height: "100%",
                  width: `${getPercentage(getDisplayValue(currentValues, 0), min, max)}%`,
                }}
              />
            )}

            {/* Track marks */}
            {marks.length > 0 && (
              <>
                {marks.map((mark) => (
                  <div
                    key={mark.value}
                    className="absolute top-1/2 -translate-y-1/2"
                    style={{ left: `${getPercentage(mark.value, min, max)}%` }}
                  >
                    <div
                      className={cn(
                        "rounded-full bg-quanteon-border/50",
                        size === "sm" && "w-1 h-1",
                        size === "md" && "w-1.5 h-1.5",
                        size === "lg" && "w-2 h-2",
                      )}
                    />
                  </div>
                ))}
              </>
            )}

            {(type === "continuous" || type === "discrete") && (
              <Thumb
                ref={(el) => {
                  thumbRefs.current[0] = el;
                }}
                type={type}
                index={0}
                value={getDisplayValue(currentValues, 0)}
                min={min}
                max={max}
                step={step}
                size={size}
                disabled={disabled}
                isDragging={isDragging === "single"}
                showTooltip={showTooltip}
                tooltipFormatter={tooltipFormatter}
                onMouseDown={(e) => handleMouseDown(e, "single")}
                onTouchStart={(e) => handleTouchStart(e, "single")}
                onKeyDown={(e) => handleKeyDown(e, 0)}
                thumbWidth={thumbWidth}
                dragValue={
                  dragValue !== null
                    ? getDisplayValue(dragValue as [number, number], 0)
                    : null
                }
                dragPercentageRef={dragPercentageRef}
              />
            )}

            {type === "range" && [
              <Thumb
                key="min"
                ref={(el) => {
                  thumbRefs.current[0] = el;
                }}
                type={type}
                index={0}
                value={getDisplayValue(currentValues, 0)}
                min={min}
                max={max}
                step={step}
                size={size}
                disabled={disabled}
                isDragging={isDragging === "min"}
                showTooltip={showTooltip}
                tooltipFormatter={tooltipFormatter}
                onMouseDown={(e) => handleMouseDown(e, "min")}
                onTouchStart={(e) => handleTouchStart(e, "min")}
                onKeyDown={(e) => handleKeyDown(e, 0)}
                thumbWidth={thumbWidth}
                dragValue={
                  dragValue !== null
                    ? getDisplayValue(dragValue as [number, number], 0)
                    : null
                }
                dragPercentageRef={dragPercentageRef}
              />,
              <Thumb
                key="max"
                ref={(el) => {
                  thumbRefs.current[1] = el;
                }}
                type={type}
                index={1}
                value={getDisplayValue(currentValues, 1)}
                min={min}
                max={max}
                step={step}
                size={size}
                disabled={disabled}
                isDragging={isDragging === "max"}
                showTooltip={showTooltip}
                tooltipFormatter={tooltipFormatter}
                onMouseDown={(e) => handleMouseDown(e, "max")}
                onTouchStart={(e) => handleTouchStart(e, "max")}
                onKeyDown={(e) => handleKeyDown(e, 1)}
                thumbWidth={thumbWidth}
                dragValue={
                  dragValue !== null
                    ? getDisplayValue(dragValue as [number, number], 1)
                    : null
                }
                dragPercentageRef={dragPercentageRef}
              />,
            ]}
          </div>
        </div>

        {error && (
          <p
            id={errorId}
            className={cn(
              "text-quanteon-error flex items-center gap-1",
              labelSizeStyles[size],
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
              labelSizeStyles[size],
            )}
          >
            {helperText}
          </p>
        )}
      </div>
    );
  },
);

interface ThumbProps {
  index: 0 | 1;
  value: number;
  min: number;
  max: number;
  step: number;
  size: "sm" | "md" | "lg";
  disabled: boolean;
  isDragging: boolean;
  showTooltip: boolean;
  tooltipFormatter?: (value: number) => string;
  onMouseDown: (e: React.MouseEvent) => void;
  type?: SliderType;
  onTouchStart: (e: React.TouchEvent) => void;
  onKeyDown: (e: React.KeyboardEvent) => void;
  thumbWidth: number;
  dragValue: number | null;
  dragPercentageRef: React.RefObject<number | null>;
}

const Thumb = forwardRef<HTMLButtonElement, ThumbProps>(
  (
    {
      index,
      value,
      min,
      max,
      step,
      size,
      disabled,
      isDragging,
      showTooltip,
      tooltipFormatter,
      type,
      onMouseDown,
      onTouchStart,
      onKeyDown,
      thumbWidth,
      dragValue,
      dragPercentageRef,
    },
    ref,
  ) => {
    // Use dragValue when dragging, otherwise use prop value
    let displayValue = dragValue !== null ? dragValue : value;
    // Hard clamp displayValue to min/max to prevent any floating-point overflow
    displayValue = Math.max(min, Math.min(max, displayValue));
    // Use live drag percentage during drag for instant positioning (no React render lag)
    // Fall back to calculated percentage when not dragging
    const livePercentage = dragPercentageRef?.current;
    const rawPercentage =
      livePercentage !== null
        ? livePercentage
        : getPercentage(displayValue, min, max);
    const percentage = Math.max(
      0,
      Math.min(
        100,
        isFinite(rawPercentage)
          ? rawPercentage
          : displayValue >= max
            ? 100
            : displayValue <= min
              ? 0
              : 50,
      ),
    );

    // Center the thumb on the track: left = percentage% - thumbWidth/2
    // The track is the full width of the container, so percentage is from 0-100%
    // We need to offset by half the thumb width to center it
    const leftStyle = `calc(${percentage}% - ${thumbWidth / 2}px)`;

    return (
      <>
        {showTooltip && (
          <motion.div
            initial={{ opacity: 0, scale: 0.8, y: 4 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.8, y: 4 }}
            className="tooltip-neon"
            style={{
              left: `${percentage}%`,
              transform: "translateX(-50%) translateY(-100%)",
            }}
          >
            {tooltipFormatter
              ? tooltipFormatter(displayValue)
              : String(displayValue)}
          </motion.div>
        )}

        <button
          ref={ref}
          type="button"
          role="slider"
          tabIndex={disabled ? -1 : 0}
          aria-valuemin={min}
          aria-valuemax={max}
          aria-valuenow={displayValue}
          aria-orientation="horizontal"
          aria-label={`Slider ${index === 0 ? "minimum" : "maximum"} value`}
          disabled={disabled}
          onMouseDown={onMouseDown}
          onTouchStart={onTouchStart}
          onKeyDown={onKeyDown}
          className={cn(
            "absolute top-1/2 rounded-full border-2 border-white",
            "bg-gradient-to-br from-white to-quanteon-bg-elevated",
            "transition-all duration-200",
            "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-quanteon-primary/40 focus-visible:ring-offset-2 focus-visible:ring-offset-quanteon-bg",
            "hover:scale-125 active:scale-125",
            "disabled:opacity-50 disabled:cursor-not-allowed",
            thumbSizeStyles[size],
            isDragging && "scale-125 z-10",
            "glow-primary",
          )}
          style={{
            left: leftStyle,
            transform: `translateY(-50%)${isDragging ? " scale(1.1)" : ""}`,
            boxShadow: isDragging
              ? "0 0 20px var(--color-quanteon-primary-glow), 0 0 40px var(--color-quanteon-primary-dim), 0 4px 12px rgba(0,0,0,0.4)"
              : "0 0 12px var(--color-quanteon-primary-glow), 0 2px 8px rgba(0,0,0,0.3)",
          }}
        >
          {type === "discrete" && (
            <div
              className="absolute inset-0 rounded-full bg-quanteon-primary/20"
              style={{
                clipPath: `polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)`,
              }}
            />
          )}
        </button>
      </>
    );
  },
);

Slider.displayName = "Slider";

export default Slider;
