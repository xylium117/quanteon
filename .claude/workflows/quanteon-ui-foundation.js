export const meta = {
  name: 'quanteon-ui-foundation',
  description: 'Build UI foundation - design system, layout, navigation, dashboard',
  phases: [
    { title: 'Design System', detail: 'Create UI components, theme, design tokens' },
    { title: 'Layout', detail: 'App shell, sidebar, top nav, responsive layout' },
    { title: 'Navigation', detail: 'Sidebar navigation, view routing' },
    { title: 'Dashboard', detail: 'Overview dashboard with metrics and charts' },
    { title: 'Core Pages', detail: 'Studio, Distributions, Lab, Risk, Sensitivity, History, Settings pages' },
  ],
}

phase('Design System')
const designSystem = await parallel([
  () => agent(`
    Create design system components for QUANTEON.
    Create files in src/components/ui/:
    
    1. Button.tsx - variants: primary, secondary, ghost, danger, outline; sizes: sm, md, lg; loading state
    2. Input.tsx - with label, error, helper text, prefix/suffix
    3. Select.tsx - single/multi, searchable, grouped options
    4. Slider.tsx - continuous, discrete, range, with marks/tooltips
    5. Toggle.tsx - boolean switch, checkbox style
    6. Card.tsx - header, content, footer, elevated/bordered variants
    7. Panel.tsx - collapsible, resizable, with header actions
    8. Tabs.tsx - horizontal, vertical, animated indicator
    9. Tooltip.tsx - hover/focus, positioned, with arrow
    10. Dropdown.tsx - menu, divider, keyboard navigation
    11. Modal.tsx - overlay, sizes, escape to close, focus trap
    12. Table.tsx - sortable, selectable, virtualized, column resize
    13. Badge.tsx - status, count, colored variants
    14. Progress.tsx - linear, circular, indeterminate, labeled
    15. Icon.tsx - Lucide icons wrapper with consistent sizing
    
    All components must:
    - Use Tailwind with quanteon color palette
    - Support dark mode (default)
    - Be fully typed with TypeScript
    - Forward refs
    - Have consistent API patterns
    - Include Framer Motion animations where appropriate
    - Be accessible (ARIA, keyboard)
  `, { label: 'ui-components' }),
  
  () => agent(`
    Create chart components using Recharts for QUANTEON.
    Create files in src/components/charts/:
    
    1. HistogramChart.tsx - bins, density/frequency toggle, mean/median/CI lines, tooltips
    2. DensityChart.tsx - PDF/PMF, theoretical vs empirical, multiple series
    3. CDFChart.tsx - empirical and theoretical CDF, quantile markers
    4. ConvergenceChart.tsx - running mean, theoretical value, confidence bands
    5. QQPlotChart.tsx - quantile-quantile plot with reference line
    6. ScatterPlotChart.tsx - x/y variables, trend line, marginal histograms
    7. BoxPlotChart.tsx - median, quartiles, whiskers, outliers
    8. TornadoChart.tsx - horizontal bars for sensitivity analysis
    9. AreaChart.tsx - stacked/overlay, confidence regions
    10. LineChart.tsx - multi-series, interpolation, brush/zoom
    
    All charts must:
    - Use quanteon color palette
    - Responsive container
    - Interactive tooltips with formatted values
    - Legend, axis labels, grid
    - Animation on mount/update
    - Export as PNG/SVG
    - Accessible (ARIA labels, keyboard nav)
    - Dark theme by default
  `, { label: 'chart-components' }),
  
  () => agent(`
    Create layout and navigation components.
    Create files in src/components/layout/:
    
    1. AppShell.tsx - main layout with sidebar, top nav, content area
    2. Sidebar.tsx - collapsible, navigation items, workspace selector, settings
    3. TopNav.tsx - workspace, experiment, search, theme, status
    4. PanelLayout.tsx - three-panel resizable layout (left, center, right)
    5. ResizablePanel.tsx - drag to resize, collapse/expand, persist sizes
    
    Create files in src/components/navigation/:
    1. NavItem.tsx - icon, label, badge, active state, nested
    2. Breadcrumb.tsx - path, clickable segments
    3. CommandPalette.tsx - Cmd+K search, actions, recent experiments
    
    All components:
    - Framer Motion transitions
    - Keyboard accessible
    - Persist state to localStorage
    - Responsive (mobile drawer)
  `, { label: 'layout-components' }),
])

log('Design System phase complete')

phase('Layout')
const layout = await agent(`
  Create main App component and routing.
  Files: src/App.tsx, src/main.tsx, src/pages/index.ts
  
  App.tsx:
  - AppShell with Sidebar, TopNav, main content
  - View state management (overview, studio, distributions, lab, risk, sensitivity, history, docs, settings)
  - Theme provider (dark/light)
  - Global keyboard shortcuts (Cmd+K, Cmd+/, etc.)
  - Error boundary
  
  main.tsx:
  - React 18 createRoot
  - StrictMode
  - Global styles
  
  pages/index.ts:
  - Export all page components
  - Lazy load heavy pages (Studio, Distributions, Lab)
  
  Use React.lazy and Suspense for code splitting.
`, { label: 'app-layout' })

log('Layout phase complete')

phase('Navigation')
const nav = await agent(`
  Create navigation store and routing logic.
  Files: src/store/navigation.ts, src/hooks/useNavigation.ts
  
  Navigation Store (Zustand):
  - currentView: ViewMode
  - sidebarCollapsed: boolean
  - panelSizes: { left, center, right }
  - workspace: string
  - experiment: string | null
  - actions: setView, toggleSidebar, setPanelSizes, setWorkspace, setExperiment
  
  useNavigation hook:
  - Typed selectors
  - Keyboard shortcuts integration
  
  Persist to localStorage.
`, { label: 'navigation-store' })

log('Navigation phase complete')

phase('Dashboard')
const dashboard = await parallel([
  () => agent(`
    Create Overview Dashboard page.
    File: src/pages/Overview.tsx
    
    Components:
    1. MetricsGrid - 4-6 metric cards (experiments, simulations, iterations, models, avg time)
    2. ActivityTimeline - recent experiment executions with status
    3. DistributionUsageChart - pie/bar chart of distribution types used
    4. PerformanceChart - execution time vs iterations scatter
    5. RecentExperimentsTable - sortable, paginated, actions
    6. QuickActions - buttons for new simulation, explore, lab, examples
    
    All data from experiment store (localStorage/IndexedDB).
    Real-time updates when experiments complete.
    Framer Motion stagger animations.
  `, { label: 'overview-page' }),
  
  () => agent(`
    Create dashboard widgets/components.
    Files: src/components/dashboard/
    
    1. MetricCard.tsx - value, label, trend, icon, color
    2. ActivityFeed.tsx - timeline with timestamps, status badges
    3. DistributionDonut.tsx - Recharts donut with custom tooltip
    4. PerformanceScatter.tsx - log scale axes, hover details
    5. ExperimentTable.tsx - virtualized, sortable columns, row actions
    6. QuickActionCard.tsx - icon, title, description, click handler
    
    Export all from src/components/dashboard/index.ts
  `, { label: 'dashboard-widgets' }),
])

log('Dashboard phase complete')

phase('Core Pages')
const pages = await parallel([
  () => agent(`
    Create Simulation Studio page (main workspace).
    File: src/pages/Studio.tsx
    
    Three-panel layout:
    LEFT: VariableExplorer, ModelComponents, DistributionSelector, ParameterEditor
    CENTER: ModelConfiguration, ExpressionEditor, SimulationVisualization, ExecutionProgress
    RIGHT: SimulationSettings, IterationConfig, SeedConfig, SamplingMethod, ConfidenceLevel, OutputConfig
    
    Features:
    - Add/remove random variables
    - Select distribution, configure parameters
    - Define deterministic parameters
    - Write mathematical expressions
    - Configure simulation (iterations, seed, sampling, confidence)
    - Run/pause/cancel/reset
    - Live progress and convergence chart
    - Results panel with statistics
    
    Use PanelLayout with resizable panels.
    Connect to simulation engine.
  `, { label: 'studio-page' }),
  
  () => agent(`
    Create Distribution Explorer page.
    File: src/pages/Distributions.tsx
    
    Layout:
    LEFT: Category tabs (Continuous, Discrete), distribution list
    CENTER: PDF/PMF chart, CDF chart, parameter sliders
    RIGHT: Statistical properties, mathematical definition, formulas, examples
    
    Features:
    - Click distribution to explore
    - Live parameter adjustment with sliders/inputs
    - Real-time chart updates
    - Show mathematical formulas (LaTeX via KaTeX)
    - Generate samples and compare histogram to theoretical
    - Copy parameter config to studio
  `, { label: 'distributions-page' }),
  
  () => agent(`
    Create Probability Lab page.
    File: src/pages/Lab.tsx
    
    Experiments:
    1. Law of Large Numbers - sample mean convergence
    2. Central Limit Theorem - sampling distribution of mean
    3. Buffon's Needle - π estimation
    4. Birthday Paradox - collision probability
    5. Gambler's Ruin - random walk with boundaries
    6. Monty Hall - switching vs staying
    7. Random Walk - 1D/2D visualization
    8. Coupon Collector - expected samples
    
    Each experiment:
    - Interactive parameters
    - Run simulation
    - Show theoretical vs empirical
    - Mathematical explanation (collapsible)
    - Visualization
    - Interpretation
  `, { label: 'lab-page' }),
  
  () => agent(`
    Create Risk Analysis page.
    File: src/pages/Risk.tsx
    
    Modules:
    1. Monte Carlo Risk Modeling - define uncertain inputs, compute output distribution
    2. VaR Calculator - historical quantile VaR, configurable confidence
    3. CVaR/Expected Shortfall - tail expectation
    4. Scenario Analysis - base/optimistic/pessimistic/custom
    5. Tail Risk Visualization - extreme outcomes, quantile thresholds
    6. Probability of Exceedance - threshold probability with uncertainty
    
    Features:
    - Import from studio experiment
    - Configure risk parameters
    - Run simulation
    - Visualize risk metrics
    - Export risk report
  `, { label: 'risk-page' }),
  
  () => agent(`
    Create Sensitivity Analysis page.
    File: src/pages/Sensitivity.tsx
    
    Features:
    - One-at-a-time sensitivity
    - Tornado charts
    - Correlation analysis (Pearson, Spearman)
    - Rank correlation
    - Parameter importance ranking
    - Variance-based indices (Sobol) if implemented
    
    UI:
    - Select output variable
    - Configure input perturbations
    - Run sensitivity analysis
    - Display tornado chart
    - Show correlation matrix
    - Export results
  `, { label: 'sensitivity-page' }),
  
  () => agent(`
    Create Experiment History page.
    File: src/pages/History.tsx
    
    Features:
    - List all saved experiments
    - Search/filter by name, tags, date
    - Sort by date, name, iterations, status
    - Experiment cards with preview
    - Actions: open, duplicate, rename, delete, export, compare
    - Bulk actions
    - Experiment comparison view (select 2+)
    
    Comparison view:
    - Side-by-side metrics
    - Distribution overlay
    - Convergence comparison
    - Statistical tests
  `, { label: 'history-page' }),
  
  () => agent(`
    Create Settings page.
    File: src/pages/Settings.tsx
    
    Sections:
    1. Appearance - theme, font size, density
    2. Simulation Defaults - iterations, confidence, sampling, batch size
    3. Chart Defaults - colors, animations, tooltips
    4. Number Format - decimals, thousands separator, scientific notation
    5. Computational - max iterations, memory limit, worker settings
    6. Data - persistence, auto-save, export format
    7. Advanced - debug mode, log level, seed behavior
    
    Persist to localStorage.
    Apply settings globally via context.
  `, { label: 'settings-page' }),
])

log('Core Pages phase complete')
log('All UI foundation phases complete!')