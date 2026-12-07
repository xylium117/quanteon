import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { CommandPalette } from "./CommandPalette";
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

describe("CommandPalette", () => {
  const defaultProps = {
    isOpen: true,
    onClose: vi.fn(),
  };

  it("renders when open", () => {
    render(<CommandPalette {...defaultProps} />);

    expect(
      screen.getByPlaceholderText("Type a command or search..."),
    ).toBeInTheDocument();
    expect(screen.getByTestId("icon-search")).toBeInTheDocument();
  });

  it("shows command groups", () => {
    render(<CommandPalette {...defaultProps} />);

    expect(screen.getByText("Navigation")).toBeInTheDocument();
    expect(screen.getByText("Actions")).toBeInTheDocument();
    expect(screen.getByText("Help")).toBeInTheDocument();
  });

  it("shows navigation commands", () => {
    render(<CommandPalette {...defaultProps} />);

    expect(screen.getByText("Overview Dashboard")).toBeInTheDocument();
    expect(screen.getByText("Simulation Studio")).toBeInTheDocument();
    expect(screen.getByText("Distribution Explorer")).toBeInTheDocument();
    expect(screen.getByText("Probability Lab")).toBeInTheDocument();
    expect(screen.getByText("Risk Analysis")).toBeInTheDocument();
    expect(screen.getByText("Sensitivity Analysis")).toBeInTheDocument();
    expect(screen.getByText("Experiment History")).toBeInTheDocument();
    expect(screen.getByText("Settings")).toBeInTheDocument();
  });

  it("shows action commands", () => {
    render(<CommandPalette {...defaultProps} />);

    // These appear in both Actions and Shortcuts sections
    expect(screen.getAllByText("Run Simulation").length).toBeGreaterThanOrEqual(
      1,
    );
    // Mock status is "idle" so shows "Resume Simulation" not "Pause Simulation"
    expect(screen.getByText("Resume Simulation")).toBeInTheDocument();
    expect(screen.getByText("Cancel Simulation")).toBeInTheDocument();
    expect(
      screen.getAllByText("Reset Simulation").length,
    ).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("Save Current Experiment")).toBeInTheDocument();
  });

  it("filters commands by search query", () => {
    render(<CommandPalette {...defaultProps} />);

    const input = screen.getByPlaceholderText("Type a command or search...");
    fireEvent.change(input, { target: { value: "overview" } });

    expect(screen.getByText("Overview Dashboard")).toBeInTheDocument();
    expect(screen.queryByText("Simulation Studio")).not.toBeInTheDocument();
  });

  it("calls onClose when close button clicked", () => {
    const onClose = vi.fn();
    render(<CommandPalette {...defaultProps} onClose={onClose} />);

    const closeButton = screen.getByTestId("icon-x").closest("button");
    fireEvent.click(closeButton!);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("shows keyboard shortcuts reference", () => {
    render(<CommandPalette {...defaultProps} />);

    expect(screen.getByText("Global Shortcuts")).toBeInTheDocument();
    expect(screen.getByText("Open Command Palette")).toBeInTheDocument();
    // ⌘ appears multiple times in shortcut keys
    expect(screen.getAllByText("⌘").length).toBeGreaterThan(0);
  });

  it("shows shortcuts for navigation items", () => {
    render(<CommandPalette {...defaultProps} />);

    expect(screen.getByText("⌘1")).toBeInTheDocument();
    expect(screen.getByText("⌘2")).toBeInTheDocument();
    expect(screen.getByText("⌘Enter")).toBeInTheDocument();
  });

  it("shows no results message when search matches nothing", () => {
    render(<CommandPalette {...defaultProps} />);

    const input = screen.getByPlaceholderText("Type a command or search...");
    fireEvent.change(input, { target: { value: "nonexistentcommandxyz" } });

    expect(screen.getByText(/No commands match/)).toBeInTheDocument();
  });
});
