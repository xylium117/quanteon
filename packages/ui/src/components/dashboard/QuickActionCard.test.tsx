import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { QuickActionCard } from "./QuickActionCard";
import { Play } from "lucide-react";

describe("QuickActionCard", () => {
  const defaultProps = {
    icon: Play,
    title: "Run Simulation",
    description: "Execute Monte Carlo",
    color: "primary" as const,
    onClick: vi.fn(),
  };

  it("renders title and description correctly", () => {
    render(<QuickActionCard {...defaultProps} />);

    expect(screen.getByText("Run Simulation")).toBeInTheDocument();
    expect(screen.getByText("Execute Monte Carlo")).toBeInTheDocument();
  });

  it("renders icon correctly", () => {
    render(<QuickActionCard {...defaultProps} />);

    // Icon is in a span with aria-hidden
    const iconContainer = screen.getByRole("img", {
      hidden: true,
    }).parentElement;
    expect(iconContainer).toBeInTheDocument();
    expect(iconContainer).toHaveClass("flex-shrink-0");
    expect(iconContainer).toHaveClass("rounded-lg");
    expect(iconContainer).toHaveClass("flex");
    expect(iconContainer).toHaveClass("items-center");
    expect(iconContainer).toHaveClass("justify-center");
  });

  it("applies correct border color classes for primary", () => {
    render(<QuickActionCard {...defaultProps} color="primary" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("border-quanteon-primary/30");
    expect(button).toHaveClass("hover:border-quanteon-primary/60");
  });

  it("applies correct border color classes for secondary", () => {
    render(<QuickActionCard {...defaultProps} color="secondary" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("border-quanteon-secondary/30");
    expect(button).toHaveClass("hover:border-quanteon-secondary/60");
  });

  it("applies correct border color classes for highlight", () => {
    render(<QuickActionCard {...defaultProps} color="highlight" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("border-quanteon-highlight/30");
    expect(button).toHaveClass("hover:border-quanteon-highlight/60");
  });

  it("applies correct border color classes for warning", () => {
    render(<QuickActionCard {...defaultProps} color="warning" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("border-quanteon-warning/30");
    expect(button).toHaveClass("hover:border-quanteon-warning/60");
  });

  it("applies correct border color classes for error", () => {
    render(<QuickActionCard {...defaultProps} color="error" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("border-quanteon-error/30");
    expect(button).toHaveClass("hover:border-quanteon-error/60");
  });

  it("applies icon background color for primary", () => {
    render(<QuickActionCard {...defaultProps} color="primary" />);

    const iconContainer = screen.getByRole("img", {
      hidden: true,
    }).parentElement;
    expect(iconContainer).toHaveClass("bg-quanteon-primary/15");
    expect(iconContainer).toHaveClass("text-quanteon-primary");
  });

  it("applies small size classes", () => {
    render(<QuickActionCard {...defaultProps} size="sm" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("p-3");
    expect(button).toHaveClass("gap-2");
  });

  it("applies medium size classes", () => {
    render(<QuickActionCard {...defaultProps} size="md" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("p-4");
    expect(button).toHaveClass("gap-3");
  });

  it("applies large size classes", () => {
    render(<QuickActionCard {...defaultProps} size="lg" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("p-5");
    expect(button).toHaveClass("gap-4");
  });

  it("calls onClick when clicked", () => {
    const onClick = vi.fn();
    render(<QuickActionCard {...defaultProps} onClick={onClick} />);

    fireEvent.click(screen.getByRole("button"));
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("shows loading state when loading is true", () => {
    render(<QuickActionCard {...defaultProps} loading={true} />);

    // Loading state shows an inline SVG spinner with animate-spin class
    const spinner = screen
      .getByTestId("icon-play")
      .closest("button")
      ?.querySelector("svg.animate-spin");
    expect(spinner).toBeInTheDocument();
    const button = screen.getByRole("button");
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("aria-busy", "true");
  });

  it("shows badge when provided", () => {
    render(<QuickActionCard {...defaultProps} badge="New" />);

    expect(screen.getByText("New")).toBeInTheDocument();
  });

  it("applies custom className", () => {
    render(<QuickActionCard {...defaultProps} className="custom-action" />);

    const button = screen.getByRole("button");
    expect(button).toHaveClass("custom-action");
  });

  it("disables button when disabled prop is true", () => {
    render(<QuickActionCard {...defaultProps} disabled={true} />);

    const button = screen.getByRole("button");
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("aria-disabled", "true");
  });

  it("does not call onClick when disabled", () => {
    const onClick = vi.fn();
    render(
      <QuickActionCard {...defaultProps} onClick={onClick} disabled={true} />,
    );

    fireEvent.click(screen.getByRole("button"));
    expect(onClick).not.toHaveBeenCalled();
  });

  it("does not call onClick when loading", () => {
    const onClick = vi.fn();
    render(
      <QuickActionCard {...defaultProps} onClick={onClick} loading={true} />,
    );

    fireEvent.click(screen.getByRole("button"));
    expect(onClick).not.toHaveBeenCalled();
  });
});
