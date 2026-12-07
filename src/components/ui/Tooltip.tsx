import React, {
  forwardRef,
  useState,
  useRef,
  useEffect,
  type HTMLAttributes,
  type ReactNode,
  type RefObject,
} from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { cn } from '@/utils/cn';

export type TooltipPosition =
  | 'top'
  | 'bottom'
  | 'left'
  | 'right'
  | 'top-start'
  | 'top-end'
  | 'bottom-start'
  | 'bottom-end'
  | 'left-start'
  | 'left-end'
  | 'right-start'
  | 'right-end';

export type TooltipSize = 'sm' | 'md' | 'lg';

export interface TooltipProps extends Omit<HTMLAttributes<HTMLDivElement>, 'content'> {
  content: ReactNode;
  children: ReactNode;
  position?: TooltipPosition;
  size?: TooltipSize;
  delay?: number;
  hideDelay?: number;
  offset?: number;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  disableHover?: boolean;
  disableFocus?: boolean;
}

interface TooltipArrowProps extends HTMLAttributes<HTMLDivElement> {}

const _positionStyles: Record<TooltipPosition, { origin: string; content: string; arrow: string }> = {
  top: { origin: 'bottom', content: 'top', arrow: 'bottom' },
  bottom: { origin: 'top', content: 'bottom', arrow: 'top' },
  left: { origin: 'right', content: 'left', arrow: 'right' },
  right: { origin: 'left', content: 'right', arrow: 'left' },
  'top-start': { origin: 'bottom', content: 'top', arrow: 'bottom-start' },
  'top-end': { origin: 'bottom', content: 'top', arrow: 'bottom-end' },
  'bottom-start': { origin: 'top', content: 'bottom', arrow: 'top-start' },
  'bottom-end': { origin: 'top', content: 'bottom', arrow: 'top-end' },
  'left-start': { origin: 'right', content: 'left', arrow: 'right-start' },
  'left-end': { origin: 'right', content: 'left', arrow: 'right-end' },
  'right-start': { origin: 'left', content: 'right', arrow: 'left-start' },
  'right-end': { origin: 'left', content: 'right', arrow: 'left-end' },
};

const sizeStyles: Record<TooltipSize, string> = {
  sm: 'px-2 py-1 text-xs',
  md: 'px-3 py-1.5 text-sm',
  lg: 'px-4 py-2 text-base',
};

const arrowSizeStyles: Record<TooltipSize, string> = {
  sm: 'w-1.5 h-1.5',
  md: 'w-2 h-2',
  lg: 'w-2.5 h-2.5',
};

function getArrowStyle(position: TooltipPosition, size: TooltipSize) {
  const base = 'absolute bg-quanteon-bg-elevated rotate-45 border-l border-t border-quanteon-border/50';
  const arrowSize = arrowSizeStyles[size];

  switch (position) {
    case 'top':
    case 'top-start':
    case 'top-end':
      return cn(base, 'bottom-[-4px] left-1/2 -translate-x-1/2', arrowSize);
    case 'bottom':
    case 'bottom-start':
    case 'bottom-end':
      return cn(base, 'top-[-4px] left-1/2 -translate-x-1/2', arrowSize);
    case 'left':
    case 'left-start':
    case 'left-end':
      return cn(base, 'right-[-4px] top-1/2 -translate-y-1/2', arrowSize);
    case 'right':
    case 'right-start':
    case 'right-end':
      return cn(base, 'left-[-4px] top-1/2 -translate-y-1/2', arrowSize);
  }
}

function getContentPosition(position: TooltipPosition) {
  switch (position) {
    case 'top':
      return 'bottom-full left-1/2 -translate-x-1/2 mb-2';
    case 'bottom':
      return 'top-full left-1/2 -translate-x-1/2 mt-2';
    case 'left':
      return 'right-full top-1/2 -translate-y-1/2 mr-2';
    case 'right':
      return 'left-full top-1/2 -translate-y-1/2 ml-2';
    case 'top-start':
      return 'bottom-full left-0 mb-2';
    case 'top-end':
      return 'bottom-full right-0 mb-2';
    case 'bottom-start':
      return 'top-full left-0 mt-2';
    case 'bottom-end':
      return 'top-full right-0 mt-2';
    case 'left-start':
      return 'right-full top-0 mr-2';
    case 'left-end':
      return 'right-full bottom-0 mr-2';
    case 'right-start':
      return 'left-full top-0 ml-2';
    case 'right-end':
      return 'left-full bottom-0 ml-2';
  }
}

export const Tooltip = forwardRef<HTMLDivElement, TooltipProps>(
  (
    {
      content,
      children,
      position = 'top',
      size = 'md',
      delay = 200,
      hideDelay = 100,
      offset = 8,
      open: controlledOpen,
      onOpenChange,
      disableHover = false,
      disableFocus = false,
      className,
      id,
      ...props
    },
    ref,
  ) => {
    const [isOpen, setIsOpen] = useState(false);
    const [isContentVisible, setIsContentVisible] = useState(false);
    const timeoutRef = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
    const hideTimeoutRef = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
    const triggerRef = useRef<HTMLElement>(null);
    const contentRef = useRef<HTMLDivElement>(null);

    const isControlled = controlledOpen !== undefined;
    const currentOpen = isControlled ? controlledOpen : isOpen;

    const handleOpen = () => {
      if (disableHover) return;
      clearTimeout(hideTimeoutRef.current);
      timeoutRef.current = setTimeout(() => {
        if (!isControlled) setIsOpen(true);
        onOpenChange?.(true);
        setIsContentVisible(true);
      }, delay);
    };

    const handleClose = () => {
      clearTimeout(timeoutRef.current);
      hideTimeoutRef.current = setTimeout(() => {
        if (!isControlled) setIsOpen(false);
        onOpenChange?.(false);
        setIsContentVisible(false);
      }, hideDelay);
    };

    const handleKeyDown = (e: React.KeyboardEvent) => {
      if (e.key === 'Escape' || e.key === 'Tab') {
        handleClose();
      }
    };

    const handleFocus = () => {
      if (disableFocus) return;
      handleOpen();
    };

    const handleBlur = () => {
      if (disableFocus) return;
      handleClose();
    };

    useEffect(() => {
      return () => {
        clearTimeout(timeoutRef.current);
        clearTimeout(hideTimeoutRef.current);
      };
    }, []);

    const child = React.Children.only(children) as React.ReactElement<any>;
    const childProps = child.props as any;

    const mergedRef = (el: HTMLElement | null) => {
      triggerRef.current = el;
      if (typeof childProps.ref === 'function') childProps.ref(el);
      else if (childProps.ref && typeof childProps.ref === 'object') (childProps.ref as React.MutableRefObject<HTMLElement | null>).current = el;
    };

    const generatedId = React.useId();
    const tooltipId = id || `tooltip-${generatedId}`;
    const contentId = `${tooltipId}-content`;

    return (
      <div
        ref={ref}
        className={cn('relative inline-flex', className)}
        onMouseEnter={handleOpen}
        onMouseLeave={handleClose}
        onFocus={handleFocus}
        onBlur={handleBlur}
        onKeyDown={handleKeyDown}
        {...props}
      >
        {React.cloneElement(child, {
          ref: mergedRef,
          'aria-describedby': currentOpen ? contentId : undefined,
          ...childProps,
        })}

        <AnimatePresence>
          {isContentVisible && (
            <motion.div
              id={contentId}
              ref={contentRef}
              role="tooltip"
              initial={{ opacity: 0, scale: 0.95, y: position.startsWith('top') ? 4 : position.startsWith('bottom') ? -4 : 0, x: position.startsWith('left') ? 4 : position.startsWith('right') ? -4 : 0 }}
              animate={{ opacity: 1, scale: 1, y: 0, x: 0 }}
              exit={{ opacity: 0, scale: 0.95, y: position.startsWith('top') ? 4 : position.startsWith('bottom') ? -4 : 0, x: position.startsWith('left') ? 4 : position.startsWith('right') ? -4 : 0 }}
              transition={{ duration: 0.15, ease: [0.4, 0, 0.2, 1] }}
              className={cn(
                'fixed z-50 pointer-events-none',
                'bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg shadow-lg',
                'font-mono',
                sizeStyles[size],
                'text-quanteon-text-primary',
                'whitespace-nowrap',
                getContentPosition(position),
              )}
              style={{
                '--tooltip-offset': `${offset}px`,
              } as React.CSSProperties}
            >
              {content}
              <div className={getArrowStyle(position, size)} aria-hidden="true" />
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    );
  },
);

Tooltip.displayName = 'Tooltip';

export const TooltipArrow = forwardRef<HTMLDivElement, TooltipArrowProps>(
  ({ className, ...props }, ref) => (
    <div
      ref={ref}
      className={cn('absolute bg-quanteon-bg-elevated rotate-45 border-l border-t border-quanteon-border/50', className)}
      {...props}
    />
  ),
);

TooltipArrow.displayName = 'TooltipArrow';