import React, {
  forwardRef,
  useState,
  useRef,
  useEffect,
  useImperativeHandle,
  type HTMLAttributes,
  type ReactNode,
} from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { cn } from '@/utils/cn';
import { ChevronDown, ChevronUp, Maximize, Minimize, X } from 'lucide-react';

export type PanelVariant = 'elevated' | 'bordered' | 'flat';
export type PanelSize = 'sm' | 'md' | 'lg' | 'xl' | 'full';

export interface PanelHeaderActionsProps {
  onClose?: () => void;
  onToggle?: () => void;
  onMaximize?: () => void;
  onMinimize?: () => void;
  customActions?: ReactNode;
  showClose?: boolean;
  showToggle?: boolean;
  showMaximize?: boolean;
}

export interface PanelProps extends HTMLAttributes<HTMLDivElement> {
  title?: string;
  subtitle?: string;
  variant?: PanelVariant;
  size?: PanelSize;
  defaultOpen?: boolean;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  resizable?: boolean;
  minHeight?: number;
  maxHeight?: number;
  headerActions?: PanelHeaderActionsProps | ReactNode;
  children: ReactNode;
}

interface PanelRef {
  open: () => void;
  close: () => void;
  toggle: () => void;
  maximize: () => void;
  minimize: () => void;
}

const variantStyles: Record<PanelVariant, string> = {
  elevated: 'bg-quanteon-bg-elevated shadow-lg border border-quanteon-border/50',
  bordered: 'bg-quanteon-bg-secondary border border-quanteon-border',
  flat: 'bg-transparent border-none',
};

const sizeStyles: Record<PanelSize, string> = {
  sm: 'max-w-sm',
  md: 'max-w-md',
  lg: 'max-w-lg',
  xl: 'max-w-xl',
  full: 'max-w-full',
};

export const Panel = forwardRef<PanelRef, PanelProps>(
  (
    {
      title,
      subtitle,
      variant = 'elevated',
      size = 'md',
      defaultOpen = true,
      open: controlledOpen,
      onOpenChange,
      resizable = false,
      minHeight = 200,
      maxHeight = 800,
      headerActions,
      children,
      className,
      id,
      ...props
    },
    ref,
  ) => {
    const [isOpen, setIsOpen] = useState(defaultOpen);
    const [isMaximized, setIsMaximized] = useState(false);
    const [height, setHeight] = useState<number | null>(null);
    const [isDragging, setIsDragging] = useState(false);
    const contentRef = useRef<HTMLDivElement>(null);
    const resizeHandleRef = useRef<HTMLDivElement>(null);
    const startY = useRef(0);
    const startHeight = useRef(0);

    const isControlled = controlledOpen !== undefined;
    const currentOpen = isControlled ? controlledOpen : isOpen;

    const handleOpenChange = (newOpen: boolean) => {
      if (!isControlled) setIsOpen(newOpen);
      onOpenChange?.(newOpen);
    };

    const handleToggle = () => handleOpenChange(!currentOpen);
    const handleClose = () => handleOpenChange(false);
    const handleMaximize = () => setIsMaximized(true);
    const handleMinimize = () => setIsMaximized(false);

    useImperativeHandle(ref, () => ({
      open: () => handleOpenChange(true),
      close: handleClose,
      toggle: handleToggle,
      maximize: handleMaximize,
      minimize: handleMinimize,
    }));

    const handleResizeMouseDown = (e: React.MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (!contentRef.current) return;
      setIsDragging(true);
      startY.current = e.clientY;
      startHeight.current = contentRef.current.offsetHeight;
      document.addEventListener('mousemove', handleResizeMouseMove);
      document.addEventListener('mouseup', handleResizeMouseUp);
    };

    const handleResizeMouseMove = (e: MouseEvent) => {
      if (!isDragging || !contentRef.current) return;
      const deltaY = startY.current - e.clientY;
      const newHeight = Math.max(minHeight, Math.min(maxHeight, startHeight.current + deltaY));
      setHeight(newHeight);
    };

    const handleResizeMouseUp = () => {
      setIsDragging(false);
      document.removeEventListener('mousemove', handleResizeMouseMove);
      document.removeEventListener('mouseup', handleResizeMouseUp);
    };

    useEffect(() => {
      return () => {
        document.removeEventListener('mousemove', handleResizeMouseMove);
        document.removeEventListener('mouseup', handleResizeMouseUp);
      };
    }, []);

    const generatedId = React.useId();
    const panelId = id || `panel-${generatedId}`;
    const contentId = `${panelId}-content`;

    const defaultHeaderActions = (
      <div className="flex items-center gap-1">
        {headerActions && typeof headerActions === 'object' && 'showToggle' in headerActions && headerActions.showToggle && (
          <button
            type="button"
            onClick={handleToggle}
            className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors"
            aria-label={currentOpen ? 'Collapse' : 'Expand'}
            aria-expanded={currentOpen}
          >
            {currentOpen ? <ChevronUp className="h-4 w-4" /> : <ChevronDown className="h-4 w-4" />}
          </button>
        )}
        {headerActions && typeof headerActions === 'object' && 'showMaximize' in headerActions && headerActions.showMaximize && !isMaximized && (
          <button
            type="button"
            onClick={handleMaximize}
            className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors"
            aria-label="Maximize"
          >
            <Maximize className="h-4 w-4" />
          </button>
        )}
        {headerActions && typeof headerActions === 'object' && 'showMaximize' in headerActions && headerActions.showMaximize && isMaximized && (
          <button
            type="button"
            onClick={handleMinimize}
            className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors"
            aria-label="Minimize"
          >
            <Minimize className="h-4 w-4" />
          </button>
        )}
        {headerActions && typeof headerActions === 'object' && 'customActions' in headerActions && headerActions.customActions}
        {headerActions && typeof headerActions === 'object' && 'showClose' in headerActions && headerActions.showClose && (
          <button
            type="button"
            onClick={handleClose}
            className="p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-error hover:bg-quanteon-error/10 transition-colors"
            aria-label="Close panel"
          >
            <X className="h-4 w-4" />
          </button>
        )}
      </div>
    );

    const renderedHeaderActions = headerActions && typeof headerActions !== 'object'
      ? headerActions
      : defaultHeaderActions;

    return (
      <div
        ref={ref as any}
        className={cn(
          'rounded-xl overflow-hidden flex flex-col',
          variantStyles[variant],
          sizeStyles[size],
          isMaximized && 'fixed inset-0 z-50 max-w-full max-h-full',
          className,
        )}
        {...props}
      >
        <div
          className={cn(
            'flex items-center justify-between px-4 py-3 border-b border-quanteon-border/50',
            'bg-quanteon-bg-secondary/50',
            'cursor-default select-none',
          )}
        >
          <div className="flex-1 min-w-0">
            {title && (
              <h3 className="text-quanteon-text-primary font-semibold truncate">{title}</h3>
            )}
            {subtitle && (
              <p className="text-quanteon-text-secondary text-sm truncate">{subtitle}</p>
            )}
          </div>
          <div className="flex items-center gap-1 ml-4 flex-shrink-0">
            {renderedHeaderActions}
          </div>
        </div>

        <AnimatePresence>
          {currentOpen && (
            <motion.div
              id={contentId}
              ref={contentRef}
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: isMaximized ? 'auto' : height || 'auto', opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              transition={{ duration: 0.25, ease: [0.4, 0, 0.2, 1] }}
              className={cn(
                'overflow-hidden',
                isMaximized ? 'flex-1 flex flex-col' : '',
                height !== null && !isMaximized && `h-[${height}px]`,
              )}
              style={{ height: height !== null && !isMaximized ? height : undefined }}
              role="region"
              aria-labelledby={title ? panelId : undefined}
            >
              <div className="flex-1 overflow-auto p-4">
                {children}
              </div>
              {resizable && !isMaximized && (
                <div
                  ref={resizeHandleRef}
                  className="h-2 cursor-row-resize bg-quanteon-border/50 hover:bg-quanteon-primary/50 transition-colors flex items-center justify-center"
                  onMouseDown={handleResizeMouseDown}
                  role="separator"
                  aria-orientation="horizontal"
                  aria-label="Resize panel"
                  tabIndex={0}
                  onKeyDown={(e) => {
                    if (e.key === 'ArrowUp') {
                      e.preventDefault();
                      setHeight((h) => Math.max(minHeight, (h || minHeight) - 20));
                    } else if (e.key === 'ArrowDown') {
                      e.preventDefault();
                      setHeight((h) => Math.min(maxHeight, (h || minHeight) + 20));
                    }
                  }}
                >
                  <div className="w-8 h-px bg-quanteon-border rounded-full" />
                </div>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    );
  },
);

Panel.displayName = 'Panel';