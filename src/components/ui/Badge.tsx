import React, { forwardRef, type HTMLAttributes, type ReactNode } from 'react';
import { motion } from 'framer-motion';
import { cn } from '@/utils/cn';
import { X } from 'lucide-react';

export type BadgeVariant =
  | 'default'
  | 'primary'
  | 'secondary'
  | 'success'
  | 'warning'
  | 'error'
  | 'info'
  | 'outline'
  | 'subtle';

export type BadgeSize = 'sm' | 'md' | 'lg';

export type BadgeShape = 'rounded' | 'pill' | 'square';

export interface BadgeProps extends Omit<
  HTMLAttributes<HTMLSpanElement>,
  'onAnimationStart' | 'onDrag' | 'onDragEnd' | 'onDragStart'
> {
  variant?: BadgeVariant;
  size?: BadgeSize;
  shape?: BadgeShape;
  dot?: boolean;
  dotColor?: string;
  count?: number;
  maxCount?: number;
  removable?: boolean;
  onRemove?: () => void;
  children?: ReactNode;
}

const variantStyles: Record<BadgeVariant, string> = {
  default: 'bg-quanteon-border text-quanteon-text-secondary',
  primary: 'bg-quanteon-primary text-quanteon-bg',
  secondary: 'bg-quanteon-secondary text-quanteon-bg',
  success: 'bg-green-500/20 text-green-400 border border-green-500/30',
  warning: 'bg-quanteon-warning/20 text-quanteon-warning border border-quanteon-warning/30',
  error: 'bg-quanteon-error/20 text-quanteon-error border border-quanteon-error/30',
  info: 'bg-blue-500/20 text-blue-400 border border-blue-500/30',
  outline: 'bg-transparent border border-quanteon-border text-quanteon-text-primary',
  subtle: 'bg-quanteon-bg-elevated text-quanteon-text-primary',
};

const sizeStyles: Record<BadgeSize, string> = {
  sm: 'px-2 py-0.5 text-xs gap-1',
  md: 'px-2.5 py-1 text-sm gap-1.5',
  lg: 'px-3 py-1.5 text-base gap-2',
};

const shapeStyles: Record<BadgeShape, string> = {
  rounded: 'rounded-md',
  pill: 'rounded-full',
  square: 'rounded-none',
};

const dotSizeStyles: Record<BadgeSize, string> = {
  sm: 'w-1.5 h-1.5',
  md: 'w-2 h-2',
  lg: 'w-2.5 h-2.5',
};

export const Badge = forwardRef<HTMLSpanElement, BadgeProps>(
  (
    {
      variant = 'default',
      size = 'md',
      shape = 'pill',
      dot,
      dotColor,
      count,
      maxCount = 99,
      removable = false,
      onRemove,
      children,
      className,
      ...props
    },
    ref,
  ) => {
    const displayCount = count !== undefined ? (count > maxCount ? `${maxCount}+` : String(count)) : null;

    return (
      <motion.span
        ref={ref}
        className={cn(
          'inline-flex items-center font-medium',
          'transition-all duration-200',
          variantStyles[variant],
          sizeStyles[size],
          shapeStyles[shape],
          removable && 'cursor-pointer pr-4',
          className,
        )}
        initial={{ scale: 0.8, opacity: 0 }}
        animate={{ scale: 1, opacity: 1 }}
        exit={{ scale: 0.8, opacity: 0 }}
        {...props}
      >
        {dot && (
          <span
            className={cn(
              'rounded-full flex-shrink-0',
              dotSizeStyles[size],
            )}
            style={dotColor ? { backgroundColor: dotColor } : {}}
            aria-hidden="true"
          />
        )}
        {children}
        {displayCount !== null && (
          <span className={cn('font-mono tabular-nums', size === 'sm' && 'text-[10px]')}>
            {displayCount}
          </span>
        )}
        {removable && (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onRemove?.();
            }}
            className={cn(
              'ml-1.5 p-0.5 rounded hover:bg-black/20 transition-colors',
              'focus:outline-none focus:ring-1 focus:ring-white',
              size === 'sm' && '-ml-1',
            )}
            aria-label="Remove badge"
          >
            <X className="h-3 w-3" aria-hidden="true" />
          </button>
        )}
      </motion.span>
    );
  },
);

Badge.displayName = 'Badge';

export interface StatusBadgeProps extends Omit<BadgeProps, 'children'> {
  status: 'idle' | 'pending' | 'running' | 'success' | 'error' | 'warning';
  label?: string;
}

const statusConfig: Record<StatusBadgeProps['status'], { variant: BadgeVariant; dot: boolean; dotColor: string; label: string }> = {
  idle: { variant: 'default', dot: true, dotColor: '#91A0B5', label: 'Idle' },
  pending: { variant: 'warning', dot: true, dotColor: '#F5B84B', label: 'Pending' },
  running: { variant: 'primary', dot: true, dotColor: '#6C8CFF', label: 'Running' },
  success: { variant: 'success', dot: true, dotColor: '#22C55E', label: 'Success' },
  error: { variant: 'error', dot: true, dotColor: '#F16C79', label: 'Error' },
  warning: { variant: 'warning', dot: true, dotColor: '#F5B84B', label: 'Warning' },
};

export const StatusBadge = forwardRef<HTMLSpanElement, StatusBadgeProps>(
  ({ status, label, variant, dot, dotColor, className, ...props }, ref) => {
    const config = statusConfig[status];
    const finalVariant = variant || config.variant;
    const finalDot = dot !== undefined ? dot : config.dot;
    const finalDotColor = dotColor || config.dotColor;
    const finalLabel = label || config.label;

    return (
      <Badge
        ref={ref}
        variant={finalVariant}
        dot={finalDot}
        dotColor={finalDotColor}
        className={className}
        {...props}
      >
        {finalLabel}
      </Badge>
    );
  },
);

StatusBadge.displayName = 'StatusBadge';

export interface CountBadgeProps extends Omit<BadgeProps, 'count' | 'children'> {
  count: number;
  maxCount?: number;
  zeroHidden?: boolean;
}

export const CountBadge = forwardRef<HTMLSpanElement, CountBadgeProps>(
  ({ count, maxCount = 99, zeroHidden = false, className, ...props }, ref) => {
    if (zeroHidden && count === 0) return null;

    return (
      <Badge
        ref={ref}
        variant="primary"
        count={count}
        maxCount={maxCount}
        className={cn('ml-1', className)}
        {...props}
      />
    );
  },
);

CountBadge.displayName = 'CountBadge';

export interface DotBadgeProps extends Omit<BadgeProps, 'dot' | 'dotColor' | 'variant'> {
  color?: string;
  animated?: boolean;
}

export const DotBadge = forwardRef<HTMLSpanElement, DotBadgeProps>(
  ({ color = '#6C8CFF', animated = false, size = 'md', className, children, ...props }, ref) => {
    return (
      <Badge
        ref={ref}
        variant="subtle"
        size={size}
        dot={true}
        dotColor={color}
        className={cn(animated && 'animate-pulse-soft', className)}
        {...props}
      >
        {children}
      </Badge>
    );
  },
);

DotBadge.displayName = 'DotBadge';