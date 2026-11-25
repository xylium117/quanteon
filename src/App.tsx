import React, { useState } from 'react';
import { SimulationProvider, useSimulation } from './store/SimulationContext';
import { Sidebar } from './components/layout/Sidebar';
import { TopNavbar } from './components/navigation/TopNavbar';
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
} from './pages';
import { Search, X } from 'lucide-react';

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

  const [isSidebarCollapsed, setIsSidebarCollapsed] = useState(false);
  const [isSearchOpen, setIsSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');

  // Global search shortcut Cmd+K / Ctrl+K
  React.useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setIsSearchOpen((prev) => !prev);
      }
      if (e.key === 'Escape' && isSearchOpen) {
        setIsSearchOpen(false);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isSearchOpen]);

  // Search filtered results
  const searchResults = savedExperiments.filter((exp) => {
    const q = searchQuery.toLowerCase();
    return (
      exp.model.name.toLowerCase().includes(q) ||
      exp.model.description.toLowerCase().includes(q)
    );
  });

  return (
    <div className={`flex h-screen w-screen overflow-hidden bg-quanteon-bg text-quanteon-text-primary ${settings.theme === 'light' ? 'light-mode' : ''}`}>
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
          onOpenSearch={() => setIsSearchOpen(true)}
        />

        {/* Dynamic Route View */}
        <div className="flex-1 overflow-y-auto bg-quanteon-bg">
          {activeView === 'overview' && <OverviewPage />}
          {activeView === 'studio' && <SimulationStudioPage />}
          {activeView === 'distributions' && <DistributionExplorerPage />}
          {activeView === 'lab' && <ProbabilityLabPage />}
          {activeView === 'risk' && <RiskAnalysisPage />}
          {activeView === 'sensitivity' && <SensitivityAnalysisPage />}
          {activeView === 'history' && <ExperimentHistoryPage />}
          {activeView === 'docs' && <DocumentationPage />}
          {activeView === 'settings' && <SettingsPage />}
        </div>
      </div>

      {/* Quick Command Launcher (Cmd+K Modal) */}
      {isSearchOpen && (
        <div className="fixed inset-0 z-50 flex items-start justify-center pt-24 bg-black/60 backdrop-blur-sm p-4">
          <div className="w-full max-w-lg rounded-2xl bg-quanteon-bg-elevated border border-quanteon-border shadow-2xl overflow-hidden flex flex-col">
            <div className="flex items-center gap-3 px-4 py-3 border-b border-quanteon-border">
              <Search className="h-4 w-4 text-quanteon-text-secondary" />
              <input
                type="text"
                autoFocus
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search models, experiments, or views..."
                className="flex-1 bg-transparent text-sm text-quanteon-text-primary focus:outline-none"
              />
              <button
                type="button"
                onClick={() => setIsSearchOpen(false)}
                className="p-1 hover:text-quanteon-error transition-colors"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="p-3 flex flex-col gap-1 max-h-80 overflow-y-auto">
              <span className="text-[10px] font-semibold uppercase text-quanteon-text-secondary px-2">
                Quick Navigation
              </span>
              {[
                { view: 'overview', label: 'Overview Dashboard' },
                { view: 'studio', label: 'Simulation Studio' },
                { view: 'distributions', label: 'Distribution Explorer' },
                { view: 'lab', label: 'Probability Lab' },
                { view: 'risk', label: 'Risk Analysis' },
                { view: 'sensitivity', label: 'Sensitivity Analysis' },
                { view: 'history', label: 'Experiment History' },
                { view: 'docs', label: 'Documentation' },
              ].map((item) => (
                <button
                  key={item.view}
                  type="button"
                  onClick={() => {
                    setActiveView(item.view as any);
                    setIsSearchOpen(false);
                  }}
                  className="flex items-center justify-between p-2 rounded-lg text-xs hover:bg-quanteon-bg transition-colors text-left"
                >
                  <span className="text-quanteon-text-primary font-medium">{item.label}</span>
                  <span className="text-[10px] text-quanteon-text-secondary font-mono">View</span>
                </button>
              ))}

              {searchResults.length > 0 && (
                <>
                  <span className="text-[10px] font-semibold uppercase text-quanteon-text-secondary px-2 pt-2">
                    Stored Experiments ({searchResults.length})
                  </span>
                  {searchResults.slice(0, 5).map((exp) => (
                    <button
                      key={exp.id}
                      type="button"
                      onClick={() => {
                        loadExperiment(exp);
                        setActiveView('studio');
                        setIsSearchOpen(false);
                      }}
                      className="flex items-center justify-between p-2 rounded-lg text-xs hover:bg-quanteon-bg transition-colors text-left"
                    >
                      <div className="flex flex-col">
                        <span className="text-quanteon-text-primary font-medium">{exp.model.name}</span>
                        <span className="text-[10px] text-quanteon-text-secondary truncate max-w-sm">
                          {exp.model.description}
                        </span>
                      </div>
                      <span className="text-[10px] text-quanteon-primary font-mono">Load</span>
                    </button>
                  ))}
                </>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

export default function App() {
  return (
    <SimulationProvider>
      <AppContent />
    </SimulationProvider>
  );
}
