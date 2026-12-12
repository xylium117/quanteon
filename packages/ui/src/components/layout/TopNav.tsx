import { useState, useRef, useEffect, useCallback } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  Search,
  Sun,
  Moon,
  Bell,
  BellOff,
  Globe,
  Wifi,
  WifiOff,
  Zap,
  Menu,
  X,
  ChevronDown,
  ChevronUp,
  RefreshCw,
  Play,
  Pause,
  Square as Stop,
  SkipForward,
  Settings,
  Download,
  Upload,
  Share2,
  HelpCircle,
  Info,
  AlertTriangle,
  CheckCircle,
  XCircle,
  Loader2,
} from 'lucide-react';
import { clsx } from 'clsx';
import { CommandPalette } from '../navigation/CommandPalette';
import { ViewMode, SimulationStatus } from '@quanteon/core';

interface TopNavProps {
  /** Current view mode */
  activeView: ViewMode;
  /** Callback to open command palette */
  onCommandPaletteOpen?: () => void;
  /** Simulation status */
  simulationStatus?: SimulationStatus;
  /** Callback for simulation controls */
  onSimulationControl?: (action: 'run' | 'pause' | 'stop' | 'step') => void;
  /** Workspace name */
  workspaceName?: string;
  /** Experiment name */
  experimentName?: string;
  /** Theme: 'dark' | 'light' | 'system' */
  theme?: 'dark' | 'light' | 'system';
  /** Callback for theme change */
  onThemeChange?: (theme: 'dark' | 'light' | 'system') => void;
  /** Show simulation controls */
  showSimulationControls?: boolean;
  /** ClassName */
  className?: string;
}

const THEME_OPTIONS = [
  { value: 'dark' as const, label: 'Dark', icon: Moon },
  { value: 'light' as const, label: 'Light', icon: Sun },
  { value: 'system' as const, label: 'System', icon: Globe },
] as const;

const STATUS_INDICATORS = {
  idle: { icon: CheckCircle, color: 'text-quanteon-text-secondary', label: 'Ready' },
  running: { icon: Loader2, color: 'text-quanteon-primary animate-spin', label: 'Running' },
  paused: { icon: Pause, color: 'text-quanteon-warning', label: 'Paused' },
  completed: { icon: CheckCircle, color: 'text-quanteon-secondary', label: 'Completed' },
  error: { icon: XCircle, color: 'text-quanteon-error', label: 'Error' },
  cancelled: { icon: Stop, color: 'text-quanteon-text-secondary', label: 'Cancelled' },
} as const;

export function TopNav({
  activeView,
  onCommandPaletteOpen,
  simulationStatus,
  onSimulationControl,
  workspaceName = 'Default Workspace',
  experimentName = 'Untitled Experiment',
  theme = 'dark',
  onThemeChange,
  showSimulationControls = true,
  className,
}: TopNavProps) {
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [themeMenuOpen, setThemeMenuOpen] = useState(false);
  const [statusMenuOpen, setStatusMenuOpen] = useState(false);
  const [notificationsOpen, setNotificationsOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const themeMenuRef = useRef<HTMLDivElement>(null);
  const statusMenuRef = useRef<HTMLDivElement>(null);
  const notificationsRef = useRef<HTMLDivElement>(null);

  // Close menus on outside click
  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (themeMenuRef.current && !themeMenuRef.current.contains(e.target as Node)) {
        setThemeMenuOpen(false);
      }
      if (statusMenuRef.current && !statusMenuRef.current.contains(e.target as Node)) {
        setStatusMenuOpen(false);
      }
      if (notificationsRef.current && !notificationsRef.current.contains(e.target as Node)) {
        setNotificationsOpen(false);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  // Handle keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // Cmd/Ctrl + K for command palette
      if ((e.metaKey || e.ctrlKey) && e.key === 'k') {
        e.preventDefault();
        onCommandPaletteOpen?.();
        setCommandPaletteOpen(true);
      }
      // Escape to close menus
      if (e.key === 'Escape') {
        setThemeMenuOpen(false);
        setStatusMenuOpen(false);
        setNotificationsOpen(false);
        setCommandPaletteOpen(false);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [onCommandPaletteOpen]);

  const handleThemeChange = useCallback(
    (newTheme: 'dark' | 'light' | 'system') => {
      onThemeChange?.(newTheme);
      setThemeMenuOpen(false);
      // Apply theme to document
      if (newTheme === 'dark' || (newTheme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches)) {
        document.documentElement.classList.add('dark');
      } else {
        document.documentElement.classList.remove('dark');
      }
    },
    [onThemeChange]
  );

  const status = simulationStatus?.state ?? 'idle';
  const statusConfig = STATUS_INDICATORS[status];

  return (
    <>
      {/* Command Palette */}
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

      {/* Top Navigation Bar */}
      <header
        className={clsx(
          'fixed top-0 left-0 right-0 z-30 h-14 bg-quanteon-bg/80 backdrop-blur-md border-b border-quanteon-border',
          'flex items-center justify-between px-4 gap-4',
          className
        )}
        role="banner"
      >
        {/* Left Section - Workspace & Experiment */}
        <div className="flex items-center gap-4 min-w-0 flex-shrink-0">
          <div className="hidden sm:flex items-center gap-2 px-3 py-1.5 rounded-lg bg-quanteon-bg-elevated border border-quanteon-border">
            <span className="text-xs font-medium text-quanteon-text-secondary uppercase tracking-wider">Workspace</span>
            <span className="text-sm font-medium text-quanteon-text-primary truncate max-w-[150px]">{workspaceName}</span>
            <ChevronDown className="w-4 h-4 text-quanteon-text-secondary" />
          </div>

          <div className="hidden md:flex items-center gap-2 px-3 py-1.5 rounded-lg bg-quanteon-bg-elevated border border-quanteon-border">
            <span className="text-xs font-medium text-quanteon-text-secondary uppercase tracking-wider">Experiment</span>
            <span className="text-sm font-medium text-quanteon-text-primary truncate max-w-[200px]">{experimentName}</span>
            <ChevronDown className="w-4 h-4 text-quanteon-text-secondary" />
          </div>
        </div>

        {/* Center Section - Search / View Indicator */}
        <div className="flex-1 flex items-center justify-center max-w-md mx-4">
          <div className="relative w-full max-w-xs">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-quanteon-text-secondary" aria-hidden="true" />
            <input
              type="search"
              placeholder="Search experiments, variables... (⌘K)"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  onCommandPaletteOpen?.();
                  setCommandPaletteOpen(true);
                }
              }}
              className="w-full pl-10 pr-4 py-2 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg text-sm text-quanteon-text-primary placeholder-quanteon-text-secondary focus:outline-none focus:ring-2 focus:ring-quanteon-primary focus:border-transparent transition-all"
              aria-label="Search"
            />
          </div>
        </div>

        {/* Right Section - Controls & Status */}
        <div className="flex items-center gap-2 flex-shrink-0">
          {/* Simulation Controls */}
          {showSimulationControls && (
            <div className="hidden sm:flex items-center gap-1 p-1 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg">
              <motion.button
                whileHover={{ scale: 1.05 }}
                whileTap={{ scale: 0.95 }}
                onClick={() => onSimulationControl?.('run')}
                disabled={status === 'running'}
                className={clsx(
                  'p-2 rounded transition-colors',
                  status === 'running' ? 'bg-quanteon-primary/20 text-quanteon-primary' : 'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary'
                )}
                aria-label="Run simulation"
                aria-disabled={status === 'running'}
              >
                <Play className="w-5 h-5" />
              </motion.button>

              <motion.button
                whileHover={{ scale: 1.05 }}
                whileTap={{ scale: 0.95 }}
                onClick={() => onSimulationControl?.('pause')}
                disabled={status !== 'running'}
                className={clsx(
                  'p-2 rounded transition-colors',
                  status === 'paused' ? 'bg-quanteon-warning/20 text-quanteon-warning' : 'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary'
                )}
                aria-label="Pause simulation"
                aria-disabled={status !== 'running'}
              >
                <Pause className="w-5 h-5" />
              </motion.button>

              <motion.button
                whileHover={{ scale: 1.05 }}
                whileTap={{ scale: 0.95 }}
                onClick={() => onSimulationControl?.('stop')}
                disabled={status === 'idle' || status === 'completed'}
                className={clsx(
                  'p-2 rounded transition-colors',
                  'text-quanteon-text-secondary hover:text-quanteon-error hover:bg-quanteon-error/10'
                )}
                aria-label="Stop simulation"
                aria-disabled={status === 'idle' || status === 'completed'}
              >
                <Stop className="w-5 h-5" />
              </motion.button>

              <motion.button
                whileHover={{ scale: 1.05 }}
                whileTap={{ scale: 0.95 }}
                onClick={() => onSimulationControl?.('step')}
                disabled={status === 'running'}
                className={clsx(
                  'p-2 rounded transition-colors',
                  'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary'
                )}
                aria-label="Step simulation"
                aria-disabled={status === 'running'}
              >
                <SkipForward className="w-5 h-5" />
              </motion.button>
            </div>
          )}

          {/* Progress Indicator */}
          {simulationStatus && (simulationStatus.state === 'running' || simulationStatus.state === 'paused') && (
            <div className="hidden lg:flex items-center gap-2 px-3 py-1.5 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg">
              <div className="relative w-32 h-2 bg-quanteon-bg-secondary rounded-full overflow-hidden">
                <motion.div
                  animate={{ width: `${simulationStatus.progress}%` }}
                  transition={{ duration: 0.3, ease: 'easeOut' }}
                  className="h-full bg-quanteon-primary rounded-full"
                />
              </div>
              <span className="text-xs font-mono text-quanteon-text-secondary w-20 text-right">
                {simulationStatus.progress.toFixed(1)}%
              </span>
            </div>
          )}

          {/* Theme Selector */}
          <div className="relative" ref={themeMenuRef}>
            <motion.button
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.95 }}
              onClick={() => setThemeMenuOpen(!themeMenuOpen)}
              className="p-2 rounded-lg bg-quanteon-bg-elevated border border-quanteon-border text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors"
              aria-label="Theme settings"
              aria-expanded={themeMenuOpen}
              aria-haspopup="menu"
            >
              {theme === 'dark' && <Moon className="w-5 h-5" />}
              {theme === 'light' && <Sun className="w-5 h-5" />}
              {theme === 'system' && <Globe className="w-5 h-5" />}
            </motion.button>

            <AnimatePresence>
              {themeMenuOpen && (
                <motion.div
                  key="theme-menu"
                  initial={{ opacity: 0, y: -8 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8 }}
                  transition={{ duration: 0.15 }}
                  className="absolute right-0 top-full mt-2 w-40 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg shadow-lg overflow-hidden z-50"
                  role="menu"
                >
                  {THEME_OPTIONS.map((option) => (
                    <motion.button
                      key={option.value}
                      whileHover={{ backgroundColor: 'var(--color-quanteon-border)' }}
                      whileTap={{ scale: 0.98 }}
                      onClick={() => handleThemeChange(option.value)}
                      className={clsx(
                        'w-full px-4 py-2 flex items-center gap-3 text-left',
                        theme === option.value ? 'bg-quanteon-primary/10 text-quanteon-primary' : 'text-quanteon-text-secondary hover:text-quanteon-text-primary'
                      )}
                      role="menuitem"
                      aria-selected={theme === option.value}
                    >
                      <option.icon className="w-5 h-5" aria-hidden="true" />
                      <span>{option.label}</span>
                      {theme === option.value && <CheckCircle className="w-4 h-4 ml-auto" />}
                    </motion.button>
                  ))}
                </motion.div>
              )}
            </AnimatePresence>
          </div>

          {/* Status Indicator */}
          <div className="relative" ref={statusMenuRef}>
            <motion.button
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.95 }}
              onClick={() => setStatusMenuOpen(!statusMenuOpen)}
              className={clsx(
                'flex items-center gap-2 px-3 py-1.5 rounded-lg bg-quanteon-bg-elevated border border-quanteon-border',
                'hover:bg-quanteon-bg-secondary transition-colors'
              )}
              aria-label="Simulation status"
              aria-expanded={statusMenuOpen}
              aria-haspopup="menu"
            >
              <statusConfig.icon className={clsx('w-4 h-4', statusConfig.color)} aria-hidden="true" />
              <span className="text-sm font-medium text-quanteon-text-primary hidden sm:inline">{statusConfig.label}</span>
              <ChevronDown className={clsx('w-4 h-4', statusConfig.color, status === 'running' && 'animate-spin')} />
            </motion.button>

            <AnimatePresence>
              {statusMenuOpen && (
                <motion.div
                  key="status-menu"
                  initial={{ opacity: 0, y: -8 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8 }}
                  transition={{ duration: 0.15 }}
                  className="absolute right-0 top-full mt-2 w-56 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg shadow-lg overflow-hidden z-50"
                  role="menu"
                >
                  <div className="p-2 border-b border-quanteon-border">
                    <p className="text-xs font-medium text-quanteon-text-secondary uppercase tracking-wider">Simulation Status</p>
                  </div>
                  <div className="py-1">
                    {simulationStatus && (
                      <>
                        <div className="px-4 py-2 text-sm text-quanteon-text-secondary">
                          Iteration: <span className="font-mono text-quanteon-text-primary ml-2">{simulationStatus.currentIteration.toLocaleString()}</span> / <span className="font-mono text-quanteon-text-primary">{simulationStatus.totalIterations.toLocaleString()}</span>
                        </div>
                        <div className="px-4 py-2 text-sm text-quanteon-text-secondary">
                          Elapsed: <span className="font-mono text-quanteon-text-primary ml-2">{(simulationStatus.elapsedMs / 1000).toFixed(1)}s</span>
                        </div>
                        {simulationStatus.estimatedRemainingMs > 0 && (
                          <div className="px-4 py-2 text-sm text-quanteon-text-secondary">
                            Est. Remaining: <span className="font-mono text-quanteon-text-primary ml-2">{(simulationStatus.estimatedRemainingMs / 1000).toFixed(1)}s</span>
                          </div>
                        )}
                      </>
                    )}
                    {simulationStatus?.error && (
                      <div className="px-4 py-2 text-sm text-quanteon-error border-t border-quanteon-border">
                        Error: {simulationStatus.error}
                      </div>
                    )}
                  </div>
                  <div className="p-2 border-t border-quanteon-border flex gap-2">
                    <button
                      onClick={() => onSimulationControl?.('run')}
                      disabled={status === 'running'}
                      className="flex-1 py-2 px-3 text-sm font-medium rounded bg-quanteon-primary/20 text-quanteon-primary hover:bg-quanteon-primary/30 transition-colors disabled:opacity-50"
                    >
                      Run
                    </button>
                    <button
                      onClick={() => onSimulationControl?.('pause')}
                      disabled={status !== 'running'}
                      className="flex-1 py-2 px-3 text-sm font-medium rounded bg-quanteon-warning/20 text-quanteon-warning hover:bg-quanteon-warning/30 transition-colors disabled:opacity-50"
                    >
                      Pause
                    </button>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </div>

          {/* Notifications */}
          <div className="relative" ref={notificationsRef}>
            <motion.button
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.95 }}
              onClick={() => setNotificationsOpen(!notificationsOpen)}
              className="p-2 rounded-lg bg-quanteon-bg-elevated border border-quanteon-border text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors relative"
              aria-label="Notifications"
              aria-expanded={notificationsOpen}
              aria-haspopup="menu"
            >
              <Bell className="w-5 h-5" />
              <span className="absolute -top-1 -right-1 w-4 h-4 bg-quanteon-error text-quanteon-bg text-xs rounded-full flex items-center justify-center">3</span>
            </motion.button>

            <AnimatePresence>
              {notificationsOpen && (
                <motion.div
                  key="notifications"
                  initial={{ opacity: 0, y: -8 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8 }}
                  transition={{ duration: 0.15 }}
                  className="absolute right-0 top-full mt-2 w-80 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg shadow-lg overflow-hidden z-50"
                  role="menu"
                >
                  <div className="p-3 border-b border-quanteon-border flex items-center justify-between">
                    <p className="text-sm font-medium text-quanteon-text-primary">Notifications</p>
                    <button className="text-xs text-quanteon-primary hover:underline">Mark all read</button>
                  </div>
                  <div className="max-h-96 overflow-y-auto">
                    {[
                      { id: 1, type: 'success', title: 'Simulation completed', message: 'Monte Carlo simulation finished with 10,000 iterations', time: '2 min ago' },
                      { id: 2, type: 'warning', title: 'High variance detected', message: 'Output variable "Total Cost" shows elevated variance', time: '15 min ago' },
                      { id: 3, type: 'info', title: 'New version available', message: 'QUANTEON v2.1.0 includes new distribution types', time: '1 hour ago' },
                    ].map((notif) => (
                      <button
                        key={notif.id}
                        className="w-full p-3 hover:bg-quanteon-bg-secondary transition-colors text-left border-b border-quanteon-border last:border-0"
                        role="menuitem"
                      >
                        <div className="flex items-start gap-3">
                          <div className={clsx(
                            'w-6 h-6 rounded-full flex items-center justify-center flex-shrink-0 mt-0.5',
                            notif.type === 'success' && 'bg-quanteon-secondary/20 text-quanteon-secondary',
                            notif.type === 'warning' && 'bg-quanteon-warning/20 text-quanteon-warning',
                            notif.type === 'info' && 'bg-quanteon-primary/20 text-quanteon-primary',
                            notif.type === 'error' && 'bg-quanteon-error/20 text-quanteon-error'
                          )}>
                            {notif.type === 'success' && <CheckCircle className="w-4 h-4" />}
                            {notif.type === 'warning' && <AlertTriangle className="w-4 h-4" />}
                            {notif.type === 'info' && <Info className="w-4 h-4" />}
                            {notif.type === 'error' && <XCircle className="w-4 h-4" />}
                          </div>
                          <div className="flex-1 min-w-0">
                            <p className="text-sm font-medium text-quanteon-text-primary">{notif.title}</p>
                            <p className="text-xs text-quanteon-text-secondary mt-0.5">{notif.message}</p>
                            <p className="text-xs text-quanteon-text-secondary mt-1">{notif.time}</p>
                          </div>
                        </div>
                      </button>
                    ))}
                  </div>
                  <div className="p-3 border-t border-quanteon-border">
                    <button className="w-full py-2 px-3 text-sm text-center text-quanteon-primary hover:bg-quanteon-primary/10 rounded transition-colors">
                      View all notifications
                    </button>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </div>

          {/* Quick Actions */}
          <div className="hidden lg:flex items-center gap-1 p-1 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg">
            <button className="p-2 rounded transition-colors text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary" aria-label="Download results">
              <Download className="w-5 h-5" />
            </button>
            <button className="p-2 rounded transition-colors text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary" aria-label="Upload data">
              <Upload className="w-5 h-5" />
            </button>
            <button className="p-2 rounded transition-colors text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary" aria-label="Share experiment">
              <Share2 className="w-5 h-5" />
            </button>
            <button className="p-2 rounded transition-colors text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary" aria-label="Settings">
              <Settings className="w-5 h-5" />
            </button>
            <button className="p-2 rounded transition-colors text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary" aria-label="Help">
              <HelpCircle className="w-5 h-5" />
            </button>
          </div>
        </div>
      </header>
    </>
  );
}

export default TopNav;