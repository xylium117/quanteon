import { create } from "zustand";
import { persist, createJSONStorage } from "zustand/middleware";

export type ViewMode =
  | "overview"
  | "studio"
  | "distributions"
  | "lab"
  | "risk"
  | "sensitivity"
  | "history"
  | "docs"
  | "settings";

export interface PanelSizes {
  left: number;
  center: number;
  right: number;
}

export interface NavigationState {
  currentView: ViewMode;
  sidebarCollapsed: boolean;
  panelSizes: PanelSizes;
  workspace: string;
  experiment: string | null;
  commandPaletteOpen: boolean;
  recentExperiments: string[];

  // Actions
  setView: (view: ViewMode) => void;
  toggleSidebar: () => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
  setPanelSizes: (sizes: Partial<PanelSizes>) => void;
  setWorkspace: (workspace: string) => void;
  setExperiment: (experiment: string | null) => void;
  setCommandPaletteOpen: (open: boolean) => void;
  addRecentExperiment: (experimentId: string) => void;
  reset: () => void;
}

const defaultPanelSizes: PanelSizes = {
  left: 280,
  center: 0, // flex: 1
  right: 320,
};

const initialState = {
  currentView: "overview" as ViewMode,
  sidebarCollapsed: false,
  panelSizes: defaultPanelSizes,
  workspace: "Quanteon Lab",
  experiment: null as string | null,
  commandPaletteOpen: false,
  recentExperiments: [] as string[],
};

export const useNavigationStore = create<NavigationState>()(
  persist(
    (set) => ({
      ...initialState,
      setView: (view: ViewMode) => set({ currentView: view }),
      toggleSidebar: () =>
        set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
      setSidebarCollapsed: (collapsed: boolean) =>
        set({ sidebarCollapsed: collapsed }),
      setPanelSizes: (sizes: Partial<PanelSizes>) =>
        set((state) => ({
          panelSizes: { ...state.panelSizes, ...sizes },
        })),
      setWorkspace: (workspace: string) => set({ workspace }),
      setExperiment: (experiment: string | null) => set({ experiment }),
      setCommandPaletteOpen: (open: boolean) =>
        set({ commandPaletteOpen: open }),
      addRecentExperiment: (experimentId: string) =>
        set((state) => {
          const filtered = state.recentExperiments.filter(
            (id) => id !== experimentId,
          );
          return {
            recentExperiments: [experimentId, ...filtered].slice(0, 10),
          };
        }),
      reset: () => set(initialState),
    }),
    {
      name: "quanteon-navigation",
      storage: createJSONStorage(() => localStorage),
      partialize: (state) => ({
        sidebarCollapsed: state.sidebarCollapsed,
        panelSizes: state.panelSizes,
        workspace: state.workspace,
        recentExperiments: state.recentExperiments,
      }),
    },
  ),
);

// Selectors for common use cases
export const useCurrentView = () =>
  useNavigationStore((state) => state.currentView);
export const useSidebarCollapsed = () =>
  useNavigationStore((state) => state.sidebarCollapsed);
export const usePanelSizes = () =>
  useNavigationStore((state) => state.panelSizes);
export const useWorkspace = () =>
  useNavigationStore((state) => state.workspace);
export const useExperiment = () =>
  useNavigationStore((state) => state.experiment);
export const useCommandPaletteOpen = () =>
  useNavigationStore((state) => state.commandPaletteOpen);
export const useRecentExperiments = () =>
  useNavigationStore((state) => state.recentExperiments);

// Action hooks
export const useSetView = () => useNavigationStore((state) => state.setView);
export const useToggleSidebar = () =>
  useNavigationStore((state) => state.toggleSidebar);
export const useSetSidebarCollapsed = () =>
  useNavigationStore((state) => state.setSidebarCollapsed);
export const useSetPanelSizes = () =>
  useNavigationStore((state) => state.setPanelSizes);
export const useSetWorkspace = () =>
  useNavigationStore((state) => state.setWorkspace);
export const useSetExperiment = () =>
  useNavigationStore((state) => state.setExperiment);
export const useSetCommandPaletteOpen = () =>
  useNavigationStore((state) => state.setCommandPaletteOpen);
export const useAddRecentExperiment = () =>
  useNavigationStore((state) => state.addRecentExperiment);
