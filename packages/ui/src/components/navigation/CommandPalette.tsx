import { useState, useEffect, useRef, useCallback, useMemo } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  Search,
  X,
  Zap,
  BarChart3,
  Layers,
  Activity,
  History,
  BookOpen,
  Settings,
  Plus,
  Download,
  Upload,
  Share2,
  HelpCircle,
  Keyboard,
  Moon,
  Sun,
  Globe,
  Play,
  Pause,
  Square,
  SkipForward,
  ChevronRight,
  FileText,
  Database,
  Wand2,
  Home,
  GitCompare,
} from 'lucide-react';
import { clsx } from 'clsx';
import type { ViewMode, SimulationStatus } from '@quanteon/core';

interface CommandItem {
  id: string;
  label: string;
  description?: string;
  icon?: React.ReactNode;
  shortcut?: string;
  category: string;
  action: () => void;
  keywords?: string[];
  disabled?: boolean;
}

interface CommandPaletteProps {
  /** Whether palette is open */
  isOpen?: boolean;
  /** Close callback */
  onClose: () => void;
  /** Current active view */
  activeView: ViewMode;
  /** Workspace name */
  workspaceName?: string;
  /** Experiment name */
  experimentName?: string;
  /** Simulation status */
  simulationStatus?: SimulationStatus;
  /** Simulation control callback */
  onSimulationControl?: (action: 'run' | 'pause' | 'stop' | 'step') => void;
  /** Theme change callback */
  onThemeChange?: (theme: 'dark' | 'light' | 'system') => void;
  /** Current theme */
  theme?: 'dark' | 'light' | 'system';
  /** View change callback */
  onViewChange?: (view: ViewMode) => void;
}

const STORAGE_KEY = 'quanteon-command-palette';

export function CommandPalette({
  isOpen = true,
  onClose,
  activeView,
  workspaceName = 'Default Workspace',
  experimentName = 'Untitled Experiment',
  simulationStatus,
  onSimulationControl,
  onThemeChange,
  theme = 'dark',
  onViewChange,
}: CommandPaletteProps) {
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [recentCommands, setRecentCommands] = useState<string[]>(() => {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      try {
        return JSON.parse(saved);
      } catch {
        return [];
      }
    }
    return [];
  });
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  // Focus input on open
  useEffect(() => {
    if (isOpen && inputRef.current) {
      inputRef.current.focus();
    }
  }, [isOpen]);

  // Handle keyboard navigation
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (!isOpen) return;

      const filteredItems = getFilteredItems();
      const maxIndex = filteredItems.length - 1;

      switch (e.key) {
        case 'Escape':
          e.preventDefault();
          onClose();
          break;
        case 'ArrowDown':
          e.preventDefault();
          setSelectedIndex((prev) => Math.min(prev + 1, maxIndex));
          break;
        case 'ArrowUp':
          e.preventDefault();
          setSelectedIndex((prev) => Math.max(prev - 1, 0));
          break;
        case 'Enter':
          e.preventDefault();
          if (filteredItems[selectedIndex]) {
            executeCommand(filteredItems[selectedIndex]);
          }
          break;
        case 'Tab':
          e.preventDefault();
          setSelectedIndex((prev) => (prev + 1) % (maxIndex + 1));
          break;
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isOpen, selectedIndex, onClose]);

  // Scroll selected item into view
  useEffect(() => {
    if (!isOpen) return;
    const selectedElement = listRef.current?.querySelector('[data-selected="true"]');
    if (selectedElement) {
      selectedElement.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    }
  }, [selectedIndex, isOpen]);

  // Build command items
  const commandItems = useMemo((): CommandItem[] => {
    const items: CommandItem[] = [];

    // Navigation commands
    const views: Array<{ id: ViewMode; label: string; icon: React.ReactNode; shortcut: string; desc: string }> = [
      { id: 'overview', label: 'Overview', icon: <Home className="w-5 h-5" />, shortcut: '⌘1', desc: 'Go to overview dashboard' },
      { id: 'studio', label: 'Studio', icon: <Zap className="w-5 h-5" />, shortcut: '⌘2', desc: 'Build simulation models' },
      { id: 'distributions', label: 'Distributions', icon: <BarChart3 className="w-5 h-5" />, shortcut: '⌘3', desc: 'Explore probability distributions' },
      { id: 'lab', label: 'Lab', icon: <Layers className="w-5 h-5" />, shortcut: '⌘4', desc: 'Run experiments and analyze' },
      { id: 'risk', label: 'Risk Analysis', icon: <Activity className="w-5 h-5" />, shortcut: '⌘5', desc: 'Value at Risk and tail analysis' },
      { id: 'sensitivity', label: 'Sensitivity', icon: <GitCompare className="w-5 h-5" />, shortcut: '⌘6', desc: 'Sensitivity and tornado charts' },
      { id: 'history', label: 'History', icon: <History className="w-5 h-5" />, shortcut: '⌘7', desc: 'View simulation history' },
      { id: 'docs', label: 'Documentation', icon: <BookOpen className="w-5 h-5" />, shortcut: '⌘8', desc: 'Read documentation' },
      { id: 'settings', label: 'Settings', icon: <Settings className="w-5 h-5" />, shortcut: '⌘,', desc: 'Application settings' },
    ];

    views.forEach((view) => {
      items.push({
        id: `nav-${view.id}`,
        label: view.label,
        description: view.desc,
        icon: view.icon,
        shortcut: view.shortcut,
        category: 'Navigation',
        keywords: [view.label.toLowerCase(), 'go to', 'open', 'switch'],
        action: () => {
          onViewChange?.(view.id);
          onClose();
        },
        disabled: activeView === view.id,
      });
    });

    // Simulation commands
    const simState = simulationStatus?.state ?? 'idle';
    if (simState !== 'running') {
      items.push({
        id: 'sim-run',
        label: 'Run Simulation',
        description: 'Start Monte Carlo simulation',
        icon: <Play className="w-5 h-5" />,
        shortcut: '⌘R',
        category: 'Simulation',
        keywords: ['run', 'start', 'execute', 'simulate'],
        action: () => {
          onSimulationControl?.('run');
          onClose();
        },
      });
    }

    if (simState === 'running') {
      items.push({
        id: 'sim-pause',
        label: 'Pause Simulation',
        description: 'Pause running simulation',
        icon: <Pause className="w-5 h-5" />,
        shortcut: '⌘P',
        category: 'Simulation',
        keywords: ['pause', 'halt'],
        action: () => {
          onSimulationControl?.('pause');
          onClose();
        },
      });
    }

    if (simState !== 'idle' && simState !== 'completed') {
      items.push({
        id: 'sim-stop',
        label: 'Stop Simulation',
        description: 'Stop current simulation',
        icon: <Square className="w-5 h-5" />,
        shortcut: '⌘.',
        category: 'Simulation',
        keywords: ['stop', 'cancel', 'abort'],
        action: () => {
          onSimulationControl?.('stop');
          onClose();
        },
      });
    }

    items.push({
      id: 'sim-step',
      label: 'Step Simulation',
      description: 'Execute single iteration',
      icon: <SkipForward className="w-5 h-5" />,
      shortcut: '⌘→',
      category: 'Simulation',
      keywords: ['step', 'single', 'iterate'],
      action: () => {
        onSimulationControl?.('step');
        onClose();
      },
      disabled: simState === 'running',
    });

    // Experiment commands
    items.push(
      {
        id: 'exp-new',
        label: 'New Experiment',
        description: 'Create a new experiment',
        icon: <Plus className="w-5 h-5" />,
        shortcut: '⌘N',
        category: 'Experiment',
        keywords: ['new', 'create', 'add'],
        action: () => {
          // TODO: Open new experiment dialog
          onClose();
        },
      },
      {
        id: 'exp-import',
        label: 'Import Experiment',
        description: 'Import from file',
        icon: <Upload className="w-5 h-5" />,
        shortcut: '⌘I',
        category: 'Experiment',
        keywords: ['import', 'load', 'open'],
        action: () => {
          // TODO: Open import dialog
          onClose();
        },
      },
      {
        id: 'exp-export',
        label: 'Export Results',
        description: 'Download simulation results',
        icon: <Download className="w-5 h-5" />,
        shortcut: '⌘E',
        category: 'Experiment',
        keywords: ['export', 'download', 'save'],
        action: () => {
          // TODO: Open export dialog
          onClose();
        },
      },
      {
        id: 'exp-share',
        label: 'Share Experiment',
        description: 'Generate shareable link',
        icon: <Share2 className="w-5 h-5" />,
        category: 'Experiment',
        keywords: ['share', 'link', 'collaborate'],
        action: () => {
          // TODO: Open share dialog
          onClose();
        },
      }
    );

    // Data commands
    items.push(
      {
        id: 'data-import',
        label: 'Import Data',
        description: 'Load CSV, JSON, or Parquet data',
        icon: <Database className="w-5 h-5" />,
        category: 'Data',
        keywords: ['import', 'data', 'csv', 'json', 'load'],
        action: () => {
          // TODO: Open import dialog
          onClose();
        },
      },
      {
        id: 'data-distributions',
        label: 'Browse Distributions',
        description: 'Explore available probability distributions',
        icon: <FileText className="w-5 h-5" />,
        category: 'Data',
        keywords: ['distribution', 'probability', 'browse'],
        action: () => {
          onViewChange?.('distributions');
          onClose();
        },
      }
    );

    // View/Display commands
    items.push(
      {
        id: 'theme-dark',
        label: 'Dark Theme',
        description: 'Switch to dark mode',
        icon: <Moon className="w-5 h-5" />,
        category: 'View',
        keywords: ['dark', 'theme', 'mode'],
        action: () => {
          onThemeChange?.('dark');
          onClose();
        },
        disabled: theme === 'dark',
      },
      {
        id: 'theme-light',
        label: 'Light Theme',
        description: 'Switch to light mode',
        icon: <Sun className="w-5 h-5" />,
        category: 'View',
        keywords: ['light', 'theme', 'mode'],
        action: () => {
          onThemeChange?.('light');
          onClose();
        },
        disabled: theme === 'light',
      },
      {
        id: 'theme-system',
        label: 'System Theme',
        description: 'Follow system preference',
        icon: <Globe className="w-5 h-5" />,
        category: 'View',
        keywords: ['system', 'auto', 'theme'],
        action: () => {
          onThemeChange?.('system');
          onClose();
        },
        disabled: theme === 'system',
      },
      {
        id: 'toggle-sidebar',
        label: 'Toggle Sidebar',
        description: 'Show/hide navigation sidebar',
        icon: <Wand2 className="w-5 h-5" />,
        shortcut: '⌘B',
        category: 'View',
        keywords: ['sidebar', 'navigation', 'toggle', 'hide', 'show'],
        action: () => {
          // Dispatch custom event for sidebar toggle
          window.dispatchEvent(new CustomEvent('toggle-sidebar'));
          onClose();
        },
      }
    );

    // Help commands
    items.push(
      {
        id: 'help-docs',
        label: 'Documentation',
        description: 'Open documentation',
        icon: <BookOpen className="w-5 h-5" />,
        shortcut: 'F1',
        category: 'Help',
        keywords: ['help', 'docs', 'documentation', 'guide'],
        action: () => {
          onViewChange?.('docs');
          onClose();
        },
      },
      {
        id: 'help-shortcuts',
        label: 'Keyboard Shortcuts',
        description: 'View all keyboard shortcuts',
        icon: <Keyboard className="w-5 h-5" />,
        shortcut: '⌘/',
        category: 'Help',
        keywords: ['shortcut', 'keys', 'keyboard', 'hotkey'],
        action: () => {
          // TODO: Show shortcuts modal
          onClose();
        },
      },
      {
        id: 'help-report',
        label: 'Report Issue',
        description: 'Report a bug or request feature',
        icon: <HelpCircle className="w-5 h-5" />,
        category: 'Help',
        keywords: ['bug', 'issue', 'report', 'feedback'],
        action: () => {
          window.open('https://github.com/quanteon/issues', '_blank');
          onClose();
        },
      }
    );

    return items;
  }, [activeView, simulationStatus, theme, onViewChange, onSimulationControl, onThemeChange]);

  // Filter items based on query
  const getFilteredItems = useCallback(() => {
    if (!query.trim()) {
      // Show recent commands first, then all commands grouped by category
      const recent = commandItems.filter((item) => recentCommands.includes(item.id));
      const others = commandItems.filter((item) => !recentCommands.includes(item.id));
      return [...recent, ...others];
    }

    const lowerQuery = query.toLowerCase();
    return commandItems.filter((item) => {
      const searchText = [
        item.label,
        item.description || '',
        item.category,
        ...(item.keywords || []),
      ].join(' ').toLowerCase();

      return searchText.includes(lowerQuery);
    });
  }, [query, commandItems, recentCommands]);

  const filteredItems = getFilteredItems();

  // Group items by category
  const groupedItems = useMemo(() => {
    const groups: Record<string, CommandItem[]> = {};
    filteredItems.forEach((item) => {
      if (!groups[item.category]) {
        groups[item.category] = [];
      }
      groups[item.category].push(item);
    });
    return groups;
  }, [filteredItems]);

  const executeCommand = (item: CommandItem) => {
    // Add to recent commands
    setRecentCommands((prev) => {
      const filtered = prev.filter((id) => id !== item.id);
      const updated = [item.id, ...filtered].slice(0, 10);
      localStorage.setItem(STORAGE_KEY, JSON.stringify(updated));
      return updated;
    });

    item.action();
  };

  const handleItemClick = (item: CommandItem) => {
    if (item.disabled) return;
    executeCommand(item);
  };

  const handleInputChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    setQuery(e.target.value);
    setSelectedIndex(0);
  };

  const handleInputKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      const items = getFilteredItems();
      if (items[selectedIndex]) {
        executeCommand(items[selectedIndex]);
      }
    }
  };

  if (!isOpen) return null;

  return (
    <AnimatePresence>
      <motion.div
        key="command-palette"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: 0.15 }}
        className="fixed inset-0 z-50 flex items-start justify-center pt-20 px-4"
        onClick={onClose}
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
      >
        {/* Backdrop */}
        <motion.div
          className="absolute inset-0 bg-black/65 backdrop-blur-md"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onClick={onClose}
        />

        {/* Floating Glass Palette */}
        <motion.div
          className="relative w-full max-w-2xl glass-modal rounded-2xl overflow-hidden"
          initial={{ opacity: 0, scale: 0.95, y: -20 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          exit={{ opacity: 0, scale: 0.95, y: -20 }}
          transition={{ duration: 0.2, ease: 'easeOut' }}
          onClick={(e) => e.stopPropagation()}
        >
          <div className="pointer-events-none absolute inset-x-0 top-0 h-[1px] bg-gradient-to-r from-transparent via-quanteon-primary/70 to-transparent" />
          {/* Input */}
          <div className="p-4 border-b border-quanteon-border/60 bg-quanteon-bg-secondary/40">
            <div className="relative">
              <Search className="absolute left-4 top-1/2 -translate-y-1/2 w-5 h-5 text-quanteon-text-secondary" aria-hidden="true" />
              <input
                ref={inputRef}
                type="text"
                value={query}
                onChange={handleInputChange}
                onKeyDown={handleInputKeyDown}
                placeholder="Type a command or search..."
                className="w-full pl-12 pr-12 py-3 bg-quanteon-bg border border-quanteon-border rounded-lg text-quanteon-text-primary placeholder-quanteon-text-secondary focus:outline-none focus:ring-2 focus:ring-quanteon-primary focus:border-transparent text-base"
                aria-label="Command palette search"
                autoComplete="off"
                spellCheck={false}
              />
              {query && (
                <motion.button
                  whileHover={{ scale: 1.1 }}
                  whileTap={{ scale: 0.9 }}
                  onClick={() => setQuery('')}
                  className="absolute right-4 top-1/2 -translate-y-1/2 p-1 text-quanteon-text-secondary hover:text-quanteon-text-primary transition-colors"
                  aria-label="Clear search"
                >
                  <X className="w-5 h-5" />
                </motion.button>
              )}
            </div>
            <div className="flex items-center justify-between mt-2 text-xs text-quanteon-text-secondary">
              <kbd className="px-2 py-0.5 bg-quanteon-bg border border-quanteon-border rounded font-mono">⌘K</kbd>
              <kbd className="px-2 py-0.5 bg-quanteon-bg border border-quanteon-border rounded font-mono">Esc</kbd>
              <span>to close</span>
            </div>
          </div>

          {/* Results */}
          <div
            ref={listRef}
            className="max-h-[50vh] overflow-y-auto scrollbar-hide p-2"
            role="listbox"
            aria-label="Commands"
          >
            {Object.entries(groupedItems).length === 0 ? (
              <div className="px-4 py-8 text-center text-quanteon-text-secondary">
                <Search className="w-10 h-10 mx-auto mb-3 text-quanteon-border" />
                <p>No commands found</p>
                <p className="text-sm mt-1">Try a different search term</p>
              </div>
            ) : (
              Object.entries(groupedItems).map(([category, items], groupIndex) => (
                <div key={category} className={clsx(groupIndex > 0 && 'mt-4')}>
                  <div className="px-3 py-1.5 text-xs font-medium uppercase tracking-wider text-quanteon-text-secondary">
                    {category}
                  </div>
                  <div className="space-y-1" role="group" aria-label={`${category} commands`}>
                    {items.map((item, itemIndex) => {
                      const globalIndex = filteredItems.indexOf(item);
                      const isSelected = globalIndex === selectedIndex;

                      return (
                        <motion.button
                          key={item.id}
                          whileHover={{ backgroundColor: 'var(--color-quanteon-border)' }}
                          whileTap={{ scale: 0.98 }}
                          onClick={() => handleItemClick(item)}
                          disabled={item.disabled}
                          className={clsx(
                            'w-full flex items-center gap-3 px-3 py-2.5 rounded-lg',
                            'transition-colors duration-100',
                            'focus:outline-none focus:ring-2 focus:ring-quanteon-primary focus:ring-offset-2 focus:ring-offset-quanteon-bg-elevated',
                            isSelected
                              ? 'bg-quanteon-primary/10 text-quanteon-primary'
                              : 'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary',
                            item.disabled && 'opacity-40 cursor-not-allowed'
                          )}
                          role="option"
                          aria-selected={isSelected}
                          aria-disabled={item.disabled}
                          data-selected={isSelected}
                          type="button"
                        >
                          <div className="flex-shrink-0 w-5 h-5 flex items-center justify-center" aria-hidden="true">
                            {item.icon}
                          </div>
                          <div className="flex-1 min-w-0 text-left">
                            <p className="font-medium truncate">{item.label}</p>
                            {item.description && (
                              <p className="text-xs text-quanteon-text-secondary truncate">{item.description}</p>
                            )}
                          </div>
                          {item.shortcut && (
                            <kbd className="flex-shrink-0 px-2 py-0.5 text-xs font-mono bg-quanteon-bg-secondary border border-quanteon-border rounded text-quanteon-text-secondary">
                              {item.shortcut}
                            </kbd>
                          )}
                          {isSelected && (
                            <ChevronRight className="flex-shrink-0 w-4 h-4 text-quanteon-primary" aria-hidden="true" />
                          )}
                        </motion.button>
                      );
                    })}
                  </div>
                </div>
              ))
            )}
          </div>

          {/* Footer - Context hints */}
          <div className="border-t border-quanteon-border p-3 bg-quanteon-bg-secondary/30">
            <div className="flex flex-wrap items-center gap-3 text-xs text-quanteon-text-secondary">
              <span>Workspace:</span>
              <span className="font-mono text-quanteon-text-primary bg-quanteon-bg px-1.5 py-0.5 rounded">{workspaceName}</span>
              <span className="mx-1 text-quanteon-border">/</span>
              <span>Experiment:</span>
              <span className="font-mono text-quanteon-text-primary bg-quanteon-bg px-1.5 py-0.5 rounded">{experimentName}</span>
              {simulationStatus && (
                <>
                  <span className="mx-1 text-quanteon-border">|</span>
                  <span>Status:</span>
                  <span className={clsx(
                    'font-mono px-1.5 py-0.5 rounded',
                    simulationStatus.state === 'running' && 'text-quanteon-primary bg-quanteon-primary/10',
                    simulationStatus.state === 'paused' && 'text-quanteon-warning bg-quanteon-warning/10',
                    simulationStatus.state === 'completed' && 'text-quanteon-secondary bg-quanteon-secondary/10',
                    simulationStatus.state === 'error' && 'text-quanteon-error bg-quanteon-error/10',
                    simulationStatus.state === 'idle' && 'text-quanteon-text-secondary bg-quanteon-bg',
                  )}>
                    {simulationStatus.state}
                  </span>
                </>
              )}
            </div>
          </div>
        </motion.div>
      </motion.div>
    </AnimatePresence>
  );
}

export default CommandPalette;