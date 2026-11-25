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
  Activity,
  CheckCircle2,
  AlertCircle,
  HelpCircle,
  Sliders,
} from 'lucide-react';
import { clsx } from 'clsx';
import type { ViewMode, SimulationStatus } from '../../types';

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
}) => {
  const isRunning = simulationStatus.state === 'running';
  const isPaused = simulationStatus.state === 'paused';
  const isCompleted = simulationStatus.state === 'completed';
  const isError = simulationStatus.state === 'error';

  return (
    <header className="sticky top-0 z-30 flex h-14 w-full items-center justify-between border-b border-quanteon-border bg-quanteon-bg/95 px-4 backdrop-blur-md">
      {/* Left: Workspace & Active Experiment */}
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2 rounded-lg bg-quanteon-bg-elevated px-2.5 py-1.5 border border-quanteon-border text-xs text-quanteon-text-secondary">
          <FolderGit2 className="h-3.5 w-3.5 text-quanteon-primary" />
          <span className="font-medium text-quanteon-text-primary">{workspaceName}</span>
          <ChevronDown className="h-3 w-3 text-quanteon-text-secondary opacity-60" />
        </div>

        <span className="text-quanteon-border">/</span>

        <div className="flex items-center gap-2">
          <span className="text-sm font-semibold text-quanteon-text-primary truncate max-w-[240px]">
            {experimentName}
          </span>
          <span className="rounded bg-quanteon-primary/10 px-1.5 py-0.5 text-[10px] font-mono text-quanteon-primary border border-quanteon-primary/20">
            v1.0
          </span>
        </div>
      </div>

      {/* Center: Search / Command Bar */}
      <div className="hidden md:flex items-center">
        <button
          type="button"
          onClick={onOpenSearch}
          className="flex items-center gap-2 rounded-lg bg-quanteon-bg-elevated px-3 py-1.5 text-xs text-quanteon-text-secondary border border-quanteon-border hover:border-quanteon-primary/40 hover:text-quanteon-text-primary transition-colors"
        >
          <Search className="h-3.5 w-3.5" />
          <span>Quick command or model...</span>
          <kbd className="rounded bg-quanteon-bg px-1.5 py-0.5 text-[10px] text-quanteon-text-secondary border border-quanteon-border/60">
            ⌘K
          </kbd>
        </button>
      </div>

      {/* Right: Simulation Controls & Status */}
      <div className="flex items-center gap-3">
        {/* Status Pill */}
        <div
          className={clsx(
            'flex items-center gap-2 rounded-full px-3 py-1 text-xs font-medium border transition-colors',
            isRunning && 'bg-quanteon-primary/10 text-quanteon-primary border-quanteon-primary/30',
            isPaused && 'bg-quanteon-warning/10 text-quanteon-warning border-quanteon-warning/30',
            isCompleted && 'bg-quanteon-secondary/10 text-quanteon-secondary border-quanteon-secondary/30',
            isError && 'bg-quanteon-error/10 text-quanteon-error border-quanteon-error/30',
            simulationStatus.state === 'idle' && 'bg-quanteon-bg-elevated text-quanteon-text-secondary border-quanteon-border'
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

        {/* Quick Execution Action Buttons */}
        <div className="flex items-center gap-1.5 border-l border-quanteon-border pl-3">
          {!isRunning && !isPaused ? (
            <button
              type="button"
              onClick={onRunSimulation}
              className="flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-3 py-1.5 text-xs font-semibold text-quanteon-bg hover:bg-quanteon-primary/90 transition-all shadow-sm active:scale-95"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              <span>Simulate</span>
            </button>
          ) : isPaused ? (
            <button
              type="button"
              onClick={onResumeSimulation}
              className="flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-3 py-1.5 text-xs font-semibold text-quanteon-bg hover:bg-quanteon-primary/90 transition-all"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              <span>Resume</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={onPauseSimulation}
              className="flex items-center gap-1.5 rounded-lg bg-quanteon-warning/20 text-quanteon-warning border border-quanteon-warning/40 px-3 py-1.5 text-xs font-semibold hover:bg-quanteon-warning/30 transition-all"
            >
              <Pause className="h-3.5 w-3.5" />
              <span>Pause</span>
            </button>
          )}

          {(isRunning || isPaused) && (
            <button
              type="button"
              onClick={onCancelSimulation}
              title="Stop Simulation"
              className="flex h-7 w-7 items-center justify-center rounded-lg bg-quanteon-error/20 text-quanteon-error border border-quanteon-error/40 hover:bg-quanteon-error/30 transition-colors"
            >
              <Square className="h-3 w-3 fill-current" />
            </button>
          )}

          {isCompleted && (
            <button
              type="button"
              onClick={onResetSimulation}
              title="Reset Run"
              className="flex h-7 w-7 items-center justify-center rounded-lg text-quanteon-text-secondary hover:bg-quanteon-bg-elevated hover:text-quanteon-text-primary transition-colors border border-quanteon-border"
            >
              <RotateCcw className="h-3.5 w-3.5" />
            </button>
          )}

          {/* Docs Shortcut */}
          <button
            type="button"
            onClick={() => onViewChange('docs')}
            title="Scientific Documentation"
            className="flex h-7 w-7 items-center justify-center rounded-lg text-quanteon-text-secondary hover:bg-quanteon-bg-elevated hover:text-quanteon-text-primary transition-colors border border-quanteon-border ml-1"
          >
            <BookOpen className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
};
