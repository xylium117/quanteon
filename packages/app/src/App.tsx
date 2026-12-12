import React, { useEffect, useRef, useState } from "react";
import { Analytics } from "@vercel/analytics/react";
import { SpeedInsights } from "@vercel/speed-insights/react";
import { AnimatePresence, motion } from "framer-motion";
import {
  LayoutDashboard,
  FlaskConical,
  BarChart3,
  Layers,
  Shield,
  GitCompare,
  History,
  BookOpen,
  Settings,
  Briefcase,
  Activity,
  Database,
  Atom,
  Cpu,
  Menu,
  X,
  Search,
  Play,
  ChevronLeft,
  ChevronRight,
  Sparkles,
} from "lucide-react";
import { SimulationProvider, useSimulation } from "@quanteon/ui";
import {
  OverviewPage,
  SimulationStudioPage,
  DistributionExplorerPage,
  ProbabilityLabPage,
  RiskAnalysisPage,
  SensitivityAnalysisPage,
  ExperimentHistoryPage,
  DocumentationPage,
  SettingsPage,
  PortfolioOptimizerPage,
  BacktestLabPage,
  MarketDataFabricPage,
  ResearchLabPage,
  ComputeAcceleratorPage,
} from "./pages";
import {
  ThemeButton,
  ThemePickerModal,
  useQuanteonAppTheme,
} from "./components/ThemeModal";
import { CommandModal, type NavItemDef } from "./components/CommandModal";
import { NeonButton } from "./components/GlassPrimitives";

const NAV_ITEMS: NavItemDef[] = [
  // Core Studio (all 9 original views)
  {
    id: "overview",
    label: "Overview",
    group: "Core Studio",
    description: "Unified executive dashboard across all 6 backend engines",
    icon: LayoutDashboard,
  },
  {
    id: "studio",
    label: "Simulation Studio",
    group: "Core Studio",
    description: "Monte Carlo & Quasi-MC modeling with floating variable editor",
    icon: FlaskConical,
  },
  {
    id: "distributions",
    label: "Distributions",
    group: "Core Studio",
    description: "Interactive PDF/CDF explorer for 15+ probability families",
    icon: BarChart3,
  },
  {
    id: "lab",
    label: "Probability Lab",
    group: "Core Studio",
    description: "LLN, CLT, Random Walk, and Monty Hall stochastic labs",
    icon: Layers,
  },
  {
    id: "risk",
    label: "Risk Analysis",
    group: "Core Studio",
    description: "VaR, CVaR (Expected Shortfall), and tail exceedance analytics",
    icon: Shield,
  },
  {
    id: "sensitivity",
    label: "Sensitivity",
    group: "Core Studio",
    description: "OAT Tornado shocks and Pearson/Spearman variance attribution",
    icon: GitCompare,
  },
  {
    id: "history",
    label: "History",
    group: "Core Studio",
    description: "Saved experiments, JSON export, and side-by-side comparison",
    icon: History,
  },
  {
    id: "docs",
    label: "Docs",
    group: "Core Studio",
    description: "Scientific architecture reference and package guide",
    icon: BookOpen,
  },
  {
    id: "settings",
    label: "Settings",
    group: "Core Studio",
    description: "Neon glass themes, engine defaults, and local storage",
    icon: Settings,
  },
  // Quant Engines (5 new backend workbenches)
  {
    id: "portfolio",
    label: "Portfolio & Risk Premia",
    group: "Quant Engines",
    description: "Multi-factor optimizer, Risk Parity, ERC, and rolling backtest",
    icon: Briefcase,
    badge: "CORE",
  },
  {
    id: "backtest",
    label: "Backtest & Execution",
    group: "Quant Engines",
    description: "Almgren-Chriss liquidation, L2 OrderBook, and strategy replay",
    icon: Activity,
    badge: "EXEC",
  },
  {
    id: "data",
    label: "Market Data Fabric",
    group: "Quant Engines",
    description: "GBM/Heston/Merton/Hawkes generators, FeatureStore & 7 providers",
    icon: Database,
    badge: "DATA",
  },
  {
    id: "research",
    label: "Research Lab",
    group: "Quant Engines",
    description: "SM-rBergomi, Path Signatures, FNO/Neural SDE, SQA & Causal DAG",
    icon: Atom,
    badge: "NEW",
  },
  {
    id: "compute",
    label: "GPU & Compute",
    group: "Quant Engines",
    description: "WebGPU WGSL dispatch & parallel Monte Carlo kernel benchmark",
    icon: Cpu,
    badge: "GPU",
  },
];

const AppShell: React.FC = () => {
  const { activeView, setActiveView, model, status, runSimulation } =
    useSimulation();
  const { theme, setTheme, currentTheme } = useQuanteonAppTheme();

  const [collapsed, setCollapsed] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const [themeModalOpen, setThemeModalOpen] = useState(false);
  const [cmdOpen, setCmdOpen] = useState(false);

  // Smooth 60fps interpolated progress bar along bottom edge of top navbar
  const [displayProgress, setDisplayProgress] = useState(0);
  const [barVisible, setBarVisible] = useState(false);
  const targetProgressRef = useRef(0);

  useEffect(() => {
    if (status.state === "running") {
      setBarVisible(true);
      targetProgressRef.current = Math.max(status.progress, 4);
    } else if (status.state === "completed") {
      targetProgressRef.current = 100;
      const t = window.setTimeout(() => {
        setBarVisible(false);
        setDisplayProgress(0);
        targetProgressRef.current = 0;
      }, 650);
      return () => window.clearTimeout(t);
    } else if (status.state === "idle" || status.state === "cancelled" || status.state === "error") {
      setBarVisible(false);
      setDisplayProgress(0);
      targetProgressRef.current = 0;
    }
  }, [status.state, status.progress]);

  useEffect(() => {
    if (!barVisible) return;
    let rafId = 0;
    const tick = () => {
      setDisplayProgress((prev) => {
        // Gently creep forward between backend progress ticks while running so it never feels stalled or jumpy
        if (status.state === "running" && targetProgressRef.current < 94) {
          targetProgressRef.current = Math.min(94, targetProgressRef.current + 0.18);
        }
        const target = targetProgressRef.current;
        const diff = target - prev;
        if (Math.abs(diff) < 0.08) return target;
        return prev + diff * 0.14;
      });
      rafId = window.requestAnimationFrame(tick);
    };
    rafId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(rafId);
  }, [barVisible, status.state]);

  // Global Cmd+K / Ctrl+K shortcut
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCmdOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const currentItem =
    NAV_ITEMS.find((i) => i.id === activeView) ?? NAV_ITEMS[0]!;

  const coreNav = NAV_ITEMS.filter((i) => i.group === "Core Studio");
  const engineNav = NAV_ITEMS.filter((i) => i.group === "Quant Engines");

  const renderSidebarLinks = (isCompact: boolean) => (
    <div className="flex flex-col gap-5 py-2">
      <div>
        {!isCompact && (
          <div className="mb-1.5 px-3 text-[10px] font-bold uppercase tracking-widest text-[var(--q-text-dim)]">
            Quant Engines
          </div>
        )}
        <div className="flex flex-col gap-1">
          {engineNav.map((item) => {
            const Icon = item.icon;
            const active = item.id === activeView;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  setActiveView(item.id);
                  setMobileOpen(false);
                }}
                title={isCompact ? item.label : undefined}
                className={`group flex items-center justify-between gap-2.5 rounded-xl px-3 py-2 text-xs font-medium transition-all cursor-pointer ${
                  active
                    ? "bg-[color-mix(in_srgb,var(--q-primary)_16%,transparent)] text-[var(--q-primary)] border border-[color-mix(in_srgb,var(--q-primary)_40%,transparent)] q-neon-glow"
                    : "border border-transparent text-[var(--q-text-muted)] hover:bg-white/5 hover:text-[var(--q-text)]"
                }`}
              >
                <span className="flex items-center gap-2.5 min-w-0">
                  <Icon className="h-4 w-4 shrink-0" />
                  {!isCompact && <span className="truncate">{item.label}</span>}
                </span>
                {!isCompact && item.badge && (
                  <span className="rounded-md bg-[color-mix(in_srgb,var(--q-primary)_16%,transparent)] px-1.5 py-0.5 font-mono text-[9px] font-bold text-[var(--q-primary)]">
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </div>

      <div>
        {!isCompact && (
          <div className="mb-1.5 px-3 text-[10px] font-bold uppercase tracking-widest text-[var(--q-text-dim)]">
            Core Studio
          </div>
        )}
        <div className="flex flex-col gap-1">
          {coreNav.map((item) => {
            const Icon = item.icon;
            const active = item.id === activeView;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  setActiveView(item.id);
                  setMobileOpen(false);
                }}
                title={isCompact ? item.label : undefined}
                className={`flex items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium transition-all cursor-pointer ${
                  active
                    ? "bg-[color-mix(in_srgb,var(--q-primary)_16%,transparent)] text-[var(--q-primary)] border border-[color-mix(in_srgb,var(--q-primary)_40%,transparent)] q-neon-glow"
                    : "border border-transparent text-[var(--q-text-muted)] hover:bg-white/5 hover:text-[var(--q-text)]"
                }`}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!isCompact && <span className="truncate">{item.label}</span>}
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );

  return (
    <div className="q-mesh-bg flex h-screen w-screen overflow-hidden text-[var(--q-text)]">
      {/* Desktop Glassmorphic Sidebar */}
      <aside
        className={`q-glass-elevated hidden lg:flex h-full flex-col border-r border-[var(--q-border)] transition-all duration-200 shrink-0 ${
          collapsed ? "w-[70px]" : "w-[258px]"
        }`}
      >
        <div className="flex h-16 items-center justify-between border-b border-[var(--q-border)] px-3.5">
          {!collapsed && (
            <button
              type="button"
              onClick={() => setActiveView("overview")}
              className="flex items-center gap-2.5 text-left cursor-pointer"
            >
              <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-[var(--q-primary)] text-slate-950 q-neon-glow">
                <Sparkles className="h-4 w-4" />
              </div>
              <div>
                <div className="text-sm font-extrabold tracking-wider text-[var(--q-text)]">
                  QUANTEON
                </div>
                <div className="font-mono text-[10px] text-[var(--q-primary)]">
                  QUANT STUDIO v2
                </div>
              </div>
            </button>
          )}
          <button
            type="button"
            onClick={() => setCollapsed((c) => !c)}
            aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
            className="mx-auto lg:mx-0 flex h-8 w-8 items-center justify-center rounded-xl border border-[var(--q-border)] text-[var(--q-text-muted)] hover:border-[var(--q-primary)] hover:text-[var(--q-text)] transition-colors cursor-pointer"
          >
            {collapsed ? (
              <ChevronRight className="h-4 w-4" />
            ) : (
              <ChevronLeft className="h-4 w-4" />
            )}
          </button>
        </div>

        <nav className="flex-1 overflow-y-auto px-2.5 py-2" aria-label="Primary navigation">
          {renderSidebarLinks(collapsed)}
        </nav>
      </aside>

      {/* Mobile Slide-Over Floating Rounded Glass Drawer */}
      <AnimatePresence>
        {mobileOpen && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed inset-0 z-40 flex lg:hidden bg-black/65 backdrop-blur-sm p-2.5"
            onClick={() => setMobileOpen(false)}
          >
            <motion.aside
              initial={{ x: -290, opacity: 0.7 }}
              animate={{ x: 0, opacity: 1 }}
              exit={{ x: -290, opacity: 0.7 }}
              transition={{ type: "spring", stiffness: 360, damping: 32 }}
              className="q-glass-modal flex h-full w-72 flex-col rounded-3xl border border-[var(--q-border-strong)] overflow-hidden shadow-2xl"
              onClick={(e) => e.stopPropagation()}
            >
              <div
                className="pointer-events-none absolute inset-x-0 top-0 h-[1.5px]"
                style={{
                  background:
                    "linear-gradient(90deg, transparent, var(--q-primary), var(--q-accent), transparent)",
                }}
              />
              <div className="flex h-16 items-center justify-between border-b border-[var(--q-border)] px-4">
                <div className="flex items-center gap-2.5">
                  <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-[var(--q-primary)] text-slate-950 q-neon-glow">
                    <Sparkles className="h-4 w-4" />
                  </div>
                  <span className="text-sm font-extrabold tracking-wider">QUANTEON</span>
                </div>
                <button
                  type="button"
                  onClick={() => setMobileOpen(false)}
                  aria-label="Close navigation menu"
                  className="flex h-8 w-8 items-center justify-center rounded-xl border border-[var(--q-border)] text-[var(--q-text-muted)] hover:border-[var(--q-primary)] hover:text-[var(--q-text)] transition-colors cursor-pointer"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
              <nav className="flex-1 overflow-y-auto px-3 py-2">
                {renderSidebarLinks(false)}
              </nav>
            </motion.aside>
          </motion.div>
        )}
      </AnimatePresence>

      {/* Main Column */}
      <div className="flex flex-1 flex-col min-w-0 overflow-hidden">
        {/* Top Glassmorphic Bar */}
        <header className="q-glass-elevated sticky top-0 z-30 flex h-16 items-center justify-between gap-3 border-b border-[var(--q-border)] px-3 sm:px-6 shrink-0">
          <div className="flex items-center gap-2.5 min-w-0">
            <button
              type="button"
              onClick={() => setMobileOpen(true)}
              aria-label="Open navigation menu"
              className="flex lg:hidden h-9 w-9 items-center justify-center rounded-xl border border-[var(--q-border)] text-[var(--q-text-muted)] hover:border-[var(--q-primary)] hover:text-[var(--q-text)] cursor-pointer"
            >
              <Menu className="h-4 w-4" />
            </button>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <span className="text-sm font-bold text-[var(--q-text)] truncate">
                  {currentItem.label}
                </span>
                <span className="hidden sm:inline-flex rounded-full border border-[var(--q-border)] px-2 py-0.5 font-mono text-[10px] text-[var(--q-primary)]">
                  {currentItem.group}
                </span>
              </div>
              <div className="hidden md:block text-[11px] text-[var(--q-text-muted)] truncate">
                Active Model: {model.name}
              </div>
            </div>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={() => setCmdOpen(true)}
              className="q-glass hidden md:inline-flex items-center gap-2 rounded-xl px-3 py-1.5 text-xs text-[var(--q-text-muted)] hover:border-[var(--q-primary)] hover:text-[var(--q-text)] transition-all cursor-pointer"
            >
              <Search className="h-3.5 w-3.5 text-[var(--q-primary)]" />
              <span>Jump to engine...</span>
              <kbd className="rounded bg-white/10 px-1.5 py-0.5 font-mono text-[10px]">
                ⌘K
              </kbd>
            </button>

            <ThemeButton
              currentTheme={currentTheme}
              onClick={() => setThemeModalOpen(true)}
            />

            <NeonButton
              size="sm"
              onClick={runSimulation}
              disabled={status.state === "running"}
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              <span className="hidden sm:inline">
                {status.state === "running"
                  ? `${Math.round(displayProgress)}%`
                  : "Simulate"}
              </span>
            </NeonButton>
          </div>

          {/* Smooth 60fps Simulation Progress Bar along the bottom edge of the Top Bar */}
          <div
            aria-hidden="true"
            className={`pointer-events-none absolute inset-x-0 bottom-0 h-[3px] overflow-hidden transition-opacity duration-300 ${
              barVisible ? "opacity-100" : "opacity-0"
            }`}
          >
            <div
              className="h-full rounded-r-full"
              style={{
                width: `${Math.min(100, Math.max(0, displayProgress))}%`,
                background:
                  "linear-gradient(90deg, var(--q-accent), var(--q-primary), var(--q-secondary))",
                boxShadow:
                  "0 0 12px rgba(var(--q-primary-rgb), 0.9), 0 0 4px rgba(var(--q-secondary-rgb), 0.7)",
              }}
            />
          </div>
        </header>

        {/* Scrollable Workspace Content */}
        <main className="flex-1 overflow-y-auto overflow-x-hidden px-3 py-4 sm:px-6 sm:py-6">
          <div className="mx-auto w-full max-w-[1540px]">
            {activeView === "overview" && <OverviewPage />}
            {activeView === "studio" && <SimulationStudioPage />}
            {activeView === "distributions" && <DistributionExplorerPage />}
            {activeView === "lab" && <ProbabilityLabPage />}
            {activeView === "risk" && <RiskAnalysisPage />}
            {activeView === "sensitivity" && <SensitivityAnalysisPage />}
            {activeView === "history" && <ExperimentHistoryPage />}
            {activeView === "docs" && <DocumentationPage />}
            {activeView === "settings" && (
              <SettingsPage activeTheme={theme} onThemeChange={setTheme} />
            )}
            {activeView === "portfolio" && <PortfolioOptimizerPage />}
            {activeView === "backtest" && <BacktestLabPage />}
            {activeView === "data" && <MarketDataFabricPage />}
            {activeView === "research" && <ResearchLabPage />}
            {activeView === "compute" && <ComputeAcceleratorPage />}
          </div>
        </main>
      </div>

      {/* Floating Glass Modals */}
      <ThemePickerModal
        open={themeModalOpen}
        onClose={() => setThemeModalOpen(false)}
        theme={theme}
        onSelect={setTheme}
      />
      <CommandModal
        open={cmdOpen}
        onClose={() => setCmdOpen(false)}
        items={NAV_ITEMS}
        activeView={activeView}
        onSelect={setActiveView}
      />
    </div>
  );
};

export default function App() {
  return (
    <SimulationProvider>
      <AppShell />
      <Analytics />
      <SpeedInsights />
    </SimulationProvider>
  );
}
