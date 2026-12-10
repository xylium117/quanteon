import React, {
  forwardRef,
  type ButtonHTMLAttributes,
  type ReactNode,
} from "react";
import { cn } from "@/utils/cn";

export type ButtonVariant =
  | "primary"
  | "secondary"
  | "highlight"
  | "warning"
  | "ghost"
  | "danger"
  | "outline"
  | "glass";
export type ButtonSize = "sm" | "md" | "lg";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  leftIcon?: ReactNode;
  rightIcon?: ReactNode;
  fullWidth?: boolean;
}

const variantStyles: Record<ButtonVariant, string> = {
  primary: "btn-neon-primary",
  secondary: "btn-neon-secondary",
  highlight:
    "relative px-6 py-3 rounded-lg font-medium text-sm transition-all duration-300 bg-gradient-to-r from-quanteon-highlight to-quanteon-primary text-quanteon-bg hover:from-quanteon-highlight/90 hover:to-quanteon-primary/90 focus:ring-quanteon-highlight/40 glow-highlight",
  warning:
    "relative px-6 py-3 rounded-lg font-medium text-sm transition-all duration-300 bg-gradient-to-r from-quanteon-warning to-amber-500 text-quanteon-bg hover:from-quanteon-warning/90 hover:to-amber-500/90 focus:ring-quanteon-warning/40 glow-warning",
  ghost: "btn-glass",
  danger:
    "relative px-6 py-3 rounded-lg font-medium text-sm transition-all duration-300 bg-gradient-to-r from-quanteon-error to-red-500 text-white hover:from-quanteon-error/90 hover:to-red-500/90 focus:ring-quanteon-error/40 glow-error",
  outline:
    "btn-glass border border-quanteon-border/50 hover:border-quanteon-border-neon",
  glass: "btn-glass",
};

const sizeStyles: Record<ButtonSize, string> = {
  sm: "px-3 py-1.5 text-sm gap-1.5",
  md: "px-4 py-2 text-base gap-2",
  lg: "px-6 py-3 text-lg gap-2.5",
};

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  (
    {
      variant = "primary",
      size = "md",
      loading = false,
      leftIcon,
      rightIcon,
      fullWidth = false,
      disabled,
      className,
      children,
      ...props
    },
    ref,
  ) => {
    const isDisabled = disabled || loading;

    return (
      <button
        ref={ref}
        type="button"
        disabled={isDisabled}
        className={cn(
          "inline-flex items-center justify-center font-medium rounded-lg transition-all duration-300",
          "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-offset-quanteon-bg",
          "disabled:opacity-40 disabled:cursor-not-allowed",
          "active:scale-[0.98]",
          variantStyles[variant],
          sizeStyles[size],
          fullWidth && "w-full",
          className,
        )}
        aria-busy={loading}
        aria-disabled={isDisabled}
        {...props}
      >
        {loading ? (
          <svg
            className="animate-spin h-4 w-4"
            xmlns="http://www.w3.org/2000/svg"
            fill="none"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <circle
              className="opacity-25"
              cx="12"
              cy="12"
              r="10"
              stroke="currentColor"
              strokeWidth="3"
            />
            <path
              className="opacity-75"
              fill="currentColor"
              d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"
            />
          </svg>
        ) : leftIcon ? (
          <span aria-hidden="true">{leftIcon}</span>
        ) : null}
        {children}
        {!loading && rightIcon && <span aria-hidden="true">{rightIcon}</span>}
      </button>
    );
  },
);

Button.displayName = "Button";

export default Button;
