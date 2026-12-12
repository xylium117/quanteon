import {
  useState,
  useEffect,
  useRef,
  useCallback,
  useLayoutEffect,
} from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  Home,
  FlaskConical,
  BarChart3,
  Layers,
  Activity,
  History,
  BookOpen,
  Settings,
  ChevronLeft,
  ChevronRight,
  Menu,
  X,
  FolderGit2,
  GitBranch,
  Plus,
  Search,
  User,
  Bell,
  Moon,
  Sun,
  LayoutDashboard,
  FileText,
  GitCompare,
  Database,
  Zap,
  HelpCircle,
} from "lucide-react";
import { clsx } from "clsx";
import { NavItem } from "../navigation/NavItem";
import { ViewMode } from "@quanteon/core";

interface NavItemConfig {
  id: ViewMode;
  label: string;
  icon: React.ReactNode;
  badge?: string | number;
  shortcut?: string;
}

const NAV_ITEMS: NavItemConfig[] = [
  {
    id: "overview",
    label: "Overview",
    icon: <LayoutDashboard className="w-5 h-5" />,
    shortcut: "1",
  },
  {
    id: "studio",
    label: "Studio",
    icon: <FlaskConical className="w-5 h-5" />,
    shortcut: "2",
  },
  {
    id: "distributions",
    label: "Distributions",
    icon: <BarChart3 className="w-5 h-5" />,
    shortcut: "3",
  },
  {
    id: "lab",
    label: "Lab",
    icon: <Layers className="w-5 h-5" />,
    shortcut: "4",
  },
  {
    id: "risk",
    label: "Risk",
    icon: <Activity className="w-5 h-5" />,
    shortcut: "5",
  },
  {
    id: "sensitivity",
    label: "Sensitivity",
    icon: <GitCompare className="w-5 h-5" />,
    shortcut: "6",
  },
  {
    id: "history",
    label: "History",
    icon: <History className="w-5 h-5" />,
    shortcut: "7",
  },
  {
    id: "docs",
    label: "Docs",
    icon: <BookOpen className="w-5 h-5" />,
    shortcut: "8",
  },
];

const BOTTOM_ITEMS: NavItemConfig[] = [
  { id: "settings", label: "Settings", icon: <Settings className="w-5 h-5" /> },
];

interface SidebarProps {
  /** Currently active view */
  activeView: ViewMode;
  /** Callback when view changes */
  onViewChange: (view: ViewMode) => void;
  /** Whether sidebar is collapsed */
  collapsed?: boolean;
  /** Callback when collapse state changes */
  onCollapseChange?: (collapsed: boolean) => void;
  /** Workspace name */
  workspaceName?: string;
  /** Experiment name */
  experimentName?: string;
  /** ClassName */
  className?: string;
  /** Auto-collapse on mobile breakpoint */
  autoCollapseMobile?: boolean;
  /** Breakpoint for auto-collapse (px) */
  mobileBreakpoint?: number;
  /** Controlled mobile drawer state */
  mobileOpen?: boolean;
  /** Callback when mobile drawer state changes */
  onMobileOpenChange?: (open: boolean) => void;
}

const STORAGE_KEY = "quanteon-sidebar";
const DEFAULT_MOBILE_BREAKPOINT = 1024; // lg breakpoint

export function Sidebar({
  activeView,
  onViewChange,
  collapsed = false,
  onCollapseChange,
  workspaceName = "Default Workspace",
  experimentName = "Untitled Experiment",
  className,
  autoCollapseMobile = true,
  mobileBreakpoint = DEFAULT_MOBILE_BREAKPOINT,
  mobileOpen,
  onMobileOpenChange,
}: SidebarProps) {
  const [internalMobileOpen, setInternalMobileOpen] = useState(false);
  const isMobileOpen = mobileOpen ?? internalMobileOpen;
  const setIsMobileOpen = useCallback(
    (open: boolean) => {
      setInternalMobileOpen(open);
      onMobileOpenChange?.(open);
    },
    [onMobileOpenChange],
  );
  const [hoveredItem, setHoveredItem] = useState<string | null>(null);
  const [isMobile, setIsMobile] = useState(false);
  const sidebarRef = useRef<HTMLDivElement>(null);
  const [mounted, setMounted] = useState(false);

  // Responsive breakpoint detection
  useLayoutEffect(() => {
    const checkMobile = () => {
      const mobile = window.innerWidth < mobileBreakpoint;
      setIsMobile(mobile);
      if (mobile && autoCollapseMobile && !collapsed) {
        onCollapseChange?.(true);
      }
    };
    checkMobile();
    window.addEventListener("resize", checkMobile);
    return () => window.removeEventListener("resize", checkMobile);
  }, [autoCollapseMobile, collapsed, mobileBreakpoint, onCollapseChange]);

  // Load persisted state
  useEffect(() => {
    setMounted(true);
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      try {
        const parsed = JSON.parse(saved);
        if (parsed.collapsed !== undefined && !isMobile) {
          onCollapseChange?.(parsed.collapsed);
        }
      } catch {
        // Ignore parse errors
      }
    }
  }, [onCollapseChange, isMobile]);

  // Save collapse state (only on desktop)
  useEffect(() => {
    if (!mounted || isMobile) return;
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ collapsed }));
  }, [collapsed, mounted, isMobile]);

  // Handle keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // Cmd/Ctrl + B to toggle sidebar
      if ((e.metaKey || e.ctrlKey) && e.key === "b") {
        e.preventDefault();
        onCollapseChange?.(!collapsed);
      }
      // Number keys 1-8 for navigation
      if (
        e.key >= "1" &&
        e.key <= "8" &&
        !(e.metaKey || e.ctrlKey || e.altKey)
      ) {
        const index = parseInt(e.key, 10) - 1;
        if (index < NAV_ITEMS.length) {
          e.preventDefault();
          onViewChange(NAV_ITEMS[index].id);
        }
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [collapsed, onCollapseChange, onViewChange]);

  // Close mobile sidebar on route change
  const handleItemClick = useCallback(
    (view: ViewMode) => {
      onViewChange(view);
      if (window.innerWidth < 1024) {
        setIsMobileOpen(false);
      }
    },
    [onViewChange],
  );

  const toggleCollapse = useCallback(() => {
    onCollapseChange?.(!collapsed);
  }, [collapsed, onCollapseChange]);

  if (!mounted) {
    return (
      <div
        ref={sidebarRef}
        className={clsx(
          "fixed left-0 top-0 z-40 h-full bg-quanteon-bg-elevated border-r border-quanteon-border transition-all duration-300 ease-in-out",
          collapsed ? "w-[64px]" : "w-[280px]",
          className,
        )}
        aria-label="Sidebar navigation"
      >
        <div className="flex flex-col h-full" />
      </div>
    );
  }

  return (
    <>
      {/* Mobile Overlay */}
      <AnimatePresence>
        {isMobileOpen && (
          <motion.div
            key="overlay"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.2 }}
            className="fixed inset-0 z-30 bg-black/60 backdrop-blur-sm lg:hidden"
            onClick={() => setIsMobileOpen(false)}
            aria-hidden="true"
          />
        )}
      </AnimatePresence>

      {/* Sidebar */}
      <motion.div
        ref={sidebarRef}
        initial={false}
        animate={{
          width: isMobile ? 272 : collapsed ? 68 : 272,
        }}
        transition={{ duration: 0.28, ease: "easeInOut" }}
        className={clsx(
          "fixed left-0 top-0 z-40 h-full glass-panel border-r border-quanteon-border/70 flex flex-col overflow-hidden transition-transform duration-300",
          isMobile && !isMobileOpen ? "-translate-x-full" : "translate-x-0",
          "lg:relative lg:z-auto lg:translate-x-0",
          className,
        )}
        role="navigation"
        aria-label="Main navigation"
      >
        {/* Header / Workspace Selector */}
        <div className="flex-shrink-0 p-4 border-b border-quanteon-border">
          <div className="flex items-center justify-between gap-2">
            {!collapsed && (
              <motion.div
                initial={{ opacity: 0, width: 0 }}
                animate={{ opacity: 1, width: "auto" }}
                exit={{ opacity: 0, width: 0 }}
                transition={{ duration: 0.2 }}
                className="flex-1 min-w-0"
              >
                <div className="flex items-center gap-2">
                  <FolderGit2 className="w-5 h-5 text-quanteon-primary" />
                  <span className="font-medium text-quanteon-text-primary truncate">
                    {workspaceName}
                  </span>
                </div>
                <div className="flex items-center gap-1 mt-1 text-xs text-quanteon-text-secondary">
                  <GitBranch className="w-3 h-3" />
                  <span className="truncate">{experimentName}</span>
                </div>
              </motion.div>
            )}
            <motion.button
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.95 }}
              onClick={toggleCollapse}
              className={clsx(
                "p-2 rounded-lg bg-quanteon-bg-secondary border border-quanteon-border",
                "text-quanteon-text-secondary hover:text-quanteon-text-primary",
                "transition-colors flex-shrink-0",
              )}
              aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
              aria-expanded={!collapsed}
            >
              {collapsed ? (
                <ChevronRight className="w-5 h-5" />
              ) : (
                <ChevronLeft className="w-5 h-5" />
              )}
            </motion.button>
          </div>
        </div>

        {/* Navigation Items */}
        <nav
          className="flex-1 overflow-y-auto p-3 space-y-1"
          aria-label="Main navigation"
        >
          {NAV_ITEMS.map((item) => (
            <NavItem
              key={item.id}
              id={item.id}
              label={item.label}
              icon={item.icon}
              badge={item.badge}
              shortcut={item.shortcut}
              isActive={activeView === item.id}
              isCollapsed={collapsed}
              onClick={() => handleItemClick(item.id)}
              onHover={(id) => setHoveredItem(id as ViewMode | null)}
            />
          ))}

          {/* Divider */}
          <div
            className="my-3 border-t border-quanteon-border"
            role="separator"
          />

          {/* Workspace Actions */}
          {!collapsed && (
            <motion.div
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              transition={{ duration: 0.2 }}
            >
              <div className="px-2 py-1 text-xs font-medium text-quanteon-text-secondary uppercase tracking-wider">
                Workspace
              </div>
              <div className="space-y-1">
                <button
                  className={clsx(
                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg",
                    "text-quanteon-text-secondary hover:text-quanteon-text-primary",
                    "hover:bg-quanteon-bg-secondary transition-colors",
                  )}
                >
                  <Plus className="w-5 h-5" />
                  <span>New Experiment</span>
                </button>
                <button
                  className={clsx(
                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg",
                    "text-quanteon-text-secondary hover:text-quanteon-text-primary",
                    "hover:bg-quanteon-bg-secondary transition-colors",
                  )}
                >
                  <Search className="w-5 h-5" />
                  <span>Find Experiment</span>
                </button>
                <button
                  className={clsx(
                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg",
                    "text-quanteon-text-secondary hover:text-quanteon-text-primary",
                    "hover:bg-quanteon-bg-secondary transition-colors",
                  )}
                >
                  <Database className="w-5 h-5" />
                  <span>Import Data</span>
                </button>
              </div>
            </motion.div>
          )}
        </nav>

        {/* Bottom Items */}
        <div className="flex-shrink-0 p-3 space-y-1 border-t border-quanteon-border">
          {BOTTOM_ITEMS.map((item) => (
            <NavItem
              key={item.id}
              id={item.id}
              label={item.label}
              icon={item.icon}
              isActive={activeView === item.id}
              isCollapsed={collapsed}
              onClick={() => handleItemClick(item.id)}
              onHover={(id) => setHoveredItem(id as ViewMode | null)}
            />
          ))}

          {/* User Menu */}
          {!collapsed && (
            <motion.div
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              transition={{ duration: 0.2, delay: 0.1 }}
            >
              <div className="pt-3 mt-3 border-t border-quanteon-border">
                <div className="flex items-center gap-3 px-2 py-2">
                  <div className="w-8 h-8 rounded-full bg-quanteon-primary/20 flex items-center justify-center">
                    <User className="w-4 h-4 text-quanteon-primary" />
                  </div>
                  <div className="flex-1 min-w-0">
                    <p className="text-sm font-medium text-quanteon-text-primary truncate">
                      User Name
                    </p>
                    <p className="text-xs text-quanteon-text-secondary truncate">
                      user@example.com
                    </p>
                  </div>
                </div>
                <div className="px-2 space-y-1">
                  <button
                    className={clsx(
                      "w-full flex items-center gap-3 px-3 py-2 rounded-lg",
                      "text-quanteon-text-secondary hover:text-quanteon-text-primary",
                      "hover:bg-quanteon-bg-secondary transition-colors",
                    )}
                  >
                    <Settings className="w-5 h-5" />
                    <span>Settings</span>
                  </button>
                  <button
                    className={clsx(
                      "w-full flex items-center gap-3 px-3 py-2 rounded-lg",
                      "text-quanteon-text-secondary hover:text-quanteon-text-primary",
                      "hover:bg-quanteon-bg-secondary transition-colors",
                    )}
                  >
                    <HelpCircle className="w-5 h-5" />
                    <span>Help & Docs</span>
                  </button>
                  <button
                    className={clsx(
                      "w-full flex items-center gap-3 px-3 py-2 rounded-lg",
                      "text-quanteon-error hover:text-quanteon-error",
                      "hover:bg-quanteon-error/10 transition-colors",
                    )}
                  >
                    <Zap className="w-5 h-5" />
                    <span>Shortcuts</span>
                    <kbd className="ml-auto text-xs px-1.5 py-0.5 bg-quanteon-bg-secondary rounded">
                      ?
                    </kbd>
                  </button>
                </div>
              </div>
            </motion.div>
          )}
        </div>
      </motion.div>

      {/* Mobile Toggle Button */}
      <motion.button
        initial={{ opacity: 0, scale: 0.8 }}
        animate={{ opacity: 1, scale: 1 }}
        whileHover={{ scale: 1.05 }}
        whileTap={{ scale: 0.95 }}
        className="fixed bottom-6 left-6 z-40 lg:hidden p-3 rounded-full bg-quanteon-bg-elevated border border-quanteon-border shadow-lg"
        onClick={() => setIsMobileOpen(true)}
        aria-label="Open navigation menu"
      >
        <Menu className="w-6 h-6 text-quanteon-text-primary" />
      </motion.button>
    </>
  );
}

export default Sidebar;
