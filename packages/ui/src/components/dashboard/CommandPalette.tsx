import React, { useState, useEffect, useRef, useMemo } from "react";
import { cn } from "@/utils/cn";
import {
  Search,
  X,
  Zap,
  Database,
  Layers,
  BookOpen,
  BarChart3,
  GitCompare,
  Settings,
  HelpCircle,
  Keyboard,
  ChevronRight,
  AlertTriangle,
  PauseCircle,
  PlayCircle,
  XCircle,
  RotateCcw,
  FileText,
  Sliders,
} from "lucide-react";
import { useNavigationStore, useCommandPaletteOpen } from "@/store/navigation";
import { useSimulation } from "@/store/SimulationContext";
import type { StoredExperiment } from "@quanteon/core";

export interface CommandItem {
  id: string;
  title: string;
  description: string;
  icon?: React.ComponentType<{ className?: string }>;
  keywords?: string[];
  section: string;
  action: () => void;
  shortcut?: string;
  disabled?: boolean;
}

interface CommandPaletteProps {
  items?: CommandItem[];
  onClose?: () => void;
}

const DEFAULT_SHORTCUTS = [
  { keys: ["⌘", "K"], description: "Open Command Palette" },
  { keys: ["⌘", "B"], description: "Toggle Sidebar" },
  { keys: ["⌘", "1-8"], description: "Switch Views" },
  { keys: ["⌘", "Enter"], description: "Run Simulation" },
  { keys: ["⌘", "Space"], description: "Pause/Resume" },
  { keys: ["Esc"], description: "Cancel / Close" },
  { keys: ["⌘", "Shift", "R"], description: "Reset Simulation" },
];

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  items: customItems = [],
  onClose,
}) => {
  const isOpen = useCommandPaletteOpen();
  const setIsOpen = useNavigationStore((s) => s.setCommandPaletteOpen);
  const setActiveView = useNavigationStore((s) => s.setView);
  const {
    savedExperiments,
    loadExperiment,
    status,
    runSimulation,
    pauseSimulation,
    resumeSimulation,
    cancelSimulation,
    resetSimulation,
    model,
    saveCurrentExperiment,
  } = useSimulation();

  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  const isRunning = status.state === "running";
  const isPaused = status.state === "paused";

  // Build all command items
  const allItems = useMemo((): CommandItem[] => {
    const items: CommandItem[] = [
      // Navigation
      {
        id: "nav-overview",
        title: "Overview Dashboard",
        description: "Home dashboard with metrics and activity",
        icon: BarChart3,
        section: "Navigation",
        keywords: ["home", "dashboard", "overview", "metrics"],
        action: () => {
          setActiveView("overview");
          setIsOpen(false);
        },
        shortcut: "⌘1",
      },
      {
        id: "nav-studio",
        title: "Simulation Studio",
        description: "Build and run Monte Carlo models",
        icon: Zap,
        section: "Navigation",
        keywords: ["studio", "simulation", "build", "model"],
        action: () => {
          setActiveView("studio");
          setIsOpen(false);
        },
        shortcut: "⌘2",
      },
      {
        id: "nav-distributions",
        title: "Distribution Explorer",
        description: "Interactive probability distributions",
        icon: Layers,
        section: "Navigation",
        keywords: ["distributions", "probability", "pdf", "cdf"],
        action: () => {
          setActiveView("distributions");
          setIsOpen(false);
        },
        shortcut: "⌘3",
      },
      {
        id: "nav-lab",
        title: "Probability Lab",
        description: "Configure distributions and parameters",
        icon: Sliders,
        section: "Navigation",
        keywords: ["lab", "parameters", "variables"],
        action: () => {
          setActiveView("lab");
          setIsOpen(false);
        },
        shortcut: "⌘4",
      },
      {
        id: "nav-risk",
        title: "Risk Analysis",
        description: "VaR, CVaR, tail risk metrics",
        icon: AlertTriangle,
        section: "Navigation",
        keywords: ["risk", "var", "cvar", "tail"],
        action: () => {
          setActiveView("risk");
          setIsOpen(false);
        },
        shortcut: "⌘5",
      },
      {
        id: "nav-sensitivity",
        title: "Sensitivity Analysis",
        description: "Sobol indices, parameter importance",
        icon: BarChart3,
        section: "Navigation",
        keywords: ["sensitivity", "sobol", "analysis"],
        action: () => {
          setActiveView("sensitivity");
          setIsOpen(false);
        },
        shortcut: "⌘6",
      },
      {
        id: "nav-history",
        title: "Experiment History",
        description: "Saved models, comparison, export",
        icon: Database,
        section: "Navigation",
        keywords: ["history", "experiments", "saved", "compare"],
        action: () => {
          setActiveView("history");
          setIsOpen(false);
        },
        shortcut: "⌘7",
      },
      {
        id: "nav-settings",
        title: "Settings",
        description: "Preferences and defaults",
        icon: Settings,
        section: "Navigation",
        keywords: ["settings", "preferences", "config"],
        action: () => {
          setActiveView("settings");
          setIsOpen(false);
        },
        shortcut: "⌘8",
      },

      // Actions
      {
        id: "action-run",
        title: "Run Simulation",
        description: "Execute Monte Carlo simulation",
        icon: Zap,
        section: "Actions",
        keywords: ["run", "execute", "simulate", "start"],
        action: () => {
          if (!isRunning && !isPaused) runSimulation();
          setIsOpen(false);
        },
        shortcut: "⌘Enter",
        disabled: isRunning || isPaused,
      },
      {
        id: "action-pause",
        title: isRunning ? "Pause Simulation" : "Resume Simulation",
        description: isRunning
          ? "Pause the running simulation"
          : "Resume paused simulation",
        icon: isRunning ? PauseCircle : PlayCircle,
        section: "Actions",
        keywords: ["pause", "resume", "stop"],
        action: () => {
          if (isRunning) pauseSimulation();
          else if (isPaused) resumeSimulation();
          setIsOpen(false);
        },
        shortcut: "⌘Space",
        disabled: !isRunning && !isPaused,
      },
      {
        id: "action-cancel",
        title: "Cancel Simulation",
        description: "Cancel the running simulation",
        icon: XCircle,
        section: "Actions",
        keywords: ["cancel", "abort", "stop"],
        action: () => {
          cancelSimulation();
          setIsOpen(false);
        },
        shortcut: "Esc",
        disabled: !isRunning && !isPaused,
      },
      {
        id: "action-reset",
        title: "Reset Simulation",
        description: "Clear results and reset to initial state",
        icon: RotateCcw,
        section: "Actions",
        keywords: ["reset", "clear", "restart"],
        action: () => {
          resetSimulation();
          setIsOpen(false);
        },
        shortcut: "⌘ShiftR",
      },
      {
        id: "action-save",
        title: "Save Current Experiment",
        description: "Save model configuration and results",
        icon: Database,
        section: "Actions",
        keywords: ["save", "store", "experiment"],
        action: () => {
          saveCurrentExperiment();
          setIsOpen(false);
        },
        shortcut: "⌘S",
      },

      // Experiment loading
      ...savedExperiments.slice(0, 10).map((exp, idx) => ({
        id: `exp-${exp.id}`,
        title: exp.model.name,
        description: `${exp.model.variables.length} variables · ${exp.results ? "Computed" : "Ready"}`,
        icon: FileText,
        section: "Recent Experiments",
        keywords: [exp.model.name, ...exp.model.variables.map((v) => v.symbol)],
        action: () => {
          loadExperiment(exp);
          setActiveView("studio");
          setIsOpen(false);
        },
        shortcut: idx < 9 ? `⌘Shift${idx + 1}` : undefined,
      })),

      // Help
      {
        id: "help-shortcuts",
        title: "Keyboard Shortcuts",
        description: "View all available shortcuts",
        icon: Keyboard,
        section: "Help",
        keywords: ["shortcuts", "keys", "help", "hotkeys"],
        action: () => {
          setIsOpen(false);
          // Could open a help modal
        },
        shortcut: "⌘?",
      },
    ];

    return [...items, ...customItems];
  }, [
    savedExperiments,
    isRunning,
    isPaused,
    setActiveView,
    setIsOpen,
    loadExperiment,
    runSimulation,
    pauseSimulation,
    resumeSimulation,
    cancelSimulation,
    resetSimulation,
    customItems,
  ]);

  // Filter items by query
  const filteredItems = useMemo(() => {
    if (!query.trim()) return allItems;

    const terms = query.toLowerCase().split(" ").filter(Boolean);

    return allItems
      .map((item) => {
        const searchText = [
          item.title,
          item.description,
          item.section,
          ...(item.keywords || []),
        ]
          .join(" ")
          .toLowerCase();

        let score = 0;
        for (const term of terms) {
          if (item.title.toLowerCase().includes(term)) score += 10;
          if (item.section.toLowerCase().includes(term)) score += 5;
          if (item.keywords?.some((k) => k.toLowerCase().includes(term)))
            score += 3;
          if (searchText.includes(term)) score += 1;
        }
        return { item, score };
      })
      .filter((x) => x.score > 0)
      .sort((a, b) => b.score - a.score)
      .map((x) => x.item);
  }, [allItems, query]);

  // Group by section
  const groupedItems = useMemo(() => {
    const groups: Record<string, CommandItem[]> = {};
    for (const item of filteredItems) {
      if (!groups[item.section]) groups[item.section] = [];
      groups[item.section].push(item);
    }
    return groups;
  }, [filteredItems]);

  const flatItems = Object.values(groupedItems).flat();

  // Handle keyboard navigation
  useEffect(() => {
    if (!isOpen) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex((i) => Math.min(i + 1, flatItems.length - 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex((i) => Math.max(i - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        flatItems[selectedIndex]?.action();
      } else if (e.key === "Escape") {
        e.preventDefault();
        setIsOpen(false);
        onClose?.();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, flatItems, selectedIndex, onClose]);

  // Focus input on open
  useEffect(() => {
    if (isOpen) {
      setSelectedIndex(0);
      setQuery("");
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [isOpen]);

  // Scroll selected into view
  useEffect(() => {
    if (!isOpen) return;
    const selectedEl = listRef.current?.querySelector(
      `[data-index="${selectedIndex}"]`,
    );
    selectedEl?.scrollIntoView({ block: "nearest" });
  }, [selectedIndex, isOpen]);

  if (!isOpen) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-20 bg-black/60 backdrop-blur-sm p-4"
      role="dialog"
      aria-modal="true"
      aria-label="Command Palette"
    >
      <div className="w-full max-w-2xl rounded-2xl bg-quanteon-bg-elevated border border-quanteon-border shadow-2xl overflow-hidden flex flex-col animate-in slide-in-from-top-4 duration-200">
        {/* Header */}
        <div className="flex items-center gap-3 px-4 py-3 border-b border-quanteon-border">
          <Search className="h-5 w-5 text-quanteon-text-secondary flex-shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            placeholder="Type a command or search..."
            className="flex-1 bg-transparent text-sm text-quanteon-text-primary focus:outline-none placeholder:text-quanteon-text-secondary/50"
            autoFocus
            aria-label="Command search"
          />
          <kbd className="px-2 py-0.5 rounded text-[10px] font-mono text-quanteon-text-secondary bg-quanteon-bg border border-quanteon-border">
            Esc
          </kbd>
          <button
            type="button"
            onClick={() => {
              setIsOpen(false);
              onClose?.();
            }}
            className="p-1 hover:text-quanteon-error transition-colors flex-shrink-0"
            aria-label="Close"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        {/* Results */}
        <div
          ref={listRef}
          className="flex-1 overflow-y-auto max-h-[60vh] p-2"
          role="listbox"
        >
          {flatItems.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-12 px-4">
              <Search className="h-10 w-10 text-quanteon-text-secondary/40 mb-3" />
              <p className="text-quanteon-text-secondary text-sm">
                No commands match "{query}"
              </p>
            </div>
          ) : (
            <>
              {Object.entries(groupedItems).map(([section, items]) => (
                <div key={section} className="space-y-1">
                  <div className="px-3 py-1.5 text-[10px] font-semibold uppercase tracking-wider text-quanteon-text-secondary/60">
                    {section}
                  </div>
                  {items.map((item, itemIndex) => {
                    const globalIndex = flatItems.indexOf(item);
                    const isSelected = globalIndex === selectedIndex;

                    return (
                      <button
                        key={item.id}
                        type="button"
                        onClick={item.action}
                        disabled={item.disabled}
                        data-index={globalIndex}
                        role="option"
                        aria-selected={isSelected}
                        className={cn(
                          "w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-left transition-colors",
                          "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-quanteon-primary/40 focus-visible:ring-offset-2 focus-visible:ring-offset-quanteon-bg",
                          isSelected
                            ? "bg-quanteon-primary/15 text-quanteon-text-primary"
                            : "text-quanteon-text-secondary hover:bg-quanteon-bg hover:text-quanteon-text-primary",
                          item.disabled && "opacity-40 cursor-not-allowed",
                        )}
                      >
                        {item.icon && (
                          <span
                            className={cn(
                              "flex-shrink-0 w-5 h-5 flex items-center justify-center",
                              isSelected
                                ? "text-quanteon-primary"
                                : "text-quanteon-text-secondary/60",
                            )}
                            aria-hidden="true"
                          >
                            <item.icon className="h-4 w-4" />
                          </span>
                        )}
                        <div className="flex-1 min-w-0 flex flex-col gap-0.5">
                          <span
                            className={cn(
                              "truncate font-medium text-sm",
                              isSelected
                                ? "text-quanteon-text-primary"
                                : "text-quanteon-text-primary",
                            )}
                          >
                            {item.title}
                          </span>
                          <span
                            className={cn(
                              "truncate text-xs",
                              isSelected
                                ? "text-quanteon-text-secondary/80"
                                : "text-quanteon-text-secondary/60",
                            )}
                          >
                            {item.description}
                          </span>
                        </div>
                        {item.shortcut && (
                          <kbd
                            className={cn(
                              "flex-shrink-0 px-2 py-0.5 rounded text-[10px] font-mono border",
                              isSelected
                                ? "bg-quanteon-primary/20 text-quanteon-primary border-quanteon-primary/30"
                                : "bg-quanteon-bg text-quanteon-text-secondary/50 border-quanteon-border",
                            )}
                            aria-hidden="true"
                          >
                            {item.shortcut}
                          </kbd>
                        )}
                        {!item.shortcut &&
                          item.section !== "Recent Experiments" && (
                            <ChevronRight
                              className={cn(
                                "flex-shrink-0 h-4 w-4",
                                isSelected
                                  ? "text-quanteon-primary"
                                  : "text-quanteon-text-secondary/40",
                              )}
                              aria-hidden="true"
                            />
                          )}
                      </button>
                    );
                  })}
                </div>
              ))}

              {/* Shortcuts reference at bottom */}
              <div className="pt-4 mt-4 border-t border-quanteon-border">
                <div className="px-3 py-1.5 text-[10px] font-semibold uppercase tracking-wider text-quanteon-text-secondary/60">
                  Global Shortcuts
                </div>
                <div className="px-3 grid grid-cols-2 sm:grid-cols-3 gap-2 pb-2">
                  {DEFAULT_SHORTCUTS.map((sc, i) => (
                    <div
                      key={i}
                      className="flex items-center justify-between py-1 px-2 rounded text-[11px]"
                    >
                      <kbd className="flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-mono bg-quanteon-bg border border-quanteon-border text-quanteon-text-secondary/60">
                        {sc.keys.map((k, ki) => (
                          <span key={ki}>
                            {k}
                            {ki < sc.keys.length - 1 && (
                              <span className="text-quanteon-text-secondary/40">
                                +
                              </span>
                            )}
                          </span>
                        ))}
                      </kbd>
                      <span className="text-quanteon-text-secondary/70 truncate max-w-[140px]">
                        {sc.description}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
};

export default CommandPalette;
