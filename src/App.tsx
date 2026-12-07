import React from "react";
import { Analytics } from "@vercel/analytics/react";
import { SpeedInsights } from "@vercel/speed-insights/react";
import { SimulationProvider, useSimulation } from "./store/SimulationContext";
import {
  useNavigationStore,
  useSidebarCollapsed,
  useCommandPaletteOpen,
  useSetCommandPaletteOpen,
} from "./store/navigation";
import { Sidebar } from "./components/layout/Sidebar";
import { TopNavbar } from "./components/navigation/TopNavbar";
import { CommandPalette } from "./components/dashboard";
import { useGlobalShortcuts } from "./hooks/useKeyboardShortcuts";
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
    savedExperiments,
    loadExperiment,
    settings,
  } = useSimulation();

  const isSidebarCollapsed = useSidebarCollapsed();
  const setIsSidebarCollapsed = useNavigationStore(
    (state) => state.setSidebarCollapsed,
  );
  const setCommandPaletteOpen = useSetCommandPaletteOpen();

  // Register global keyboard shortcuts
  useGlobalShortcuts();

  return (
    <div
      className={`flex h-screen w-screen overflow-hidden bg-quanteon-bg text-quanteon-text-primary ${settings.theme === "light" ? "light-mode" : ""}`}
    >
      {/* Sidebar Navigation */}
      <Sidebar
        activeView={activeView}
        onViewChange={setActiveView}
        collapsed={isSidebarCollapsed}
        onCollapseChange={setIsSidebarCollapsed}
        workspaceName="Quanteon Lab"
        experimentName={model.name}
      />

      {/* Main Content Area */}
      <div className="flex flex-1 flex-col overflow-hidden">
        {/* Top Navbar */}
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
        />

        {/* Dynamic Route View */}
        <div className="flex-1 overflow-y-auto bg-quanteon-bg">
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
      </div>

      {/* Command Palette (Cmd+K) */}
      <CommandPalette />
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
