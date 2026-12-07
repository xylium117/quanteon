import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/react";
import { DistributionDonut } from "./DistributionDonut";

const mockData = [
  { name: "Normal", count: 45, color: "#6C8CFF" },
  { name: "Uniform", count: 25, color: "#00D4AA" },
  { name: "Exponential", count: 15, color: "#FFB800" },
  { name: "Beta", count: 10, color: "#FF6B6B" },
  { name: "Gamma", count: 5, color: "#A855F7" },
];

describe("DistributionDonut", () => {
  it("renders component without crashing", () => {
    render(<DistributionDonut data={mockData} />);

    expect(screen.getByTestId("pie-chart")).toBeInTheDocument();
  });

  it("renders title when provided", () => {
    render(<DistributionDonut data={mockData} title="Distribution Overview" />);

    expect(screen.getByText("Distribution Overview")).toBeInTheDocument();
  });

  it("renders subtitle with total when provided", () => {
    render(<DistributionDonut data={mockData} subtitle="5 distributions" />);

    expect(screen.getByText("Total:")).toBeInTheDocument();
    expect(screen.getByText("100")).toBeInTheDocument(); // total count
  });

  it("applies custom className", () => {
    render(<DistributionDonut data={mockData} className="custom-donut" />);

    const container = screen
      .getByTestId("pie-chart")
      .closest("div.flex.flex-col.items-center");
    expect(container).toHaveClass("custom-donut");
  });

  it("handles empty data gracefully", () => {
    render(<DistributionDonut data={[]} />);

    expect(screen.getByTestId("pie-chart")).toBeInTheDocument();
  });

  it("handles single data item", () => {
    render(
      <DistributionDonut
        data={[{ name: "Only", count: 100, color: "#6C8CFF" }]}
      />,
    );

    expect(screen.getByTestId("pie-chart")).toBeInTheDocument();
  });

  it("shows legend when showLegend is true", () => {
    render(<DistributionDonut data={mockData} showLegend={true} />);

    expect(screen.getByTestId("legend")).toBeInTheDocument();
  });

  it("hides legend when showLegend is false", () => {
    render(<DistributionDonut data={mockData} showLegend={false} />);

    expect(screen.queryByTestId("legend")).not.toBeInTheDocument();
  });
});
