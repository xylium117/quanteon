import { useState, useEffect, useCallback, useMemo } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { Sidebar } from './Sidebar';
import { TopNav } from './TopNav';
import { PanelLayout } from './PanelLayout';
import { CommandPalette } from '../navigation/CommandPalette';
import { Breadcrumb } from '../navigation/Breadcrumb';
import { ViewMode, SimulationStatus } from '@quanteon/core';
import { clsx } from 'clsx';

interface AppShellProps {
  /** Current active view */
  activeView: ViewMode;
  /** Callback when view changes */
  onViewChange: (view: ViewMode) => void;
  /** Workspace name */
  workspaceName?: string;
  /** Experiment name */
  experimentName?: string;
  /** Simulation status */
  simulationStatus?: SimulationStatus;
  /** Callback for simulation controls */
  onSimulationControl?: (action: 'run' | 'pause' | 'stop' | 'step') => void;
  /** Theme: 'dark' | 'light' | 'system' */
  theme?: 'dark' | 'light' | 'system';
  /** Callback for theme change */
  onThemeChange?: (theme: 'dark' | 'light' | 'system') => void;
  /** Left panel content */
  leftPanel?: React.ReactNode;
  /** Center panel content */
  centerPanel: React.ReactNode;
  /** Right panel content */
  rightPanel?: React.ReactNode;
  /** Breadcrumb items */
  breadcrumbs?: Array<{ label: string; href?: string; onClick?: () => void }>;
  /** Show simulation controls in top nav */
  showSimulationControls?: boolean;
  /** ClassName */
  className?: string;
  /** Children (alternative to panel props) */
  children?: React.ReactNode;
}

const STORAGE_KEY = 'quanteon-app-shell';

export function AppShell({
  activeView,
  onViewChange,
  workspaceName = 'Default Workspace',
  experimentName = 'Untitled Experiment',
  simulationStatus,
  onSimulationControl,
  theme = 'dark',
  onThemeChange,
  leftPanel,
  centerPanel,
  rightPanel,
  breadcrumbs,
  showSimulationControls = true,
  className,
  children,
}: AppShellProps) {
  const [sidebarCollapsed, setSidebarCollapsed] = useState(() => {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      try {
        return JSON.parse(saved).sidebarCollapsed ?? false;
      } catch {
        return false;
      }
    }
    return false;
  });
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [mounted, setMounted] = useState(false);

  // Apply theme on mount and change
  useEffect(() => {
    setMounted(true);
    const root = document.documentElement;
    if (theme === 'dark' || (theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches)) {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }
  }, [theme]);

  // Persist sidebar state
  useEffect(() => {
    if (!mounted) return;
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ sidebarCollapsed }));
  }, [sidebarCollapsed, mounted]);

  // Handle keyboard shortcuts globally
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // Cmd/Ctrl + B to toggle sidebar
      if ((e.metaKey || e.ctrlKey) && e.key === 'b') {
        e.preventDefault();
        setSidebarCollapsed((prev: boolean) => !prev);
      }
      // Cmd/Ctrl + K for command palette
      if ((e.metaKey || e.ctrlKey) && e.key === 'k') {
        e.preventDefault();
        setCommandPaletteOpen(true);
      }
      // Escape to close command palette
      if (e.key === 'Escape') {
        setCommandPaletteOpen(false);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, []);

  const handleCommandPaletteOpen = useCallback(() => {
    setCommandPaletteOpen(true);
  }, []);

  // Render nothing until mounted to avoid hydration mismatch
  if (!mounted) {
    return (
      <div className={clsx('min-h-screen bg-quanteon-bg', className)}>
        <div className="h-screen w-full" aria-hidden="true" />
      </div>
    );
  }

  const sidebarWidth = sidebarCollapsed ? 64 : 280;

  return (
    <div className={clsx('min-h-screen bg-quanteon-bg flex flex-col', className)}>
      {/* Top Navigation */}
      <TopNav
        activeView={activeView}
        onCommandPaletteOpen={handleCommandPaletteOpen}
        simulationStatus={simulationStatus}
        onSimulationControl={onSimulationControl}
        workspaceName={workspaceName}
        experimentName={experimentName}
        theme={theme}
        onThemeChange={onThemeChange}
        showSimulationControls={showSimulationControls}
      />

      {/* Main Content Area */}
      <div className="flex-1 flex overflow-hidden pt-14">
        {/* Sidebar */}
        <Sidebar
          activeView={activeView}
          onViewChange={onViewChange}
          collapsed={sidebarCollapsed}
          onCollapseChange={setSidebarCollapsed}
          workspaceName={workspaceName}
          experimentName={experimentName}
        />

        {/* Content with Panels */}
        <motion.div
          key={sidebarCollapsed ? 'collapsed' : 'expanded'}
          initial={false}
          animate={{
            marginLeft: sidebarWidth,
            width: `calc(100% - ${sidebarWidth}px)`,
          }}
          transition={{ duration: 0.3, ease: 'easeInOut' }}
          className="flex-1 flex flex-col min-w-0 relative lg:relative"
        >
          {/* Breadcrumb */}
          {breadcrumbs && breadcrumbs.length > 0 && (
            <div className="px-4 py-2 border-b border-quanteon-border bg-quanteon-bg/50 backdrop-blur-sm">
              <Breadcrumb items={breadcrumbs} />
            </div>
          )}

          {/* Panel Layout or Children */}
          {children ? (
            <div className="flex-1 overflow-auto">{children}</div>
          ) : (
            <PanelLayout
              left={leftPanel}
              center={centerPanel}
              right={rightPanel}
              leftProps={{ defaultSize: 280, minSize: 200, maxSize: 400 }}
              rightProps={{ defaultSize: 320, minSize: 240, maxSize: 500 }}
            />
          )}
        </motion.div>
      </div>

      {/* Command Palette Modal */}
      <AnimatePresence>
        {commandPaletteOpen && (
          <CommandPalette
            key="command-palette"
            onClose={() => setCommandPaletteOpen(false)}
            activeView={activeView}
            workspaceName={workspaceName}
            experimentName={experimentName}
            simulationStatus={simulationStatus}
            onSimulationControl={onSimulationControl}
          />
        )}
      </AnimatePresence>
    </div>
  );
}

export default AppShell;