import React, { useState } from "react";
import { Analytics } from "@vercel/analytics/react";
import { SpeedInsights } from "@vercel/speed-insights/react";
import {
  SimulationProvider,
  useSimulation,
  useNavigationStore,
  useSidebarCollapsed,
  useCommandPaletteOpen,
  useSetCommandPaletteOpen,
  useQuanteonTheme,
  Sidebar,
  TopNavbar,
  CommandPalette,
  useGlobalShortcuts,
} from "@quanteon/ui";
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
} from "./pages";

const AppContent: React.FC = () => {
  const {
    activeView,
    setActiveView,
    model,
    status,
    runSimulation,
    pauseSimulation,
    resumeSimulation,
    cancelSimulation,
    resetSimulation,
    settings,
  } = useSimulation();

  // Initialize persisted neon glass theme on document root
  useQuanteonTheme();

  const [mobileNavOpen, setMobileNavOpen] = useState(false);
  const isSidebarCollapsed = useSidebarCollapsed();
  const setIsSidebarCollapsed = useNavigationStore(
    (state) => state.setSidebarCollapsed,
  );
  const commandPaletteOpen = useCommandPaletteOpen();
  const setCommandPaletteOpen = useSetCommandPaletteOpen();

  // Register global keyboard shortcuts
  useGlobalShortcuts();

  return (
    <div
      className={`ambient-mesh-bg flex h-screen w-screen overflow-hidden text-quanteon-text-primary ${settings.theme === "light" ? "light-mode" : ""}`}
    >
      {/* Responsive Glassmorphic Sidebar / Mobile Drawer */}
      <Sidebar
        activeView={activeView}
        onViewChange={(view) => {
          setActiveView(view);
          setMobileNavOpen(false);
        }}
        collapsed={isSidebarCollapsed}
        onCollapseChange={setIsSidebarCollapsed}
        mobileOpen={mobileNavOpen}
        onMobileOpenChange={setMobileNavOpen}
        workspaceName="Quanteon Lab"
        experimentName={model.name}
      />

      {/* Main Content Area */}
      <div className="flex flex-1 flex-col min-w-0 overflow-hidden">
        {/* Glassmorphic Top Navbar */}
        <TopNavbar
          workspaceName="Quanteon Lab"
          experimentName={model.name}
          simulationStatus={status}
          activeView={activeView}
          onViewChange={setActiveView}
          onRunSimulation={runSimulation}
          onPauseSimulation={pauseSimulation}
          onResumeSimulation={resumeSimulation}
          onCancelSimulation={cancelSimulation}
          onResetSimulation={resetSimulation}
          onOpenSearch={() => setCommandPaletteOpen(true)}
          onToggleMobileMenu={() => setMobileNavOpen((prev) => !prev)}
        />

        {/* Dynamic Route View */}
        <main className="flex-1 overflow-y-auto overflow-x-hidden px-3 py-4 sm:px-6 sm:py-6">
          <div className="mx-auto w-full max-w-[1600px]">
            {activeView === "overview" && <OverviewPage />}
            {activeView === "studio" && <SimulationStudioPage />}
            {activeView === "distributions" && <DistributionExplorerPage />}
            {activeView === "lab" && <ProbabilityLabPage />}
            {activeView === "risk" && <RiskAnalysisPage />}
            {activeView === "sensitivity" && <SensitivityAnalysisPage />}
            {activeView === "history" && <ExperimentHistoryPage />}
            {activeView === "docs" && <DocumentationPage />}
            {activeView === "settings" && <SettingsPage />}
          </div>
        </main>
      </div>

      {/* Floating Glass Command Palette (Cmd+K) */}
      {commandPaletteOpen && (
        <CommandPalette
          isOpen={commandPaletteOpen}
          onClose={() => setCommandPaletteOpen(false)}
          activeView={activeView}
          onViewChange={(view) => {
            setActiveView(view);
            setCommandPaletteOpen(false);
          }}
          workspaceName="Quanteon Lab"
          experimentName={model.name}
          simulationStatus={status}
        />
      )}
    </div>
  );
};

export default function App() {
  return (
    <SimulationProvider>
      <AppContent />
      <Analytics />
      <SpeedInsights />
    </SimulationProvider>
  );
}
