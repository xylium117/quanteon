import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { ExperimentTable } from "./ExperimentTable";
import {
  Search,
  Eye,
  Copy,
  ExternalLink,
  Trash2,
  ChevronUp,
  ChevronDown,
} from "lucide-react";

const mockData = [
  {
    id: "exp-1",
    name: "Portfolio Risk Model",
    description: "VaR and CVaR analysis",
    variables: ["asset1", "asset2", "asset3"],
    iterations: 10000,
    primaryOutput: "portfolio_return",
    mean: 0.085,
    status: "computed" as const,
    executionTimeMs: 1200,
    tags: ["risk", "portfolio"],
    createdAt: "2024-01-15T10:30:00Z",
    updatedAt: "2024-01-15T10:30:00Z",
  },
  {
    id: "exp-2",
    name: "Monte Carlo Option Pricing",
    description: "European call option pricing",
    variables: ["spot", "volatility"],
    iterations: 50000,
    primaryOutput: "option_price",
    mean: 12.5,
    status: "running" as const,
    executionTimeMs: 5400,
    tags: ["options", "pricing"],
    createdAt: "2024-01-14T14:20:00Z",
    updatedAt: "2024-01-14T16:45:00Z",
  },
  {
    id: "exp-3",
    name: "Sensitivity Analysis",
    description: "Sobol indices for risk factors",
    variables: ["factor1", "factor2", "factor3", "factor4"],
    iterations: 20000,
    primaryOutput: "sobol_total",
    mean: null,
    status: "failed" as const,
    executionTimeMs: 3200,
    tags: ["sensitivity"],
    createdAt: "2024-01-13T09:00:00Z",
    updatedAt: "2024-01-13T09:00:00Z",
  },
];

describe("ExperimentTable", () => {
  const defaultProps = {
    data: mockData,
    onRowClick: vi.fn(),
    onAction: vi.fn(),
    searchable: true,
    sortable: true,
  };

  it("renders all experiments", () => {
    render(<ExperimentTable {...defaultProps} />);

    expect(screen.getByText("Portfolio Risk Model")).toBeInTheDocument();
    expect(screen.getByText("Monte Carlo Option Pricing")).toBeInTheDocument();
    expect(screen.getByText("Sensitivity Analysis")).toBeInTheDocument();
  });

  it("shows correct status badges", () => {
    render(<ExperimentTable {...defaultProps} />);

    expect(screen.getByText("Computed")).toBeInTheDocument();
    expect(screen.getByText("Running")).toBeInTheDocument();
    expect(screen.getByText("Failed")).toBeInTheDocument();
  });

  it("displays iteration counts", () => {
    render(<ExperimentTable {...defaultProps} />);

    expect(screen.getByText("10,000")).toBeInTheDocument();
    expect(screen.getByText("50,000")).toBeInTheDocument();
    expect(screen.getByText("20,000")).toBeInTheDocument();
  });

  it("displays variable counts", () => {
    render(<ExperimentTable {...defaultProps} />);

    expect(screen.getByText("asset1, asset2, asset3")).toBeInTheDocument();
    expect(screen.getByText("spot, volatility")).toBeInTheDocument();
    expect(screen.getByText("factor1, factor2, factor3")).toBeInTheDocument();
  });

  it("displays mean values", () => {
    render(<ExperimentTable {...defaultProps} />);

    expect(screen.getByText("0.085")).toBeInTheDocument();
    expect(screen.getByText("12.5")).toBeInTheDocument();
    expect(screen.getByText("—")).toBeInTheDocument(); // null mean
  });

  it("shows search input", () => {
    render(<ExperimentTable {...defaultProps} />);

    expect(
      screen.getByPlaceholderText("Search experiments..."),
    ).toBeInTheDocument();
  });

  it("filters experiments by search query", () => {
    render(<ExperimentTable {...defaultProps} />);

    const searchInput = screen.getByPlaceholderText("Search experiments...");
    fireEvent.change(searchInput, { target: { value: "Portfolio" } });

    expect(screen.getByText("Portfolio Risk Model")).toBeInTheDocument();
    expect(
      screen.queryByText("Monte Carlo Option Pricing"),
    ).not.toBeInTheDocument();
    expect(screen.queryByText("Sensitivity Analysis")).not.toBeInTheDocument();
  });

  it("shows empty state when no experiments", () => {
    render(<ExperimentTable {...defaultProps} data={[]} />);

    expect(screen.getByText("No experiments yet")).toBeInTheDocument();
  });

  it("shows empty state when search yields no results", () => {
    render(<ExperimentTable {...defaultProps} />);

    const searchInput = screen.getByPlaceholderText("Search experiments...");
    fireEvent.change(searchInput, { target: { value: "NonExistent" } });

    expect(
      screen.getByText("No experiments match your search"),
    ).toBeInTheDocument();
  });

  it("calls onAction with view when Eye button clicked", () => {
    render(<ExperimentTable {...defaultProps} />);

    const viewButtons = screen.getAllByLabelText(/^View /);
    fireEvent.click(viewButtons[0]);
    expect(defaultProps.onAction).toHaveBeenCalledWith("view", mockData[0]);
  });

  it("calls onAction with duplicate when Copy button clicked", () => {
    render(<ExperimentTable {...defaultProps} />);

    const dupButtons = screen.getAllByLabelText(/^Duplicate /);
    fireEvent.click(dupButtons[0]);
    expect(defaultProps.onAction).toHaveBeenCalledWith(
      "duplicate",
      mockData[0],
    );
  });

  it("calls onAction with export when ExternalLink button clicked", () => {
    render(<ExperimentTable {...defaultProps} />);

    const exportButtons = screen.getAllByLabelText(/^Export /);
    fireEvent.click(exportButtons[0]);
    expect(defaultProps.onAction).toHaveBeenCalledWith("export", mockData[0]);
  });

  it("calls onAction with delete when Trash2 button clicked", () => {
    render(<ExperimentTable {...defaultProps} />);

    const delButtons = screen.getAllByLabelText(/^Delete /);
    fireEvent.click(delButtons[0]);
    expect(defaultProps.onAction).toHaveBeenCalledWith("delete", mockData[0]);
  });

  it("sorts by column when header clicked", () => {
    render(<ExperimentTable {...defaultProps} />);

    const nameHeader = screen.getByText("Experiment").closest("th");
    fireEvent.click(nameHeader!);

    // Should show sort indicator - Experiment column uses ChevronUp (icon-chevronup)
    // Other columns use ChevronsUpDown (icon-chevronsupdown)
    const chevronUp = screen.getAllByTestId("icon-chevronup");
    const chevronsUpDown = screen.getAllByTestId("icon-chevronsupdown");
    expect(chevronUp.length + chevronsUpDown.length).toBeGreaterThan(0);
  });

  it("applies custom className", () => {
    render(<ExperimentTable {...defaultProps} className="custom-table" />);

    const table = screen
      .getByText("Portfolio Risk Model")
      .closest("div.flex.flex-col");
    expect(table).toHaveClass("custom-table");
  });

  it("shows pagination when more items than pageSize", () => {
    render(<ExperimentTable {...defaultProps} pageSize={2} />);

    expect(screen.getByText(/Showing 1–2 of 3/)).toBeInTheDocument();
  });

  it("shows clear search button when search has results", () => {
    render(<ExperimentTable {...defaultProps} />);

    const searchInput = screen.getByPlaceholderText("Search experiments...");
    fireEvent.change(searchInput, { target: { value: "NonExistent" } });

    expect(screen.getByText("Clear search")).toBeInTheDocument();
  });
});
