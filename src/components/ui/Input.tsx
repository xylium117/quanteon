import React, {
  forwardRef,
  type InputHTMLAttributes,
  type TextareaHTMLAttributes,
  type ReactNode,
} from "react";
import { cn } from "@/utils/cn";

export interface InputProps extends Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "size" | "prefix"
> {
  label?: string;
  error?: string;
  helperText?: string;
  prefix?: ReactNode;
  suffix?: ReactNode;
  size?: "sm" | "md" | "lg";
  fullWidth?: boolean;
}

export interface TextareaProps extends Omit<
  TextareaHTMLAttributes<HTMLTextAreaElement>,
  "size"
> {
  label?: string;
  error?: string;
  helperText?: string;
  size?: "sm" | "md" | "lg";
  fullWidth?: boolean;
  rows?: number;
}

const sizeStyles = {
  sm: "px-3 py-1.5 text-sm",
  md: "px-4 py-2 text-base",
  lg: "px-5 py-2.5 text-lg",
};

const labelSizeStyles = {
  sm: "text-xs",
  md: "text-sm",
  lg: "text-base",
};

export const Input = forwardRef<HTMLInputElement, InputProps>(
  (
    {
      label,
      error,
      helperText,
      prefix,
      suffix,
      size = "md",
      fullWidth = false,
      className,
      id,
      disabled,
      required,
      ...props
    },
    ref,
  ) => {
    const generatedId = React.useId();
    const inputId = id || `input-${generatedId}`;
    const errorId = error ? `${inputId}-error` : undefined;
    const helperId = helperText && !error ? `${inputId}-helper` : undefined;

    return (
      <div className={cn("flex flex-col gap-1.5", fullWidth && "w-full")}>
        {label && (
          <label
            htmlFor={inputId}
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
        <div className="relative flex items-center">
          {prefix && (
            <span
              className={cn(
                "absolute left-3 text-quanteon-text-secondary pointer-events-none",
                size === "sm" && "text-sm",
                size === "md" && "text-base",
                size === "lg" && "text-lg",
              )}
              aria-hidden="true"
            >
              {prefix}
            </span>
          )}
          <input
            ref={ref}
            id={inputId}
            disabled={disabled}
            required={required}
            aria-invalid={!!error}
            aria-describedby={cn(errorId, helperId)}
            className={cn(
              "w-full rounded-lg border bg-quanteon-bg-secondary text-quanteon-text-primary",
              "placeholder:text-quanteon-text-secondary/50",
              "focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40 focus:border-transparent",
              "disabled:opacity-50 disabled:cursor-not-allowed",
              "transition-all duration-200",
              error
                ? "border-quanteon-error focus:ring-quanteon-error/40"
                : "border-quanteon-border hover:border-quanteon-primary/50",
              sizeStyles[size],
              prefix && `pl-10`,
              suffix && `pr-10`,
              className,
            )}
            {...props}
          />
          {suffix && (
            <span
              className={cn(
                "absolute right-3 text-quanteon-text-secondary pointer-events-none",
                size === "sm" && "text-sm",
                size === "md" && "text-base",
                size === "lg" && "text-lg",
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

Input.displayName = "Input";

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaProps>(
  (
    {
      label,
      error,
      helperText,
      size = "md",
      fullWidth = false,
      className,
      id,
      disabled,
      required,
      rows = 3,
      ...props
    },
    ref,
  ) => {
    const generatedId = React.useId();
    const inputId = id || `textarea-${generatedId}`;
    const errorId = error ? `${inputId}-error` : undefined;
    const helperId = helperText && !error ? `${inputId}-helper` : undefined;

    return (
      <div className={cn("flex flex-col gap-1.5", fullWidth && "w-full")}>
        {label && (
          <label
            htmlFor={inputId}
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
        <textarea
          ref={ref}
          id={inputId}
          disabled={disabled}
          required={required}
          aria-invalid={!!error}
          aria-describedby={cn(errorId, helperId)}
          rows={rows}
          className={cn(
            "w-full rounded-lg border bg-quanteon-bg-secondary text-quanteon-text-primary",
            "placeholder:text-quanteon-text-secondary/50",
            "focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40 focus:border-transparent",
            "disabled:opacity-50 disabled:cursor-not-allowed",
            "transition-all duration-200",
            "resize-y min-h-[60px]",
            error
              ? "border-quanteon-error focus:ring-quanteon-error/40"
              : "border-quanteon-border hover:border-quanteon-primary/50",
            sizeStyles[size],
            className,
          )}
          {...props}
        />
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

Textarea.displayName = "Textarea";
