import React from 'react';
import {
  Play,
  Pause,
  RotateCcw,
  Square,
  Search,
  BookOpen,
  FolderGit2,
  ChevronDown,
  CheckCircle2,
  AlertCircle,
  Menu,
} from 'lucide-react';
import { clsx } from 'clsx';
import { ThemeSwitcher } from '../ui/ThemeSwitcher';
import type { ViewMode, SimulationStatus } from '@quanteon/core';

interface TopNavbarProps {
  workspaceName: string;
  experimentName: string;
  simulationStatus: SimulationStatus;
  activeView: ViewMode;
  onViewChange: (view: ViewMode) => void;
  onRunSimulation: () => void;
  onPauseSimulation: () => void;
  onResumeSimulation: () => void;
  onCancelSimulation: () => void;
  onResetSimulation: () => void;
  onOpenSearch?: () => void;
  onToggleMobileMenu?: () => void;
}

export const TopNavbar: React.FC<TopNavbarProps> = ({
  workspaceName,
  experimentName,
  simulationStatus,
  activeView,
  onViewChange,
  onRunSimulation,
  onPauseSimulation,
  onResumeSimulation,
  onCancelSimulation,
  onResetSimulation,
  onOpenSearch,
  onToggleMobileMenu,
}) => {
  const isRunning = simulationStatus.state === 'running';
  const isPaused = simulationStatus.state === 'paused';
  const isCompleted = simulationStatus.state === 'completed';
  const isError = simulationStatus.state === 'error';

  return (
    <header className="sticky top-0 z-30 flex h-14 sm:h-16 w-full items-center justify-between gap-2 border-b border-quanteon-border/70 glass-panel px-3 sm:px-5">
      {/* Left: Mobile Menu + Workspace & Active Experiment */}
      <div className="flex items-center gap-2 sm:gap-3 min-w-0">
        {onToggleMobileMenu && (
          <button
            type="button"
            onClick={onToggleMobileMenu}
            aria-label="Open navigation menu"
            className="flex lg:hidden h-9 w-9 items-center justify-center rounded-xl border border-quanteon-border/70 bg-quanteon-bg-elevated/60 text-quanteon-text-secondary hover:text-quanteon-primary hover:border-quanteon-primary/50 transition-all"
          >
            <Menu className="h-4 w-4" />
          </button>
        )}

        <div className="hidden sm:flex items-center gap-2 rounded-xl bg-quanteon-bg-elevated/70 px-2.5 py-1.5 border border-quanteon-border/70 text-xs text-quanteon-text-secondary">
          <FolderGit2 className="h-3.5 w-3.5 text-quanteon-primary" />
          <span className="font-medium text-quanteon-text-primary">{workspaceName}</span>
          <ChevronDown className="h-3 w-3 text-quanteon-text-secondary opacity-60" />
        </div>

        <span className="hidden sm:inline text-quanteon-border">/</span>

        <div className="flex items-center gap-2 min-w-0">
          <span className="text-xs sm:text-sm font-semibold text-quanteon-text-primary truncate max-w-[140px] sm:max-w-[220px]">
            {experimentName}
          </span>
          <span className="hidden md:inline-flex rounded-md bg-quanteon-primary/15 px-1.5 py-0.5 text-[10px] font-mono text-quanteon-primary border border-quanteon-primary/30">
            v1.0
          </span>
        </div>
      </div>

      {/* Center: Search / Command Bar */}
      <div className="hidden xl:flex items-center">
        <button
          type="button"
          onClick={onOpenSearch}
          className="flex items-center gap-2.5 rounded-xl bg-quanteon-bg-elevated/60 px-3.5 py-1.5 text-xs text-quanteon-text-secondary border border-quanteon-border/70 hover:border-quanteon-primary/50 hover:text-quanteon-text-primary hover:shadow-[0_0_16px_rgba(var(--quanteon-primary-rgb),0.15)] transition-all"
        >
          <Search className="h-3.5 w-3.5 text-quanteon-primary/80" />
          <span>Quick command or model...</span>
          <kbd className="rounded bg-quanteon-bg/80 px-1.5 py-0.5 text-[10px] font-mono text-quanteon-text-secondary border border-quanteon-border/60">
            ⌘K
          </kbd>
        </button>
      </div>

      {/* Right: Theme Switcher, Simulation Controls & Status */}
      <div className="flex items-center gap-1.5 sm:gap-2.5 shrink-0">
        {/* Status Pill */}
        <div
          className={clsx(
            'hidden md:flex items-center gap-2 rounded-full px-3 py-1 text-xs font-medium border transition-colors',
            isRunning && 'bg-quanteon-primary/15 text-quanteon-primary border-quanteon-primary/40 shadow-[0_0_12px_rgba(var(--quanteon-primary-rgb),0.2)]',
            isPaused && 'bg-quanteon-warning/15 text-quanteon-warning border-quanteon-warning/40',
            isCompleted && 'bg-quanteon-secondary/15 text-quanteon-secondary border-quanteon-secondary/40',
            isError && 'bg-quanteon-error/15 text-quanteon-error border-quanteon-error/40',
            simulationStatus.state === 'idle' && 'bg-quanteon-bg-elevated/60 text-quanteon-text-secondary border-quanteon-border/70'
          )}
        >
          {isRunning && <span className="h-2 w-2 rounded-full bg-quanteon-primary animate-ping" />}
          {isPaused && <span className="h-2 w-2 rounded-full bg-quanteon-warning" />}
          {isCompleted && <CheckCircle2 className="h-3.5 w-3.5 text-quanteon-secondary" />}
          {isError && <AlertCircle className="h-3.5 w-3.5 text-quanteon-error" />}
          {simulationStatus.state === 'idle' && <span className="h-2 w-2 rounded-full bg-quanteon-text-secondary/40" />}

          <span className="capitalize">{simulationStatus.state}</span>

          {isRunning && (
            <span className="font-mono text-[11px] opacity-80">
              {simulationStatus.progress}% ({simulationStatus.currentIteration.toLocaleString()})
            </span>
          )}
        </div>

        {/* Multi-Theme Switcher (opens Floating Glass Modal) */}
        <ThemeSwitcher />

        {/* Quick Execution Action Buttons */}
        <div className="flex items-center gap-1.5 border-l border-quanteon-border/60 pl-2 sm:pl-3">
          {!isRunning && !isPaused ? (
            <button
              type="button"
              onClick={onRunSimulation}
              className="flex items-center gap-1.5 rounded-xl bg-quanteon-primary px-2.5 sm:px-3.5 py-1.5 text-xs font-semibold text-quanteon-bg hover:brightness-110 transition-all shadow-[0_0_18px_rgba(var(--quanteon-primary-rgb),0.35)] active:scale-95"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              <span className="hidden sm:inline">Simulate</span>
            </button>
          ) : isPaused ? (
            <button
              type="button"
              onClick={onResumeSimulation}
              className="flex items-center gap-1.5 rounded-xl bg-quanteon-primary px-2.5 sm:px-3.5 py-1.5 text-xs font-semibold text-quanteon-bg hover:brightness-110 transition-all"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              <span className="hidden sm:inline">Resume</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={onPauseSimulation}
              className="flex items-center gap-1.5 rounded-xl bg-quanteon-warning/20 text-quanteon-warning border border-quanteon-warning/40 px-2.5 sm:px-3 py-1.5 text-xs font-semibold hover:bg-quanteon-warning/30 transition-all"
            >
              <Pause className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Pause</span>
            </button>
          )}

          {(isRunning || isPaused) && (
            <button
              type="button"
              onClick={onCancelSimulation}
              title="Stop Simulation"
              className="flex h-8 w-8 items-center justify-center rounded-xl bg-quanteon-error/20 text-quanteon-error border border-quanteon-error/40 hover:bg-quanteon-error/30 transition-colors"
            >
              <Square className="h-3 w-3 fill-current" />
            </button>
          )}

          {isCompleted && (
            <button
              type="button"
              onClick={onResetSimulation}
              title="Reset Run"
              className="flex h-8 w-8 items-center justify-center rounded-xl text-quanteon-text-secondary hover:bg-quanteon-bg-elevated hover:text-quanteon-text-primary transition-colors border border-quanteon-border/70"
            >
              <RotateCcw className="h-3.5 w-3.5" />
            </button>
          )}

          {/* Docs Shortcut */}
          <button
            type="button"
            onClick={() => onViewChange('docs')}
            title="Scientific Documentation"
            className="hidden sm:flex h-8 w-8 items-center justify-center rounded-xl text-quanteon-text-secondary hover:bg-quanteon-bg-elevated hover:text-quanteon-primary transition-colors border border-quanteon-border/70"
          >
            <BookOpen className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
};
