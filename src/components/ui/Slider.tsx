import React, {
  forwardRef,
  useState,
  useRef,
  useEffect,
  useMemo,
  useCallback,
  type InputHTMLAttributes,
} from "react";
import { motion, AnimatePresence } from "framer-motion";
import { cn } from "@/utils/cn";

export type SliderType = "continuous" | "discrete" | "range";

export interface SliderMark {
  value: number;
  label?: string;
}

export interface SliderProps extends Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "type" | "onChange" | "value" | "size"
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
  return Math.round(rawValue / step) * step;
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
      marks = [],
      showTooltip = true,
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
    const [tooltipValue, setTooltipValue] = useState<number | null>(null);
    const trackRef = useRef<HTMLDivElement>(null);
    const thumbRefs = useRef<(HTMLButtonElement | null)[]>([null, null]);

    // Use refs to avoid stale closures in drag handlers
    const valuesRef = useRef({ current: 0, minVal: 0, maxVal: 0 });
    const propsRef = useRef({ min, max, step, type });

    // Update refs when props change
    useEffect(() => {
      propsRef.current = { min, max, step, type };
    }, [min, max, step, type]);

    const values = useMemo(() => {
      if (type === "range") {
        return Array.isArray(value) ? value : [min, max];
      }
      return typeof value === "number" ? value : min;
    }, [value, type, min, max]);

    // Sync valuesRef with current values
    useEffect(() => {
      if (type === "range") {
        const [minVal, maxVal] = Array.isArray(values) ? values : [min, max];
        valuesRef.current = { current: 0, minVal, maxVal };
      } else {
        valuesRef.current = {
          current: typeof values === "number" ? values : min,
          minVal: 0,
          maxVal: 0,
        };
      }
    }, [values, type, min, max]);

    const handleMouseDown = useCallback(
      (e: React.MouseEvent, dragType: "single" | "min" | "max") => {
        if (disabled) return;
        e.preventDefault();
        setIsDragging(dragType);
        document.addEventListener("mousemove", handleMouseMove);
        document.addEventListener("mouseup", handleMouseUp);
      },
      [disabled],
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
      [disabled],
    );

    const handleMouseMove = useCallback((e: MouseEvent) => {
      updateValueFromClientX(e.clientX);
    }, []);

    const handleTouchMove = useCallback((e: TouchEvent) => {
      e.preventDefault();
      updateValueFromClientX(e.touches[0].clientX);
    }, []);

    const updateValueFromClientX = useCallback(
      (clientX: number) => {
        if (!trackRef.current) return;

        const rect = trackRef.current.getBoundingClientRect();
        let percentage = ((clientX - rect.left) / rect.width) * 100;
        percentage = Math.max(0, Math.min(100, percentage));

        const {
          min: propMin,
          max: propMax,
          step: propStep,
          type: propType,
        } = propsRef.current;
        const { minVal, maxVal } = valuesRef.current;

        let newValue: number | [number, number];

        if (propType === "range") {
          if (isDragging === "min") {
            const val = getValueFromPercentage(
              percentage,
              propMin,
              propMax,
              propStep,
            );
            newValue = [Math.min(val, maxVal - propStep), maxVal];
          } else {
            const val = getValueFromPercentage(
              percentage,
              propMin,
              propMax,
              propStep,
            );
            newValue = [minVal, Math.max(val, minVal + propStep)];
          }
        } else {
          newValue = getValueFromPercentage(
            percentage,
            propMin,
            propMax,
            propStep,
          );
        }

        onChange?.(newValue);

        // Update valuesRef immediately for next drag event
        if (propType === "range") {
          valuesRef.current = {
            current: 0,
            minVal: Array.isArray(newValue) ? newValue[0] : minVal,
            maxVal: Array.isArray(newValue) ? newValue[1] : maxVal,
          };
        } else {
          valuesRef.current = {
            current: newValue as number,
            minVal: 0,
            maxVal: 0,
          };
        }

        setTooltipValue(
          propType === "range"
            ? isDragging === "min"
              ? (newValue as [number, number])[0]
              : (newValue as [number, number])[1]
            : (newValue as number),
        );
      },
      [isDragging, onChange],
    );

    const handleMouseUp = useCallback(() => {
      setIsDragging(null);
      setTooltipValue(null);
      document.removeEventListener("mousemove", handleMouseMove);
      document.removeEventListener("mouseup", handleMouseUp);
    }, [handleMouseMove]);

    const handleTouchEnd = useCallback(() => {
      setIsDragging(null);
      setTooltipValue(null);
      document.removeEventListener("touchmove", handleTouchMove);
      document.removeEventListener("touchend", handleTouchEnd);
    }, [handleTouchMove]);

    const handleKeyDown = useCallback(
      (e: React.KeyboardEvent, index: 0 | 1) => {
        const {
          min: propMin,
          max: propMax,
          step: propStep,
          type: propType,
        } = propsRef.current;
        const currentValues =
          propType === "range"
            ? [valuesRef.current.minVal, valuesRef.current.maxVal]
            : [valuesRef.current.current];
        let newVal = currentValues[index];

        const stepMultiplier = e.shiftKey ? 10 : 1;

        switch (e.key) {
          case "ArrowRight":
          case "ArrowUp":
            e.preventDefault();
            newVal = Math.min(propMax, newVal + propStep * stepMultiplier);
            break;
          case "ArrowLeft":
          case "ArrowDown":
            e.preventDefault();
            newVal = Math.max(propMin, newVal - propStep * stepMultiplier);
            break;
          case "Home":
            e.preventDefault();
            newVal = propMin;
            break;
          case "End":
            e.preventDefault();
            newVal = propMax;
            break;
          default:
            return;
        }

        if (propType === "range") {
          const [minVal, maxVal] = currentValues;
          if (index === 0) {
            newVal = Math.min(newVal, maxVal - propStep);
            onChange?.([newVal, maxVal]);
          } else {
            newVal = Math.max(newVal, minVal + propStep);
            onChange?.([minVal, newVal]);
          }
        } else {
          onChange?.(newVal);
        }
      },
      [onChange],
    );

    const handleTrackClick = useCallback(
      (e: React.MouseEvent) => {
        if (disabled || e.currentTarget === e.target) return;

        const rect = e.currentTarget.getBoundingClientRect();
        const percentage = ((e.clientX - rect.left) / rect.width) * 100;
        const {
          min: propMin,
          max: propMax,
          step: propStep,
          type: propType,
        } = propsRef.current;
        const newValue = getValueFromPercentage(
          percentage,
          propMin,
          propMax,
          propStep,
        );

        if (propType === "range") {
          const [minVal, maxVal] = [
            valuesRef.current.minVal,
            valuesRef.current.maxVal,
          ];
          const distToMin = Math.abs(newValue - minVal);
          const distToMax = Math.abs(newValue - maxVal);

          if (distToMin < distToMax) {
            onChange?.([Math.min(newValue, maxVal - propStep), maxVal]);
          } else {
            onChange?.([minVal, Math.max(newValue, minVal + propStep)]);
          }
        } else {
          onChange?.(newValue);
        }
      },
      [disabled, onChange],
    );

    const generatedId = React.useId();
    const sliderId = id || `slider-${generatedId}`;
    const errorId = error ? `${sliderId}-error` : undefined;
    const helperId = helperText && !error ? `${sliderId}-helper` : undefined;

    // Get thumb width for centering calculation
    const thumbWidth = size === "sm" ? 16 : size === "md" ? 20 : 24;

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
            )}
            onClick={handleTrackClick}
            role="slider"
            aria-label={label}
            aria-valuemin={min}
            aria-valuemax={max}
            aria-valuenow={type === "range" ? undefined : (values as number)}
            aria-orientation="horizontal"
            tabIndex={disabled ? -1 : 0}
            onKeyDown={(e) => handleKeyDown(e, 0)}
          >
            {type === "range" && (
              <motion.div
                className={cn(
                  "absolute top-0 rounded-full bg-quanteon-primary",
                  trackSizeStyles[size],
                )}
                style={{
                  height: "100%",
                  left: `${getPercentage((values as [number, number])[0], min, max)}%`,
                  width: `${getPercentage((values as [number, number])[1], min, max) - getPercentage((values as [number, number])[0], min, max)}%`,
                }}
              />
            )}
            {type !== "range" && (
              <motion.div
                className="absolute top-0 rounded-full bg-quanteon-primary"
                style={{
                  height: "100%",
                  width: `${getPercentage(values as number, min, max)}%`,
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
                value={values as number}
                min={min}
                max={max}
                step={step}
                size={size}
                disabled={disabled}
                isDragging={isDragging === "single"}
                tooltipValue={tooltipValue}
                showTooltip={showTooltip}
                tooltipFormatter={tooltipFormatter}
                onMouseDown={(e) => handleMouseDown(e, "single")}
                onTouchStart={(e) => handleTouchStart(e, "single")}
                onKeyDown={(e) => handleKeyDown(e, 0)}
                thumbWidth={thumbWidth}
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
                value={(values as [number, number])[0]}
                min={min}
                max={max}
                step={step}
                size={size}
                disabled={disabled}
                isDragging={isDragging === "min"}
                tooltipValue={tooltipValue}
                showTooltip={showTooltip}
                tooltipFormatter={tooltipFormatter}
                onMouseDown={(e) => handleMouseDown(e, "min")}
                onTouchStart={(e) => handleTouchStart(e, "min")}
                onKeyDown={(e) => handleKeyDown(e, 0)}
                thumbWidth={thumbWidth}
              />,
              <Thumb
                key="max"
                ref={(el) => {
                  thumbRefs.current[1] = el;
                }}
                type={type}
                index={1}
                value={(values as [number, number])[1]}
                min={min}
                max={max}
                step={step}
                size={size}
                disabled={disabled}
                isDragging={isDragging === "max"}
                tooltipValue={tooltipValue}
                showTooltip={showTooltip}
                tooltipFormatter={tooltipFormatter}
                onMouseDown={(e) => handleMouseDown(e, "max")}
                onTouchStart={(e) => handleTouchStart(e, "max")}
                onKeyDown={(e) => handleKeyDown(e, 1)}
                thumbWidth={thumbWidth}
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
  tooltipValue: number | null;
  showTooltip: boolean;
  tooltipFormatter?: (value: number) => string;
  onMouseDown: (e: React.MouseEvent) => void;
  type?: SliderType;
  onTouchStart: (e: React.TouchEvent) => void;
  onKeyDown: (e: React.KeyboardEvent) => void;
  thumbWidth: number;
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
      tooltipValue,
      showTooltip,
      tooltipFormatter,
      type,
      onMouseDown,
      onTouchStart,
      onKeyDown,
      thumbWidth,
    },
    ref,
  ) => {
    const percentage = getPercentage(value, min, max);
    const displayValue = tooltipValue !== null ? tooltipValue : value;
    const formattedValue = tooltipFormatter
      ? tooltipFormatter(displayValue)
      : String(displayValue);

    // Center the thumb on the track: left = percentage% - thumbWidth/2
    const leftStyle = `calc(${percentage}% - ${thumbWidth / 2}px)`;

    return (
      <>
        <AnimatePresence>
          {showTooltip && (
            <motion.div
              initial={{ opacity: 0, scale: 0.8, y: 4 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.8, y: 4 }}
              className="absolute bottom-full left-1/2 -translate-x-1/2 mb-2 px-2 py-1 rounded bg-quanteon-bg-elevated border border-quanteon-border shadow-lg text-xs font-mono text-quanteon-text-primary whitespace-nowrap z-10"
              style={{
                left: `${percentage}%`,
                transform: "translateX(-50%) translateY(-100%)",
              }}
            >
              {formattedValue}
              <div className="absolute bottom-[-4px] left-1/2 -translate-x-1/2 w-0 h-0 border-2 border-transparent border-t-quanteon-border" />
            </motion.div>
          )}
        </AnimatePresence>

        <button
          ref={ref}
          type="button"
          role="slider"
          tabIndex={disabled ? -1 : 0}
          aria-valuemin={min}
          aria-valuemax={max}
          aria-valuenow={value}
          aria-orientation="horizontal"
          aria-label={`Slider ${index === 0 ? "minimum" : "maximum"} value`}
          disabled={disabled}
          onMouseDown={onMouseDown}
          onTouchStart={onTouchStart}
          onKeyDown={onKeyDown}
          className={cn(
            "absolute top-1/2 -translate-y-1/2 rounded-full bg-white border-2 border-quanteon-primary",
            "shadow-[0_0_0_2px_rgb(255,255,255),_0_2px_8px_rgba(0,0,0,0.15)] transition-all duration-200",
            "focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40 focus:ring-offset-2 focus:ring-offset-quanteon-bg",
            "hover:scale-125 active:scale-125",
            "disabled:opacity-50 disabled:cursor-not-allowed",
            thumbSizeStyles[size],
            isDragging && "scale-125 z-10",
          )}
          style={{
            left: leftStyle,
            transform: `translateY(-50%)${isDragging ? " scale(1.1)" : ""}`,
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
