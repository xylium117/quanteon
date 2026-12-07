import React, { forwardRef, type InputHTMLAttributes, type ReactNode } from 'react';
import { motion } from 'framer-motion';
import { cn } from '@/utils/cn';

export type ToggleVariant = 'switch' | 'checkbox';
export type ToggleSize = 'sm' | 'md' | 'lg';

export interface ToggleProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'type' | 'size'> {
  label?: string;
  description?: string;
  error?: string;
  variant?: ToggleVariant;
  size?: ToggleSize;
  fullWidth?: boolean;
  indeterminate?: boolean;
}

const switchTrackSizeStyles = {
  sm: 'w-8 h-4',
  md: 'w-11 h-6',
  lg: 'w-14 h-7',
};

const switchThumbSizeStyles = {
  sm: 'w-3 h-3 translate-x-[2px]',
  md: 'w-4 h-4 translate-x-[2px]',
  lg: 'w-5 h-5 translate-x-[2px]',
};

const switchThumbCheckedTranslate = {
  sm: 'translate-x-[5px]',
  md: 'translate-x-[7px]',
  lg: 'translate-x-[9px]',
};

const checkboxSizeStyles = {
  sm: 'w-3.5 h-3.5',
  md: 'w-4.5 h-4.5',
  lg: 'w-5.5 h-5.5',
};

const labelSizeStyles = {
  sm: 'text-sm',
  md: 'text-base',
  lg: 'text-lg',
};

const descriptionSizeStyles = {
  sm: 'text-xs',
  md: 'text-sm',
  lg: 'text-base',
};

export const Toggle = forwardRef<HTMLInputElement, ToggleProps>(
  (
    {
      label,
      description,
      error,
      variant = 'switch',
      size = 'md',
      fullWidth = false,
      indeterminate = false,
      className,
      disabled,
      required,
      id,
      checked,
      onChange,
      ...props
    },
    ref,
  ) => {
    const generatedId = React.useId();
    const toggleId = id || `toggle-${generatedId}`;
    const errorId = error ? `${toggleId}-error` : undefined;
    const descriptionId = description && !error ? `${toggleId}-description` : undefined;

    const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
      onChange?.(e.target.checked as any);
    };

    return (
      <div
        ref={ref as any}
        className={cn('flex items-start gap-3', fullWidth && 'w-full', className)}
        {...props}
      >
        <div className="relative flex items-center flex-shrink-0">
          {variant === 'switch' ? (
            <label
              htmlFor={toggleId}
              className="cursor-pointer"
              aria-hidden="true"
            >
              <div
                className={cn(
                  'relative rounded-full border-2 transition-all duration-200',
                  'focus-within:outline-none focus-within:ring-2 focus-within:ring-quanteon-primary/40 focus-within:ring-offset-2 focus-within:ring-offset-quanteon-bg',
                  'disabled:opacity-50 disabled:cursor-not-allowed',
                  checked
                    ? 'bg-quanteon-primary border-quanteon-primary'
                    : 'bg-quanteon-border border-quanteon-border',
                  switchTrackSizeStyles[size],
                )}
              >
                <motion.div
                  className={cn(
                    'absolute top-1/2 rounded-full bg-white shadow-lg transition-transform duration-200',
                    switchThumbSizeStyles[size],
                    checked && switchThumbCheckedTranslate[size],
                    indeterminate && 'bg-quanteon-primary',
                  )}
                  animate={{ x: checked ? (size === 'sm' ? 5 : size === 'md' ? 7 : 9) : 2 }}
                />
              </div>
              <input
                type="checkbox"
                id={toggleId}
                ref={ref}
                checked={checked}
                onChange={handleChange}
                disabled={disabled}
                required={required}
                aria-invalid={!!error}
                aria-describedby={cn(errorId, descriptionId)}
                className="absolute inset-0 opacity-0 h-full w-full cursor-pointer focus:outline-none"
                {...props}
              />
            </label>
          ) : (
            <label
              htmlFor={toggleId}
              className="cursor-pointer"
              aria-hidden="true"
            >
              <div
                className={cn(
                  'relative rounded border-2 transition-all duration-200 flex items-center justify-center',
                  'focus-within:outline-none focus-within:ring-2 focus-within:ring-quanteon-primary/40 focus-within:ring-offset-2 focus-within:ring-offset-quanteon-bg',
                  'disabled:opacity-50 disabled:cursor-not-allowed',
                  indeterminate
                    ? 'bg-quanteon-primary border-quanteon-primary'
                    : checked
                    ? 'bg-quanteon-primary border-quanteon-primary'
                    : 'bg-transparent border-quanteon-border hover:border-quanteon-primary/50',
                  checkboxSizeStyles[size],
                )}
              >
                {indeterminate ? (
                  <motion.div
                    initial={{ scale: 0 }}
                    animate={{ scale: 1 }}
                    className="w-1/2 h-px bg-white"
                  />
                ) : checked ? (
                  <motion.svg
                    initial={{ scale: 0 }}
                    animate={{ scale: 1 }}
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="3"
                    className="w-3 h-3 text-white"
                  >
                    <polyline points="20 6 9 17 4 12" />
                  </motion.svg>
                ) : null}
              </div>
              <input
                type="checkbox"
                id={toggleId}
                ref={ref}
                checked={checked}
                onChange={handleChange}
                disabled={disabled}
                required={required}
                aria-invalid={!!error}
                aria-describedby={cn(errorId, descriptionId)}
                className="absolute inset-0 opacity-0 h-full w-full cursor-pointer focus:outline-none"
                {...props}
              />
            </label>
          )}
        </div>

        <div className="flex-1 min-w-0 pt-1">
          {label && (
            <label
              htmlFor={toggleId}
              className={cn(
                'font-medium text-quanteon-text-primary cursor-pointer',
                labelSizeStyles[size],
                disabled && 'opacity-50',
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
          {description && (
            <p
              id={descriptionId}
              className={cn(
                'text-quanteon-text-secondary mt-0.5',
                descriptionSizeStyles[size],
              )}
            >
              {description}
            </p>
          )}
          {error && (
            <p
              id={errorId}
              className={cn(
                'text-quanteon-error flex items-center gap-1 mt-1.5',
                descriptionSizeStyles[size],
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
        </div>
      </div>
    );
  },
);

Toggle.displayName = 'Toggle';