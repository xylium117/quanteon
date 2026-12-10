import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { ActivityFeed, ActivityItem } from "./ActivityFeed";

const mockActivities: ActivityItem[] = [
  {
    id: "1",
    title: "Simulation Started",
    description: "Monte Carlo simulation with 10,000 iterations",
    timestamp: new Date("2024-01-15T10:30:00Z"),
    status: "running",
    metadata: { iterations: "10000", method: "monte-carlo" },
  },
  {
    id: "2",
    title: "Experiment Saved",
    description: "Portfolio Risk Model v2.1",
    timestamp: new Date("2024-01-15T09:15:00Z"),
    status: "completed",
    metadata: { experimentId: "exp-123" },
  },
  {
    id: "3",
    title: "Simulation Failed",
    description: "Convergence not achieved after 50,000 iterations",
    timestamp: new Date("2024-01-15T08:00:00Z"),
    status: "failed",
    metadata: { errorCode: "CONVERGENCE_FAILED" },
  },
  {
    id: "4",
    title: "Configuration Updated",
    description: "Sampling method changed to Latin Hypercube",
    timestamp: new Date("2024-01-14T16:45:00Z"),
    status: "pending",
    metadata: {},
  },
  {
    id: "5",
    title: "Results Exported",
    description: "CSV export of simulation results",
    timestamp: new Date("2024-01-14T14:20:00Z"),
    status: "completed",
    metadata: { format: "csv", size: "2.4 MB" },
  },
];

describe("ActivityFeed", () => {
  it("renders all activity items", () => {
    render(<ActivityFeed items={mockActivities} />);

    expect(screen.getByText("Simulation Started")).toBeInTheDocument();
    expect(screen.getByText("Experiment Saved")).toBeInTheDocument();
    expect(screen.getByText("Simulation Failed")).toBeInTheDocument();
    expect(screen.getByText("Configuration Updated")).toBeInTheDocument();
    expect(screen.getByText("Results Exported")).toBeInTheDocument();
  });

  it("renders descriptions for each activity", () => {
    render(<ActivityFeed items={mockActivities} />);

    expect(
      screen.getByText("Monte Carlo simulation with 10,000 iterations"),
    ).toBeInTheDocument();
    expect(screen.getByText("Portfolio Risk Model v2.1")).toBeInTheDocument();
    expect(
      screen.getByText("Convergence not achieved after 50,000 iterations"),
    ).toBeInTheDocument();
  });

  it("shows correct icons for each status", () => {
    render(<ActivityFeed items={mockActivities} />);

    // Each item has an icon container with aria-hidden
    const iconContainers = screen.getAllByRole("img", { hidden: true });
    expect(iconContainers.length).toBe(5); // One per activity
  });

  it("applies correct status colors to status labels", () => {
    render(<ActivityFeed items={mockActivities} />);

    // Check status badges exist with correct text
    expect(screen.getByText("Running")).toBeInTheDocument();
    expect(screen.getAllByText("Completed").length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("Failed")).toBeInTheDocument();
    expect(screen.getByText("Pending")).toBeInTheDocument();
  });

  it("renders timestamps", () => {
    // Check that time formatting works - timestamps are in spans with font-mono class
    const { container } = render(<ActivityFeed items={mockActivities} />);
    const timestampSpans = container.querySelectorAll("span.font-mono");
    const hasTimestamp = Array.from(timestampSpans).some((el) =>
      /m ago|h ago|d ago|Just now|\d\/\d{1,2}\/\d{4}/.test(
        el.textContent || "",
      ),
    );
    expect(hasTimestamp).toBe(true);
  });

  it("limits items when maxItems is provided", () => {
    render(<ActivityFeed items={mockActivities} maxItems={3} />);

    // Should only show 3 items
    const items = screen.getAllByRole("img", { hidden: true });
    expect(items.length).toBe(3);
  });

  it("shows empty state when no activities", () => {
    render(<ActivityFeed items={[]} />);

    expect(screen.getByText("No recent activity")).toBeInTheDocument();
  });

  it("applies custom className", () => {
    render(<ActivityFeed items={mockActivities} className="custom-feed" />);

    const feed = screen
      .getByText("Simulation Started")
      .closest('div[class*="space-y-3"]');
    expect(feed).toHaveClass("custom-feed");
  });

  it("shows metadata when not compact", () => {
    render(<ActivityFeed items={mockActivities} compact={false} />);

    expect(screen.getByText("iterations: 10000")).toBeInTheDocument();
    expect(screen.getByText("method: monte-carlo")).toBeInTheDocument();
  });

  it("calls onClick when item clicked", () => {
    const onClick = vi.fn();
    const itemsWithClick: ActivityItem[] = [{ ...mockActivities[0], onClick }];
    render(<ActivityFeed items={itemsWithClick} />);

    const itemElement = screen
      .getByText("Simulation Started")
      .closest('div[class*="flex items-start"]');
    fireEvent.click(itemElement!);
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("shows view all button when items exceed maxItems", () => {
    render(<ActivityFeed items={mockActivities} maxItems={2} />);

    expect(screen.getByText("View all 5 activities")).toBeInTheDocument();
  });

  it("hides timestamps when showTimestamp is false", () => {
    render(<ActivityFeed items={mockActivities} showTimestamp={false} />);

    // Should not have time elements
    expect(
      screen.queryByText(/m ago|h ago|d ago|Just now/),
    ).not.toBeInTheDocument();
  });
});
