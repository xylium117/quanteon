import React, { forwardRef, type HTMLAttributes, type ReactNode } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { cn } from '@/utils/cn';

export type ProgressVariant = 'default' | 'primary' | 'secondary' | 'success' | 'warning' | 'error';
export type ProgressSize = 'sm' | 'md' | 'lg';
export type ProgressShape = 'rounded' | 'square';

export interface LinearProgressProps extends HTMLAttributes<HTMLDivElement> {
  value?: number;
  max?: number;
  min?: number;
  variant?: ProgressVariant;
  size?: ProgressSize;
  shape?: ProgressShape;
  showLabel?: boolean;
  label?: ReactNode;
  labelPosition?: 'inside' | 'outside' | 'top';
  striped?: boolean;
  animated?: boolean;
  indeterminate?: boolean;
}

export interface CircularProgressProps extends HTMLAttributes<HTMLDivElement> {
  value?: number;
  max?: number;
  min?: number;
  variant?: ProgressVariant;
  size?: number | ProgressSize;
  strokeWidth?: number;
  showLabel?: boolean;
  label?: ReactNode;
  labelFormatter?: (value: number, max: number) => ReactNode;
  animated?: boolean;
  indeterminate?: boolean;
  trackColor?: string;
}

const variantColors: Record<ProgressVariant, string> = {
  default: 'bg-quanteon-primary',
  primary: 'bg-quanteon-primary',
  secondary: 'bg-quanteon-secondary',
  success: 'bg-green-500',
  warning: 'bg-quanteon-warning',
  error: 'bg-quanteon-error',
};

const sizeStyles: Record<ProgressSize, string> = {
  sm: 'h-1',
  md: 'h-2',
  lg: 'h-3',
};

const shapeStyles: Record<ProgressShape, string> = {
  rounded: 'rounded-full',
  square: 'rounded-none',
};

const circularSizeMap: Record<ProgressSize, number> = {
  sm: 32,
  md: 48,
  lg: 64,
};

export const LinearProgress = forwardRef<HTMLDivElement, LinearProgressProps>(
  (
    {
      value = 0,
      max = 100,
      min = 0,
      variant = 'primary',
      size = 'md',
      shape = 'rounded',
      showLabel = false,
      label,
      labelPosition = 'outside',
      striped = false,
      animated = false,
      indeterminate = false,
      className,
      children,
      ...props
    },
    ref,
  ) => {
    const clampedValue = Math.max(min, Math.min(max, value));
    const percentage = max > min ? ((clampedValue - min) / (max - min)) * 100 : 0;

    const trackColor = 'bg-quanteon-border';
    const fillColor = variantColors[variant];

    return (
      <div
        ref={ref}
        className={cn('w-full', className)}
        {...props}
      >
        {(label || showLabel) && labelPosition === 'top' && (
          <div className="flex items-center justify-between mb-1.5">
            <span className="text-sm font-medium text-quanteon-text-primary">{label}</span>
            {showLabel && (
              <span className="text-sm font-mono text-quanteon-text-secondary tabular-nums">
                {Math.round(percentage)}%
              </span>
            )}
          </div>
        )}
        <div
          className={cn(
            'relative overflow-hidden',
            trackColor,
            sizeStyles[size],
            shapeStyles[shape],
          )}
          role="progressbar"
          aria-valuenow={indeterminate ? undefined : clampedValue}
          aria-valuemin={min}
          aria-valuemax={max}
          aria-label={typeof label === 'string' ? label : undefined}
        >
          <AnimatePresence mode="wait">
            {!indeterminate ? (
              <motion.div
                key="determinate"
                initial={{ width: 0 }}
                animate={{ width: `${percentage}%` }}
                transition={{ duration: 0.5, ease: [0.4, 0, 0.2, 1] }}
                className={cn(
                  'h-full transition-all duration-500 ease-out',
                  fillColor,
                  shapeStyles[shape],
                  striped && 'bg-stripes',
                  animated && 'animate-pulse-soft',
                )}
                style={{ minWidth: percentage > 0 && percentage < 5 ? '8px' : 0 }}
              >
                {labelPosition === 'inside' && showLabel && (
                  <span className="absolute right-2 top-1/2 -translate-y-1/2 text-xs font-mono text-white opacity-90">
                    {Math.round(percentage)}%
                  </span>
                )}
              </motion.div>
            ) : (
              <motion.div
                key="indeterminate"
                className={cn(
                  'h-full',
                  fillColor,
                  shapeStyles[shape],
                )}
                animate={{ x: ['-100%', '100%'] }}
                transition={{ duration: 1.5, ease: 'linear', repeat: Infinity }}
                style={{ width: '30%' }}
              />
            )}
          </AnimatePresence>
        </div>
        {(label || showLabel) && labelPosition === 'outside' && (
          <div className="flex items-center justify-between mt-1.5">
            <span className="text-sm font-medium text-quanteon-text-primary">{label}</span>
            {showLabel && (
              <span className="text-sm font-mono text-quanteon-text-secondary tabular-nums">
                {indeterminate ? '—' : `${Math.round(percentage)}%`}
              </span>
            )}
          </div>
        )}
        {children}
      </div>
    );
  },
);

LinearProgress.displayName = 'LinearProgress';

export const CircularProgress = forwardRef<HTMLDivElement, CircularProgressProps>(
  (
    {
      value = 0,
      max = 100,
      min = 0,
      variant = 'primary',
      size = 'md',
      strokeWidth = 4,
      showLabel = false,
      label,
      labelFormatter,
      animated = false,
      indeterminate = false,
      trackColor = 'quanteon-border',
      className,
      ...props
    },
    ref,
  ) => {
    const diameter = typeof size === 'number' ? size : circularSizeMap[size];
    const radius = (diameter - strokeWidth) / 2;
    const circumference = 2 * Math.PI * radius;
    const clampedValue = Math.max(min, Math.min(max, value));
    const percentage = max > min ? (clampedValue - min) / (max - min) : 0;
    const strokeDashoffset = circumference * (1 - percentage);
    const fillColor = variantColors[variant];

    const sizeStyle: React.CSSProperties = {
      width: diameter,
      height: diameter,
    };

    return (
      <div
        ref={ref}
        className={cn('inline-flex items-center justify-center', className)}
        style={sizeStyle}
        {...props}
      >
        <svg
          className="transform -rotate-90"
          width={diameter}
          height={diameter}
          role="progressbar"
          aria-valuenow={indeterminate ? undefined : clampedValue}
          aria-valuemin={min}
          aria-valuemax={max}
          aria-label={typeof label === 'string' ? label : undefined}
        >
          <circle
            className={cn(trackColor)}
            strokeWidth={strokeWidth}
            strokeLinecap="round"
            fill="none"
            cx={diameter / 2}
            cy={diameter / 2}
            r={radius}
          />
          <AnimatePresence mode="wait">
            {!indeterminate ? (
              <motion.circle
                key="determinate"
                className={cn(fillColor)}
                strokeWidth={strokeWidth}
                strokeLinecap="round"
                fill="none"
                cx={diameter / 2}
                cy={diameter / 2}
                r={radius}
                strokeDasharray={circumference}
                initial={{ strokeDashoffset: circumference }}
                animate={{ strokeDashoffset }}
                transition={{ duration: 0.8, ease: [0.4, 0, 0.2, 1] }}
                style={{
                  filter: animated ? 'drop-shadow(0 0 4px currentColor)' : 'none',
                }}
              />
            ) : (
              <motion.circle
                key="indeterminate"
                className={cn(fillColor)}
                strokeWidth={strokeWidth}
                strokeLinecap="round"
                fill="none"
                cx={diameter / 2}
                cy={diameter / 2}
                r={radius}
                strokeDasharray={`${circumference * 0.3} ${circumference * 0.7}`}
                animate={{ rotate: [0, 360] }}
                transition={{ duration: 1.2, ease: 'linear', repeat: Infinity }}
                style={{
                  transformOrigin: 'center',
                  filter: animated ? 'drop-shadow(0 0 4px currentColor)' : 'none',
                }}
              />
            )}
          </AnimatePresence>
        </svg>
        {(showLabel || label) && (
          <div
            className="absolute flex flex-col items-center justify-center pointer-events-none"
            style={{ width: diameter, height: diameter }}
          >
            {label ? (
              <span className="text-sm font-medium text-quanteon-text-primary">{label}</span>
            ) : (
              <span className={cn('font-mono tabular-nums text-quanteon-text-primary', size === 'sm' && 'text-xs', size === 'md' && 'text-sm', size === 'lg' && 'text-base')}>
                {labelFormatter ? labelFormatter(clampedValue, max) : `${Math.round(percentage * 100)}%`}
              </span>
            )}
          </div>
        )}
      </div>
    );
  },
);

CircularProgress.displayName = 'CircularProgress';

export interface StepProgressProps extends HTMLAttributes<HTMLDivElement> {
  steps: number;
  currentStep: number;
  variant?: ProgressVariant;
  size?: ProgressSize;
  labels?: string[];
  clickable?: boolean;
  onStepClick?: (step: number) => void;
}

export const StepProgress = forwardRef<HTMLDivElement, StepProgressProps>(
  (
    {
      steps,
      currentStep,
      variant = 'primary',
      size = 'md',
      labels,
      clickable = false,
      onStepClick,
      className,
      ...props
    },
    ref,
  ) => {
    const fillColor = variantColors[variant];
    const stepSizeMap = { sm: 16, md: 24, lg: 32 };
    const stepSize = stepSizeMap[size];
    const lineSizeMap = { sm: 2, md: 3, lg: 4 };
    const lineSize = lineSizeMap[size];

    return (
      <div
        ref={ref}
        className={cn('flex items-center gap-0', className)}
        {...props}
      >
        {Array.from({ length: steps }, (_, i) => {
          const step = i + 1;
          const isCompleted = step < currentStep;
          const isCurrent = step === currentStep;
          const isLast = step === steps;

          return (
            <React.Fragment key={step}>
              <div className="relative flex items-center">
                <button
                  type="button"
                  disabled={!clickable}
                  onClick={() => clickable && onStepClick?.(step)}
                  className={cn(
                    'relative flex items-center justify-center transition-all duration-300',
                    'focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40 focus:ring-offset-2 focus:ring-offset-quanteon-bg',
                    clickable && 'cursor-pointer hover:scale-110',
                    !clickable && 'cursor-default',
                  )}
                  aria-label={labels?.[i] ? `Go to step ${step}: ${labels[i]}` : `Go to step ${step}`}
                  aria-current={isCurrent ? 'step' : undefined}
                >
                  <motion.div
                    className={cn(
                      'flex items-center justify-center z-10 transition-all duration-300',
                      isCompleted && fillColor,
                      isCurrent && !isCompleted && fillColor,
                      !isCurrent && !isCompleted && 'bg-quanteon-border text-quanteon-text-secondary',
                    )}
                    animate={{
                      scale: isCurrent ? 1.1 : 1,
                      backgroundColor: isCompleted ? fillColor : isCurrent ? fillColor : 'transparent',
                      borderColor: isCompleted ? fillColor : isCurrent ? fillColor : 'transparent',
                    }}
                    transition={{ type: 'spring', stiffness: 300, damping: 20 }}
                    style={{ width: stepSize, height: stepSize, borderRadius: '50%', borderWidth: 2, borderStyle: 'solid' }}
                  >
                    {isCompleted && (
                      <motion.svg
                        initial={{ scale: 0, rotate: -45 }}
                        animate={{ scale: 1, rotate: 0 }}
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="3"
                        className="w-3.5 h-3.5"
                      >
                        <polyline points="20 6 9 17 4 12" />
                      </motion.svg>
                    )}
                    {!isCompleted && (
                      <span className={cn('font-bold', size === 'sm' && 'text-xs', size === 'md' && 'text-sm', size === 'lg' && 'text-base')}>
                        {step}
                      </span>
                    )}
                  </motion.div>
                </button>
                {!isLast && (
                  <motion.div
                    className={cn(
                        'absolute top-1/2 left-full -translate-y-1/2',
                        'transition-all duration-300',
                        isCompleted ? fillColor : 'bg-quanteon-border',
                      )}
                    initial={{ width: 0 }}
                    animate={{ width: isCompleted ? 'calc(100% + 8px)' : 0 }}
                    transition={{ duration: 0.5, delay: 0.1, ease: [0.4, 0, 0.2, 1] }}
                    style={{
                      height: lineSize,
                      borderRadius: lineSize / 2,
                      marginLeft: 4,
                      marginRight: 4,
                    }}
                  />
                )}
              </div>
              {labels?.[i] && (
                <div className={cn('text-center mt-2 min-w-[60px]', size === 'sm' && 'text-xs', size === 'md' && 'text-sm', size === 'lg' && 'text-base')}>
                  <motion.span
                    className={cn(
                      'font-medium transition-colors',
                      isCurrent || isCompleted ? 'text-quanteon-text-primary' : 'text-quanteon-text-secondary',
                    )}
                    animate={{ color: isCurrent || isCompleted ? '#EDF2FA' : '#91A0B5' }}
                  >
                    {labels[i]}
                  </motion.span>
                </div>
              )}
            </React.Fragment>
          );
        })}
      </div>
    );
  },
);

StepProgress.displayName = 'StepProgress';

export interface ProgressGroupProps extends HTMLAttributes<HTMLDivElement> {
  items: Array<{
    value: number;
    max?: number;
    min?: number;
    variant?: ProgressVariant;
    label?: ReactNode;
    showLabel?: boolean;
  }>;
  size?: ProgressSize;
  shape?: ProgressShape;
  gap?: number;
}

export const ProgressGroup = forwardRef<HTMLDivElement, ProgressGroupProps>(
  ({ items, size = 'md', shape = 'rounded', gap = 8, className, ...props }, ref) => (
    <div
      ref={ref}
      className={cn('flex flex-col gap-2', className)}
      {...props}
    >
      {items.map((item, index) => (
        <LinearProgress
          key={index}
          value={item.value}
          max={item.max}
          min={item.min}
          variant={item.variant}
          size={size}
          shape={shape}
          label={item.label}
          showLabel={item.showLabel}
          labelPosition="top"
        />
      ))}
    </div>
  ),
);

ProgressGroup.displayName = 'ProgressGroup';