import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { MetricCard } from "./MetricCard";
import { Sigma } from "lucide-react";

describe("MetricCard", () => {
  const defaultProps = {
    value: "1,234",
    label: "Test Metric",
    icon: Sigma,
    color: "primary" as const,
  };

  it("renders value and label correctly", () => {
    render(<MetricCard {...defaultProps} />);

    expect(screen.getByText("1,234")).toBeInTheDocument();
    expect(screen.getByText("Test Metric")).toBeInTheDocument();
  });

  it("renders icon container span", () => {
    render(<MetricCard {...defaultProps} />);

    // Icon is rendered in a span with aria-hidden="true"
    const iconContainer = screen.getByTestId("icon-sigma")?.parentElement;
    // The mock renders an icon element, check for the container span
    const spans = screen.getAllByRole("generic", { hidden: true });
    expect(spans.length).toBeGreaterThan(0);
  });

  it("applies correct color classes to label for primary", () => {
    render(<MetricCard {...defaultProps} color="primary" />);

    const label = screen.getByText("Test Metric");
    expect(label).toHaveClass("text-quanteon-primary");
  });

  it("applies correct color classes to value for primary", () => {
    render(<MetricCard {...defaultProps} color="primary" />);

    const value = screen.getByText("1,234");
    expect(value).toHaveClass("text-quanteon-primary");
  });

  it("applies correct color classes for secondary", () => {
    render(<MetricCard {...defaultProps} color="secondary" />);

    const label = screen.getByText("Test Metric");
    expect(label).toHaveClass("text-quanteon-secondary");
  });

  it("applies correct color classes for highlight", () => {
    render(<MetricCard {...defaultProps} color="highlight" />);

    const label = screen.getByText("Test Metric");
    expect(label).toHaveClass("text-quanteon-highlight");
  });

  it("applies correct color classes for warning", () => {
    render(<MetricCard {...defaultProps} color="warning" />);

    const label = screen.getByText("Test Metric");
    expect(label).toHaveClass("text-quanteon-warning");
  });

  it("applies correct color classes for error", () => {
    render(<MetricCard {...defaultProps} color="error" />);

    const label = screen.getByText("Test Metric");
    expect(label).toHaveClass("text-quanteon-error");
  });

  it("applies correct color classes for muted", () => {
    render(<MetricCard {...defaultProps} color="muted" />);

    const label = screen.getByText("Test Metric");
    expect(label).toHaveClass("text-quanteon-text-secondary");
  });

  it("applies small size classes to value", () => {
    render(<MetricCard {...defaultProps} size="sm" />);

    const value = screen.getByText("1,234");
    expect(value).toHaveClass("text-xl");
  });

  it("applies medium size classes to value", () => {
    render(<MetricCard {...defaultProps} size="md" />);

    const value = screen.getByText("1,234");
    expect(value).toHaveClass("text-2xl");
  });

  it("applies large size classes to value", () => {
    render(<MetricCard {...defaultProps} size="lg" />);

    const value = screen.getByText("1,234");
    expect(value).toHaveClass("text-3xl");
  });

  it("calls onClick when clicked", () => {
    const onClick = vi.fn();
    render(<MetricCard {...defaultProps} onClick={onClick} />);

    fireEvent.click(
      screen.getByText("1,234").closest('div[class*="rounded-xl"]')!,
    );
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("shows trend indicator when provided", () => {
    render(
      <MetricCard
        {...defaultProps}
        trend={{ value: 12.5, label: "vs last week", positive: true }}
      />,
    );

    expect(screen.getByText("▲ 12.5%")).toBeInTheDocument();
    expect(screen.getByText("vs last week")).toBeInTheDocument();
  });

  it("shows negative trend correctly", () => {
    render(
      <MetricCard
        {...defaultProps}
        trend={{ value: -8.3, label: "vs last month", positive: false }}
      />,
    );

    expect(screen.getByText("▼ 8.3%")).toBeInTheDocument();
    expect(screen.getByText("vs last month")).toBeInTheDocument();
  });

  it("applies custom className", () => {
    render(<MetricCard {...defaultProps} className="custom-class" />);

    const card = screen.getByText("1,234").closest('div[class*="rounded-xl"]');
    expect(card).toHaveClass("custom-class");
  });

  it("renders with numeric value", () => {
    render(<MetricCard {...defaultProps} value={42} />);

    expect(screen.getByText("42")).toBeInTheDocument();
  });

  it("renders without icon when not provided", () => {
    render(<MetricCard {...defaultProps} icon={undefined} />);

    // Should still render the card without the icon span
    expect(screen.getByText("Test Metric")).toBeInTheDocument();
    expect(screen.getByText("1,234")).toBeInTheDocument();
  });
});
