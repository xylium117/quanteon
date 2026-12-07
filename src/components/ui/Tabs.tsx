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

export type TabsOrientation = 'horizontal' | 'vertical';
export type TabsVariant = 'line' | 'enclosed' | 'soft' | 'pills';

export interface TabItem {
  value: string;
  label: ReactNode;
  disabled?: boolean;
  icon?: ReactNode;
  badge?: string | number;
}

export interface TabsProps extends Omit<HTMLAttributes<HTMLDivElement>, 'onChange'> {
  tabs: TabItem[];
  value: string;
  onChange: (value: string) => void;
  orientation?: TabsOrientation;
  variant?: TabsVariant;
  fullWidth?: boolean;
  className?: string;
}

interface TabsListProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  'aria-label'?: string;
}

interface TabsTriggerProps extends HTMLAttributes<HTMLButtonElement> {
  value: string;
  disabled?: boolean;
  children: ReactNode;
}

interface TabsContentProps extends HTMLAttributes<HTMLDivElement> {
  value: string;
  children: ReactNode;
  forceMount?: boolean;
}

interface TabsIndicatorProps extends HTMLAttributes<HTMLDivElement> {}

export const Tabs = forwardRef<HTMLDivElement, TabsProps>(
  (
    {
      tabs,
      value,
      onChange,
      orientation = 'horizontal',
      variant = 'line',
      fullWidth = false,
      className,
      children,
      ...props
    },
    ref,
  ) => {
    const tabsRef = useRef<HTMLDivElement>(null);
    const indicatorRef = useRef<HTMLDivElement>(null);
    const triggerRefs = useRef<Map<string, HTMLButtonElement>>(new Map());

    const [indicatorStyle, setIndicatorStyle] = useState<React.CSSProperties>({});

    const updateIndicator = () => {
      const activeTrigger = triggerRefs.current.get(value);
      const indicator = indicatorRef.current;
      const list = tabsRef.current;

      if (!activeTrigger || !indicator || !list) return;

      const listRect = list.getBoundingClientRect();
      const triggerRect = activeTrigger.getBoundingClientRect();

      if (orientation === 'horizontal') {
        setIndicatorStyle({
          width: triggerRect.width,
          height: variant === 'line' ? 2 : '100%',
          left: triggerRect.left - listRect.left,
          top: variant === 'line' ? 'auto' : 0,
          bottom: variant === 'line' ? 0 : 'auto',
          transform: 'none',
        });
      } else {
        setIndicatorStyle({
          height: triggerRect.height,
          width: variant === 'line' ? 2 : '100%',
          top: triggerRect.top - listRect.top,
          left: variant === 'line' ? 'auto' : 0,
          right: variant === 'line' ? 0 : 'auto',
          transform: 'none',
        });
      }
    };

    useEffect(() => {
      updateIndicator();
      const resizeObserver = new ResizeObserver(updateIndicator);
      if (tabsRef.current) resizeObserver.observe(tabsRef.current);
      return () => resizeObserver.disconnect();
    }, [value, orientation, variant, tabs]);

    useEffect(() => {
      updateIndicator();
    }, [value]);

    const handleKeyDown = (e: React.KeyboardEvent, index: number) => {
      const enabledTabs = tabs.filter((t) => !t.disabled);
      const currentIndex = enabledTabs.findIndex((t) => t.value === value);
      let newIndex = currentIndex;

      if (orientation === 'horizontal') {
        if (e.key === 'ArrowRight') newIndex = Math.min(currentIndex + 1, enabledTabs.length - 1);
        if (e.key === 'ArrowLeft') newIndex = Math.max(currentIndex - 1, 0);
      } else {
        if (e.key === 'ArrowDown') newIndex = Math.min(currentIndex + 1, enabledTabs.length - 1);
        if (e.key === 'ArrowUp') newIndex = Math.max(currentIndex - 1, 0);
      }

      if (e.key === 'Home') newIndex = 0;
      if (e.key === 'End') newIndex = enabledTabs.length - 1;

      if (newIndex !== currentIndex) {
        e.preventDefault();
        onChange(enabledTabs[newIndex].value);
        triggerRefs.current.get(enabledTabs[newIndex].value)?.focus();
      }
    };

    const variantBaseStyles = {
      line: 'bg-transparent',
      enclosed: 'bg-quanteon-bg-secondary border border-quanteon-border',
      soft: 'bg-transparent',
      pills: 'bg-transparent',
    };

    const variantActiveStyles = {
      line: 'text-quanteon-primary',
      enclosed: 'bg-quanteon-bg-elevated text-quanteon-primary',
      soft: 'bg-quanteon-primary/15 text-quanteon-primary',
      pills: 'bg-quanteon-primary text-quanteon-bg shadow-sm',
    };

    const variantInactiveStyles = {
      line: 'text-quanteon-text-secondary hover:text-quanteon-text-primary',
      enclosed: 'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-elevated',
      soft: 'text-quanteon-text-secondary hover:text-quanteon-text-primary',
      pills: 'text-quanteon-text-secondary hover:text-quanteon-text-primary',
    };

    return (
      <div
        ref={ref}
        className={cn('flex flex-col', orientation === 'vertical' && 'flex-row', className)}
        {...props}
      >
        <div
          ref={tabsRef}
          role="tablist"
          aria-orientation={orientation}
          className={cn(
            'relative flex items-center gap-1 p-1',
            'rounded-lg',
            variantBaseStyles[variant],
            orientation === 'horizontal' ? 'w-full' : 'h-full flex-col',
            variant === 'enclosed' && 'bg-quanteon-bg-secondary border-quanteon-border',
            variant === 'pills' && 'bg-quanteon-bg-secondary',
          )}
        >
          {variant !== 'line' && (
            <motion.div
              ref={indicatorRef}
              className={cn(
                'absolute rounded-lg transition-all duration-200 ease-out',
                'pointer-events-none z-0',
                variant === 'enclosed' && 'shadow-sm',
                variant === 'soft' && 'bg-quanteon-primary/15',
                variant === 'pills' && 'bg-quanteon-primary shadow-sm',
              )}
              style={indicatorStyle}
            />
          )}
          {tabs.map((tab, index) => (
            <TabsTrigger
              key={tab.value}
              ref={(el) => {
                if (el) triggerRefs.current.set(tab.value, el);
                else triggerRefs.current.delete(tab.value);
              }}
              value={tab.value}
              disabled={tab.disabled}
              isActive={tab.value === value}
              orientation={orientation}
              variant={variant}
              onClick={() => !tab.disabled && onChange(tab.value)}
              onKeyDown={(e) => handleKeyDown(e, index)}
              fullWidth={fullWidth}
            >
              <span className="flex items-center gap-2">
                {tab.icon && <span className="flex-shrink-0" aria-hidden="true">{tab.icon}</span>}
                <span className="truncate">{tab.label}</span>
                {tab.badge !== undefined && (
                  <span
                    className={cn(
                      'px-1.5 py-0.5 rounded-full text-xs font-medium',
                      variant === 'pills' && tab.value === value
                        ? 'bg-quanteon-bg text-quanteon-primary'
                        : 'bg-quanteon-primary/20 text-quanteon-primary',
                    )}
                  >
                    {tab.badge}
                  </span>
                )}
              </span>
            </TabsTrigger>
          ))}
          {variant === 'line' && (
            <motion.div
              ref={indicatorRef}
              className="absolute bottom-0 h-0.5 bg-quanteon-primary rounded-full transition-all duration-200 ease-out pointer-events-none z-10"
              style={indicatorStyle}
            />
          )}
        </div>

        <AnimatePresence mode="wait">
          {tabs.map((tab) => (
            <TabsContent
              key={tab.value}
              value={tab.value}
              selectedValue={value}
              forceMount
            >
              {children}
            </TabsContent>
          ))}
        </AnimatePresence>
      </div>
    );
  },
);

Tabs.displayName = 'Tabs';

interface TabsTriggerPropsInternal extends HTMLAttributes<HTMLButtonElement> {
  value: string;
  disabled?: boolean;
  isActive: boolean;
  orientation: TabsOrientation;
  variant: TabsVariant;
  fullWidth?: boolean;
  children: ReactNode;
}

const TabsTrigger = forwardRef<HTMLButtonElement, TabsTriggerPropsInternal>(
  (
    {
      value,
      disabled,
      isActive,
      orientation,
      variant,
      fullWidth,
      children,
      className,
      ...props
    },
    ref,
  ) => {
    const variantActiveStyles = {
      line: 'text-quanteon-primary',
      enclosed: 'bg-quanteon-bg-elevated text-quanteon-primary',
      soft: 'bg-quanteon-primary/15 text-quanteon-primary',
      pills: 'bg-quanteon-primary text-quanteon-bg shadow-sm',
    };

    const variantInactiveStyles = {
      line: 'text-quanteon-text-secondary hover:text-quanteon-text-primary',
      enclosed: 'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-elevated',
      soft: 'text-quanteon-text-secondary hover:text-quanteon-text-primary',
      pills: 'text-quanteon-text-secondary hover:text-quanteon-text-primary',
    };

    return (
      <button
        ref={ref}
        role="tab"
        id={`tab-${value}`}
        aria-selected={isActive}
        aria-controls={`panel-${value}`}
        tabIndex={isActive ? 0 : -1}
        disabled={disabled}
        type="button"
        className={cn(
          'relative z-10 flex items-center justify-center gap-2 font-medium transition-all duration-200',
          'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-quanteon-primary/40 focus-visible:ring-offset-2 focus-visible:ring-offset-quanteon-bg',
          'disabled:opacity-40 disabled:cursor-not-allowed',
          'rounded-lg',
          orientation === 'horizontal' ? 'px-4 py-2' : 'px-3 py-2.5 w-full text-left',
          fullWidth && orientation === 'horizontal' && 'flex-1',
          isActive ? variantActiveStyles[variant] : variantInactiveStyles[variant],
          className,
        )}
        {...props}
      >
        {children}
      </button>
    );
  },
);

TabsTrigger.displayName = 'TabsTrigger';

interface TabsContentPropsInternal extends Omit<
  HTMLAttributes<HTMLDivElement>,
  'onAnimationStart' | 'onDrag' | 'onDragEnd' | 'onDragStart'
> {
  value: string;
  selectedValue: string;
  forceMount?: boolean;
  children: ReactNode;
}

const TabsContent = forwardRef<HTMLDivElement, TabsContentPropsInternal>(
  ({ value, selectedValue, forceMount = false, children, className, ...props }, ref) => {
    const isSelected = value === selectedValue;

    if (!forceMount && !isSelected) return null;

    return (
      <motion.div
        ref={ref}
        role="tabpanel"
        id={`panel-${value}`}
        aria-labelledby={`tab-${value}`}
        hidden={!isSelected}
        initial={{ opacity: 0, y: 4 }}
        animate={{ opacity: 1, y: 0 }}
        exit={{ opacity: 0, y: -4 }}
        transition={{ duration: 0.2 }}
        className={cn('focus:outline-none', className)}
        {...props}
      >
        {children}
      </motion.div>
    );
  },
);

TabsContent.displayName = 'TabsContent';

export { TabsTrigger, TabsContent };