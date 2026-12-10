import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/react";
import { PerformanceScatter } from "./PerformanceScatter";

const mockData = [
  { name: "Exp 1", iterations: 1000, timeMs: 50, color: "#6C8CFF" },
  { name: "Exp 2", iterations: 5000, timeMs: 120, color: "#00D4AA" },
  { name: "Exp 3", iterations: 10000, timeMs: 200, color: "#FFB800" },
  { name: "Exp 4", iterations: 50000, timeMs: 800, color: "#FF6B6B" },
  { name: "Exp 5", iterations: 100000, timeMs: 1500, color: "#A855F7" },
];

describe("PerformanceScatter", () => {
  it("renders component without crashing", () => {
    render(<PerformanceScatter data={mockData} />);

    expect(screen.getByTestId("scatter-chart")).toBeInTheDocument();
  });

  it("renders title when provided", () => {
    render(<PerformanceScatter data={mockData} title="Performance vs Risk" />);

    expect(screen.getByText("Performance vs Risk")).toBeInTheDocument();
  });

  it("renders subtitle when provided", () => {
    render(<PerformanceScatter data={mockData} subtitle="5 experiments" />);

    expect(screen.getByText("5 experiments")).toBeInTheDocument();
  });

  it("applies custom className", () => {
    render(<PerformanceScatter data={mockData} className="custom-scatter" />);

    const container = screen
      .getByTestId("scatter-chart")
      .closest("div.flex.flex-col");
    expect(container).toHaveClass("custom-scatter");
  });

  it("handles empty data gracefully", () => {
    render(<PerformanceScatter data={[]} />);

    expect(screen.getByTestId("scatter-chart")).toBeInTheDocument();
  });

  it("handles single data point", () => {
    render(
      <PerformanceScatter
        data={[
          { name: "Single", iterations: 1000, timeMs: 50, color: "#6C8CFF" },
        ]}
      />,
    );

    expect(screen.getByTestId("scatter-chart")).toBeInTheDocument();
  });

  it("shows tooltip when hovering", () => {
    render(<PerformanceScatter data={mockData} />);

    expect(screen.getByTestId("tooltip")).toBeInTheDocument();
  });
});
