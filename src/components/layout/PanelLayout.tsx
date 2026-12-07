import { useState, useEffect, useCallback } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { ResizablePanel, ResizablePanelProps } from './ResizablePanel';
import { clsx } from 'clsx';

interface PanelLayoutProps {
  /** Left panel content */
  left?: React.ReactNode;
  /** Center panel content (required) */
  center: React.ReactNode;
  /** Right panel content */
  right?: React.ReactNode;
  /** Left panel props */
  leftProps?: Partial<ResizablePanelProps>;
  /** Right panel props */
  rightProps?: Partial<ResizablePanelProps>;
  /** Custom className */
  className?: string;
  /** Called when any panel size changes */
  onLayoutChange?: (layout: { left: number; center: number; right: number; leftCollapsed: boolean; rightCollapsed: boolean }) => void;
}

const STORAGE_KEY = 'quanteon-panel-layout';

interface LayoutState {
  left: { size: number; collapsed: boolean };
  center: { size: number };
  right: { size: number; collapsed: boolean };
}

export function PanelLayout({
  left,
  center,
  right,
  leftProps = {},
  rightProps = {},
  className,
  onLayoutChange,
}: PanelLayoutProps) {
  const [layout, setLayout] = useState<LayoutState>(() => {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      try {
        return JSON.parse(saved);
      } catch {
        // Use defaults
      }
    }
    return {
      left: { size: leftProps.defaultSize ?? 280, collapsed: false },
      center: { size: 0 },
      right: { size: rightProps.defaultSize ?? 320, collapsed: false },
    };
  });

  const saveLayout = useCallback(() => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(layout));
    onLayoutChange?.({
      left: layout.left.size,
      center: layout.center.size,
      right: layout.right.size,
      leftCollapsed: layout.left.collapsed,
      rightCollapsed: layout.right.collapsed,
    });
  }, [layout, onLayoutChange]);

  useEffect(() => {
    saveLayout();
  }, [saveLayout]);

  const handleLeftChange = useCallback((size: number, collapsed: boolean) => {
    setLayout((prev) => ({ ...prev, left: { size, collapsed } }));
  }, []);

  const handleRightChange = useCallback((size: number, collapsed: boolean) => {
    setLayout((prev) => ({ ...prev, right: { size, collapsed } }));
  }, []);

  // Calculate center width
  const containerWidth = typeof window !== 'undefined' ? window.innerWidth : 1200;
  const leftWidth = layout.left.collapsed ? 32 : layout.left.size;
  const rightWidth = layout.right.collapsed ? 32 : layout.right.size;
  const centerWidth = Math.max(0, containerWidth - leftWidth - rightWidth);

  // Update center size in state
  useEffect(() => {
    setLayout((prev) => ({ ...prev, center: { size: centerWidth } }));
  }, [centerWidth]);

  return (
    <motion.div
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx('flex flex-col h-full w-full', className)}
      role="region"
      aria-label="Main content area"
    >
      <div className="flex-1 flex overflow-hidden">
        {/* Left Panel */}
        <AnimatePresence mode="wait">
          {left && (
            <motion.div
              key={layout.left.collapsed ? 'collapsed' : 'expanded'}
              initial={{ width: 0, opacity: 0 }}
              animate={{ width: layout.left.collapsed ? 32 : layout.left.size, opacity: 1 }}
              exit={{ width: 0, opacity: 0 }}
              transition={{ duration: 0.25, ease: 'easeInOut' }}
            >
              <ResizablePanel
                position="left"
                defaultSize={leftProps.defaultSize ?? 280}
                minSize={leftProps.minSize ?? 200}
                maxSize={leftProps.maxSize ?? 400}
                collapsible={leftProps.collapsible ?? true}
                onSizeChange={handleLeftChange}
                {...leftProps}
              >
                {left}
              </ResizablePanel>
            </motion.div>
          )}
        </AnimatePresence>

        {/* Center Panel */}
        <motion.div
          className="flex-1 flex flex-col min-w-0 overflow-hidden"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          style={{ width: centerWidth }}
        >
          {center}
        </motion.div>

        {/* Right Panel */}
        <AnimatePresence mode="wait">
          {right && (
            <motion.div
              key={layout.right.collapsed ? 'collapsed' : 'expanded'}
              initial={{ width: 0, opacity: 0 }}
              animate={{ width: layout.right.collapsed ? 32 : layout.right.size, opacity: 1 }}
              exit={{ width: 0, opacity: 0 }}
              transition={{ duration: 0.25, ease: 'easeInOut' }}
            >
              <ResizablePanel
                position="right"
                defaultSize={rightProps.defaultSize ?? 320}
                minSize={rightProps.minSize ?? 240}
                maxSize={rightProps.maxSize ?? 500}
                collapsible={rightProps.collapsible ?? true}
                onSizeChange={handleRightChange}
                {...rightProps}
              >
                {right}
              </ResizablePanel>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </motion.div>
  );
}

export default PanelLayout;