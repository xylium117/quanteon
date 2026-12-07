/// <reference types="@testing-library/jest-dom" />
import "@testing-library/jest-dom";
import { vi } from "vitest";

// Mock Framer Motion
vi.mock("framer-motion", () => ({
  motion: {
    div: ({ children, ...props }: any) => <div {...props}>{children}</div>,
    span: ({ children, ...props }: any) => <span {...props}>{children}</span>,
    button: ({ children, ...props }: any) => (
      <button {...props}>{children}</button>
    ),
  },
  AnimatePresence: ({ children }: any) => <>{children}</>,
}));

// Mock lucide-react icons - render as span with SVG-like element
const createMockIcon = (name: string) => (props: any) => (
  <span
    data-testid={`icon-${name.toLowerCase()}`}
    role="img"
    aria-hidden="true"
    {...props}
  />
);

const allIcons = [
  "Play",
  "Pause",
  "RotateCcw",
  "Square",
  "Plus",
  "Trash2",
  "Settings2",
  "Sliders",
  "Layers",
  "BarChart2",
  "Sigma",
  "Sparkles",
  "TrendingUp",
  "HelpCircle",
  "Code2",
  "Info",
  "CheckCircle2",
  "ChevronRight",
  "FlaskConical",
  "Save",
  "Copy",
  "Download",
  "Zap",
  "X",
  "FileText",
  "BookOpen",
  "ArrowUpRight",
  "Home",
  "Activity",
  "Settings",
  "Search",
  "Command",
  "KeyK",
  "Keyboard",
  "Sidebar",
  "PanelLeft",
  "PanelRight",
  "LayoutDashboard",
  "FlaskConical",
  "TrendingUp",
  "Bell",
  "User",
  "Menu",
  "X",
  "ChevronDown",
  "ChevronUp",
  "ChevronLeft",
  "ChevronRight",
  "MoreHorizontal",
  "MoreVertical",
  "RefreshCw",
  "AlertTriangle",
  "CheckCircle",
  "XCircle",
  "InfoCircle",
  "Download",
  "Upload",
  "Share2",
  "Copy",
  "Edit",
  "Delete",
  "Archive",
  "FolderOpen",
  "File",
  "FileText",
  "Image",
  "Video",
  "Music",
  "Globe",
  "Link",
  "ExternalLink",
  "Mail",
  "MessageSquare",
  "Phone",
  "MapPin",
  "Calendar",
  "Clock",
  "Timer",
  "Star",
  "Heart",
  "ThumbsUp",
  "ThumbsDown",
  "Flag",
  "Bookmark",
  "Tag",
  "Filter",
  "Search",
  "ZoomIn",
  "ZoomOut",
  "RotateCcw",
  "RotateCw",
  "Expand",
  "Minimize",
  "Maximize2",
  "Minimize2",
  "Move",
  "GripVertical",
  "GripHorizontal",
  "Columns",
  "Rows",
  "Grid",
  "List",
  "Table",
  "Kanban",
  "Activity",
  "BarChart",
  "BarChart2",
  "BarChart3",
  "BarChart4",
  "BarChartBig",
  "PieChart",
  "DonutChart",
  "LineChart",
  "AreaChart",
  "ScatterChart",
  "RadarChart",
  "CandlestickChart",
  "Tree",
  "GitBranch",
  "GitMerge",
  "GitPullRequest",
  "GitCommit",
  "GitCompare",
  "GitFork",
  "GitGraph",
  "GitBranch",
  "GitMerge",
  "GitPullRequest",
  "GitCommit",
  "GitCompare",
  "GitFork",
  "GitGraph",
  "AlertCircle",
  "CheckCircle2",
  "Clock",
  "XCircle",
  "PauseCircle",
  "PlayCircle",
  "BarChart3",
  "GitCompare",
  "ExternalLink",
  "Eye",
  "ChevronsUpDown",
  "Sliders",
  "Database",
];

const iconExports: Record<string, any> = {};
allIcons.forEach((name) => {
  iconExports[name] = createMockIcon(name);
});

vi.mock("lucide-react", () => iconExports);

// Mock Recharts - ignore unknown props
const safeProps = (props: any) => {
  const allowedProps = { ...props };
  const unknownProps = [
    "innerRadius",
    "outerRadius",
    "paddingAngle",
    "dataKey",
    "nameKey",
    "labelLine",
    "labelProps",
    "tickFormatter",
    "axisLine",
    "tickLine",
    "data",
    "type",
    "scale",
    "domain",
    "interval",
    "vertical",
    "horizontal",
    "strokeDasharray",
    "opacity",
    "label",
    "value",
    "position",
    "offset",
    "angle",
    "fill",
    "stroke",
    "strokeWidth",
    "style",
    "filter",
    "cx",
    "cy",
    "r",
    "key",
  ];
  unknownProps.forEach((prop) => delete allowedProps[prop]);
  return allowedProps;
};

vi.mock("recharts", () => ({
  ResponsiveContainer: ({ children, ...props }: any) => (
    <div {...safeProps(props)}>{children}</div>
  ),
  PieChart: ({ children, ...props }: any) => (
    <svg data-testid="pie-chart" {...safeProps(props)}>
      {children}
    </svg>
  ),
  Pie: ({ data, ...props }: any) => (
    <g {...safeProps(props)}>
      {data?.map((item: any, i: number) => (
        <path key={i} data-value={item.value} data-name={item.name} />
      ))}
    </g>
  ),
  Cell: ({ fill, ...props }: any) => <path fill={fill} {...safeProps(props)} />,
  Tooltip: ({ content, ...props }: any) =>
    content ? (
      <div data-testid="tooltip" {...safeProps(props)}>
        {typeof content === "function"
          ? content({
              active: true,
              payload: [{ value: 100, name: "Test", color: "#6C8CFF" }],
            })
          : content}
      </div>
    ) : null,
  Legend: ({ payload, ...props }: any) => (
    <div data-testid="legend" {...safeProps(props)}>
      {payload?.map((item: any, i: number) => (
        <span key={i} data-color={item.color}>
          {item.value}
        </span>
      ))}
    </div>
  ),
  CartesianGrid: ({ ...props }: any) => <g {...safeProps(props)} />,
  XAxis: ({ dataKey, ...props }: any) => (
    <g {...safeProps(props)} data-key={dataKey} />
  ),
  YAxis: ({ ...props }: any) => <g {...safeProps(props)} />,
  ScatterChart: ({ children, ...props }: any) => (
    <svg data-testid="scatter-chart" {...safeProps(props)}>
      {children}
    </svg>
  ),
  Scatter: ({ data, ...props }: any) => (
    <g {...safeProps(props)}>
      {data?.map((item: any, i: number) => (
        <circle key={i} cx={item.x} cy={item.y} r={5} />
      ))}
    </g>
  ),
  ReferenceLine: ({ ...props }: any) => <line {...safeProps(props)} />,
  Label: ({ children, ...props }: any) => (
    <text {...safeProps(props)}>{children}</text>
  ),
}));

// Mock zustand store
vi.mock("@/store/navigation", () => ({
  useNavigationStore: vi.fn((selector: any) => {
    const store = {
      setCommandPaletteOpen: vi.fn(),
      setView: vi.fn(),
      setSidebarCollapsed: vi.fn(),
    };
    return selector(store);
  }),
  useSidebarCollapsed: () => false,
  useCommandPaletteOpen: () => true, // Default to true for CommandPalette tests
  useSetCommandPaletteOpen: () => vi.fn(),
  useCurrentView: () => "overview",
  useSetView: () => vi.fn(),
  useSavedExperiments: () => [],
}));

// Mock SimulationContext
vi.mock("@/store/SimulationContext", () => ({
  useSimulation: () => ({
    model: {
      name: "Test Model",
      variables: [],
      expressions: [],
      parameters: [],
    },
    config: {
      iterations: 10000,
      samplingMethod: "monte-carlo",
      seed: 42,
      confidenceLevel: 0.95,
    },
    status: {
      state: "idle",
      progress: 0,
      currentIteration: 0,
      totalIterations: 10000,
      elapsedMs: 0,
    },
    results: null,
    runSimulation: vi.fn(),
    pauseSimulation: vi.fn(),
    resumeSimulation: vi.fn(),
    cancelSimulation: vi.fn(),
    resetSimulation: vi.fn(),
    saveCurrentExperiment: vi.fn(),
    updateModel: vi.fn(),
    updateConfig: vi.fn(),
    savedExperiments: [],
    loadExperiment: vi.fn(),
    settings: { theme: "dark" },
  }),
}));

// Mock window.matchMedia
Object.defineProperty(window, "matchMedia", {
  writable: true,
  value: vi.fn().mockImplementation((query) => ({
    matches: false,
    media: query,
    onchange: null,
    addListener: vi.fn(),
    removeListener: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    dispatchEvent: vi.fn(),
  })),
});

// Mock localStorage
const localStorageMock = {
  getItem: vi.fn(),
  setItem: vi.fn(),
  removeItem: vi.fn(),
  clear: vi.fn(),
};
Object.defineProperty(window, "localStorage", { value: localStorageMock });

// Mock scrollIntoView for jsdom
HTMLElement.prototype.scrollIntoView = vi.fn();
