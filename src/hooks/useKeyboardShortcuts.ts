import { useEffect, useCallback } from "react";
import { useNavigationStore } from "@/store/navigation";
import { useSimulation } from "@/store/SimulationContext";

export interface KeyboardShortcut {
  key: string;
  ctrlKey?: boolean;
  metaKey?: boolean;
  shiftKey?: boolean;
  altKey?: boolean;
  description: string;
  action: () => void;
  preventDefault?: boolean;
}

export const useKeyboardShortcuts = (shortcuts: KeyboardShortcut[]) => {
  const handleKeyDown = useCallback(
    (event: KeyboardEvent) => {
      // Don't trigger shortcuts when typing in inputs
      const target = event.target as HTMLElement;
      if (
        target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable
      ) {
        return;
      }

      for (const shortcut of shortcuts) {
        const ctrlOrMeta =
          (shortcut.ctrlKey ?? false) || (shortcut.metaKey ?? false);
        const shiftPressed = shortcut.shiftKey ?? false;
        const altPressed = shortcut.altKey ?? false;

        const keyMatches =
          event.key.toLowerCase() === shortcut.key.toLowerCase();
        const ctrlMatches = ctrlOrMeta
          ? event.ctrlKey || event.metaKey
          : !event.ctrlKey && !event.metaKey;
        const shiftMatches = shiftPressed ? event.shiftKey : !event.shiftKey;
        const altMatches = altPressed ? event.altKey : !event.altKey;

        if (keyMatches && ctrlMatches && shiftMatches && altMatches) {
          if (shortcut.preventDefault !== false) {
            event.preventDefault();
          }
          shortcut.action();
          break;
        }
      }
    },
    [shortcuts],
  );

  useEffect(() => {
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [handleKeyDown]);
};

export const useGlobalShortcuts = () => {
  const { setView: setActiveView, toggleSidebar, setCommandPaletteOpen } =
    useNavigationStore();
  const {
    runSimulation,
    pauseSimulation,
    resumeSimulation,
    cancelSimulation,
    resetSimulation,
    status,
    savedExperiments,
    loadExperiment,
  } = useSimulation();

  const isRunning = status.state === "running";
  const isPaused = status.state === "paused";

  const shortcuts: KeyboardShortcut[] = [
    // Navigation
    {
      key: "k",
      metaKey: true,
      description: "Open Command Palette",
      action: () => setCommandPaletteOpen(true),
    },
    {
      key: "k",
      ctrlKey: true,
      description: "Open Command Palette",
      action: () => setCommandPaletteOpen(true),
    },
    {
      key: "b",
      metaKey: true,
      description: "Toggle Sidebar",
      action: toggleSidebar,
    },
    {
      key: "b",
      ctrlKey: true,
      description: "Toggle Sidebar",
      action: toggleSidebar,
    },

    // View switching (numbers)
    {
      key: "1",
      ctrlKey: true,
      description: "Overview Dashboard",
      action: () => setActiveView("overview"),
    },
    {
      key: "2",
      ctrlKey: true,
      description: "Simulation Studio",
      action: () => setActiveView("studio"),
    },
    {
      key: "3",
      ctrlKey: true,
      description: "Distribution Explorer",
      action: () => setActiveView("distributions"),
    },
    {
      key: "4",
      ctrlKey: true,
      description: "Probability Lab",
      action: () => setActiveView("lab"),
    },
    {
      key: "5",
      ctrlKey: true,
      description: "Risk Analysis",
      action: () => setActiveView("risk"),
    },
    {
      key: "6",
      ctrlKey: true,
      description: "Sensitivity Analysis",
      action: () => setActiveView("sensitivity"),
    },
    {
      key: "7",
      ctrlKey: true,
      description: "Experiment History",
      action: () => setActiveView("history"),
    },
    {
      key: "8",
      ctrlKey: true,
      description: "Settings",
      action: () => setActiveView("settings"),
    },

    // Simulation controls
    {
      key: "Enter",
      metaKey: true,
      description: "Run Simulation",
      action: () => {
        if (!isRunning && !isPaused) runSimulation();
      },
      preventDefault: false,
    },
    {
      key: "Enter",
      ctrlKey: true,
      description: "Run Simulation",
      action: () => {
        if (!isRunning && !isPaused) runSimulation();
      },
      preventDefault: false,
    },
    {
      key: " ",
      metaKey: true,
      description: "Pause/Resume Simulation",
      action: () => {
        if (isRunning) pauseSimulation();
        else if (isPaused) resumeSimulation();
      },
    },
    {
      key: " ",
      ctrlKey: true,
      description: "Pause/Resume Simulation",
      action: () => {
        if (isRunning) pauseSimulation();
        else if (isPaused) resumeSimulation();
      },
    },
    {
      key: "Escape",
      description: "Cancel Simulation / Close Modals",
      action: () => {
        if (isRunning || isPaused) {
          cancelSimulation();
        }
        // Close command palette is handled by the palette itself
      },
    },
    {
      key: "r",
      metaKey: true,
      shiftKey: true,
      description: "Reset Simulation",
      action: resetSimulation,
    },
    {
      key: "r",
      ctrlKey: true,
      shiftKey: true,
      description: "Reset Simulation",
      action: resetSimulation,
    },

    // Quick experiment loading (Cmd/Ctrl + Shift + number)
    {
      key: "1",
      metaKey: true,
      shiftKey: true,
      description: "Load Recent Experiment #1",
      action: () => {
        if (savedExperiments[0]) {
          loadExperiment(savedExperiments[0]);
          setActiveView("studio");
        }
      },
    },
    {
      key: "2",
      metaKey: true,
      shiftKey: true,
      description: "Load Recent Experiment #2",
      action: () => {
        if (savedExperiments[1]) {
          loadExperiment(savedExperiments[1]);
          setActiveView("studio");
        }
      },
    },
    {
      key: "3",
      metaKey: true,
      shiftKey: true,
      description: "Load Recent Experiment #3",
      action: () => {
        if (savedExperiments[2]) {
          loadExperiment(savedExperiments[2]);
          setActiveView("studio");
        }
      },
    },
  ];

  useKeyboardShortcuts(shortcuts);

  return shortcuts;
};

export const formatShortcut = (shortcut: KeyboardShortcut): string => {
  const parts: string[] = [];
  if (shortcut.metaKey || shortcut.ctrlKey) {
    parts.push(navigator.platform.includes("Mac") ? "⌘" : "Ctrl");
  }
  if (shortcut.shiftKey) parts.push("Shift");
  if (shortcut.altKey) parts.push("Alt");
  parts.push(
    shortcut.key.length === 1 ? shortcut.key.toUpperCase() : shortcut.key,
  );
  return parts.join(" + ");
};
