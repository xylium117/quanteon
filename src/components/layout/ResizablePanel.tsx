import { useState, useEffect, useRef, useCallback } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { ChevronLeft, ChevronRight, ChevronUp, ChevronDown, GripVertical } from 'lucide-react';
import { clsx } from 'clsx';

export interface ResizablePanelProps {
  /** Initial size in pixels or percentage */
  defaultSize: number;
  /** Minimum size in pixels */
  minSize?: number;
  /** Maximum size in pixels */
  maxSize?: number;
  /** Panel position for persistence key */
  position: 'left' | 'center' | 'right';
  /** Whether panel can be collapsed */
  collapsible?: boolean;
  /** Custom className */
  className?: string;
  /** Children content */
  children: React.ReactNode;
  /** Called when size changes */
  onSizeChange?: (size: number, collapsed: boolean) => void;
  /** Orientation */
  orientation?: 'horizontal' | 'vertical';
}

const STORAGE_KEY = 'quanteon-panel-sizes';

interface PanelState {
  size: number;
  collapsed: boolean;
}

export function ResizablePanel({
  defaultSize,
  minSize = 200,
  maxSize = 800,
  position,
  collapsible = true,
  className,
  children,
  onSizeChange,
  orientation = 'horizontal',
}: ResizablePanelProps) {
  const [size, setSize] = useState<number>(() => {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      try {
        const parsed = JSON.parse(saved);
        return parsed[position]?.size ?? defaultSize;
      } catch {
        return defaultSize;
      }
    }
    return defaultSize;
  });
  const [collapsed, setCollapsed] = useState<boolean>(() => {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      try {
        const parsed = JSON.parse(saved);
        return parsed[position]?.collapsed ?? false;
      } catch {
        return false;
      }
    }
    return false;
  });
  const [isDragging, setIsDragging] = useState(false);
  const panelRef = useRef<HTMLDivElement>(null);
  const startSizeRef = useRef(0);
  const startPosRef = useRef(0);

  const saveState = useCallback(() => {
    const saved = localStorage.getItem(STORAGE_KEY);
    let parsed: Record<string, PanelState> = {};
    if (saved) {
      try {
        parsed = JSON.parse(saved);
      } catch {
        parsed = {};
      }
    }
    parsed[position] = { size, collapsed };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(parsed));
    onSizeChange?.(size, collapsed);
  }, [position, size, collapsed, onSizeChange]);

  useEffect(() => {
    saveState();
  }, [saveState]);

  const handleMouseDown = useCallback((e: React.MouseEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    setIsDragging(true);
    startSizeRef.current = size;
    startPosRef.current = orientation === 'horizontal' ? e.clientX : e.clientY;
    document.addEventListener('mousemove', handleMouseMove);
    document.addEventListener('mouseup', handleMouseUp);
    document.body.style.cursor = orientation === 'horizontal' ? 'col-resize' : 'row-resize';
    document.body.style.userSelect = 'none';
  }, [size, orientation]);

  const handleMouseMove = useCallback((e: MouseEvent) => {
    if (!isDragging) return;
    const delta = orientation === 'horizontal' ? e.clientX - startPosRef.current : e.clientY - startPosRef.current;
    const newSize = Math.max(minSize, Math.min(maxSize, startSizeRef.current + delta));
    setSize(newSize);
  }, [isDragging, minSize, maxSize, orientation]);

  const handleMouseUp = useCallback(() => {
    setIsDragging(false);
    document.removeEventListener('mousemove', handleMouseMove);
    document.removeEventListener('mouseup', handleMouseUp);
    document.body.style.cursor = '';
    document.body.style.userSelect = '';
  }, [handleMouseMove]);

  const toggleCollapse = useCallback(() => {
    setCollapsed((prev) => !prev);
  }, []);

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (!collapsible) return;
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        toggleCollapse();
      }
    },
    [collapsible, toggleCollapse]
  );

  if (collapsed && collapsible) {
    return (
      <AnimatePresence mode="wait">
        <motion.div
          key="collapsed"
          initial={{ width: 0, opacity: 0 }}
          animate={{ width: 32, opacity: 1 }}
          exit={{ width: 0, opacity: 0 }}
          transition={{ duration: 0.2, ease: 'easeInOut' }}
          className={clsx(
            'flex-shrink-0 bg-quanteon-bg-elevated border-r border-quanteon-border',
            orientation === 'horizontal' ? 'w-[32px] h-full' : 'w-full h-[32px]',
            className
          )}
          role="button"
          tabIndex={0}
          aria-label={`Expand ${position} panel`}
          onClick={toggleCollapse}
          onKeyDown={handleKeyDown}
        >
          <div
            className={clsx(
              'flex items-center justify-center h-full w-full',
              orientation === 'horizontal' ? 'rotate-90' : ''
            )}
          >
            {orientation === 'horizontal' ? (
              position === 'left' ? (
                <ChevronRight className="w-5 h-5 text-quanteon-text-secondary" />
              ) : (
                <ChevronLeft className="w-5 h-5 text-quanteon-text-secondary" />
              )
            ) : (
              position === 'left' ? (
                <ChevronDown className="w-5 h-5 text-quanteon-text-secondary" />
              ) : (
                <ChevronUp className="w-5 h-5 text-quanteon-text-secondary" />
              )
            )}
          </div>
        </motion.div>
      </AnimatePresence>
    );
  }

  return (
    <div
      ref={panelRef}
      className={clsx(
        'relative flex flex-col bg-quanteon-bg-elevated',
        orientation === 'horizontal'
          ? 'border-r border-quanteon-border transition-width duration-200 ease-in-out'
          : 'border-b border-quanteon-border transition-height duration-200 ease-in-out',
        className
      )}
      style={
        orientation === 'horizontal'
          ? { width: `${size}px`, flexShrink: 0 }
          : { height: `${size}px`, flexShrink: 0 }
      }
      role="region"
      aria-label={`${position} panel`}
    >
      <div className="flex-1 overflow-auto">{children}</div>

      {collapsible && (
        <motion.button
          whileHover={{ scale: 1.1 }}
          whileTap={{ scale: 0.95 }}
          onMouseDown={handleMouseDown}
          onClick={(e) => e.stopPropagation()}
          className={clsx(
            'flex items-center justify-center bg-quanteon-bg-secondary border-t border-quanteon-border',
            'hover:bg-quanteon-border transition-colors',
            orientation === 'horizontal'
              ? 'w-full h-8 cursor-col-resize'
              : 'w-8 h-full cursor-row-resize'
          )}
          aria-label={`Drag to resize ${position} panel`}
          aria-expanded={!collapsed}
        >
          <GripVertical className={clsx('w-4 h-4 text-quanteon-text-secondary', orientation === 'horizontal' ? 'rotate-90' : '')} />
        </motion.button>
      )}

      {collapsible && (
        <motion.button
          whileHover={{ scale: 1.1 }}
          whileTap={{ scale: 0.95 }}
          onClick={(e) => {
            e.stopPropagation();
            toggleCollapse();
          }}
          className={clsx(
            'absolute top-2 right-2 p-1 rounded hover:bg-quanteon-border transition-colors',
            'bg-quanteon-bg-secondary border border-quanteon-border'
          )}
          aria-label={`Collapse ${position} panel`}
        >
          {orientation === 'horizontal' ? (
            position === 'left' ? (
              <ChevronLeft className="w-4 h-4 text-quanteon-text-secondary" />
            ) : (
              <ChevronRight className="w-4 h-4 text-quanteon-text-secondary" />
            )
          ) : (
            position === 'left' ? (
              <ChevronUp className="w-4 h-4 text-quanteon-text-secondary" />
            ) : (
              <ChevronDown className="w-4 h-4 text-quanteon-text-secondary" />
            )
          )}
        </motion.button>
      )}
    </div>
  );
}

export default ResizablePanel;