import { motion, AnimatePresence } from 'framer-motion';
import { ChevronRight, Home, FileText, FolderGit2, GitBranch, Settings, Search, Zap } from 'lucide-react';
import { clsx } from 'clsx';

interface BreadcrumbItem {
  /** Display label */
  label: string;
  /** Optional href for link */
  href?: string;
  /** Optional click handler */
  onClick?: () => void;
  /** Icon to show */
  icon?: React.ReactNode;
  /** Whether this is the current page */
  current?: boolean;
  /** Tooltip text */
  tooltip?: string;
  /** Whether this item is disabled */
  disabled?: boolean;
}

interface BreadcrumbProps {
  /** Breadcrumb items */
  items: BreadcrumbItem[];
  /** Maximum number of items to show before collapsing */
  maxItems?: number;
  /** Custom className */
  className?: string;
  /** Separator component */
  separator?: React.ReactNode;
  /** Show home icon for first item */
  showHome?: boolean;
  /** Collapsed label */
  collapsedLabel?: string;
}

const DEFAULT_SEPARATOR = <ChevronRight className="w-4 h-4 text-quanteon-text-secondary flex-shrink-0" aria-hidden="true" />;

export function Breadcrumb({
  items,
  maxItems = 5,
  className,
  separator = DEFAULT_SEPARATOR,
  showHome = true,
  collapsedLabel = '...',
}: BreadcrumbProps) {
  // Calculate visible items
  const visibleItems: BreadcrumbItem[] = items.length > maxItems
    ? [
        items[0],
        { label: collapsedLabel, current: false, disabled: true, icon: <span className="text-quanteon-text-secondary">...</span> },
        ...items.slice(-(maxItems - 2)),
      ]
    : items;

  return (
    <nav
      className={clsx('flex items-center gap-1 overflow-x-auto scrollbar-hide', className)}
      aria-label="Breadcrumb"
      role="navigation"
    >
      <ol className="flex items-center gap-1 min-w-0">
        {visibleItems.map((item, index) => (
          <motion.li
            key={`${item.label}-${index}`}
            initial={{ opacity: 0, x: -10 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: 10 }}
            transition={{ duration: 0.2, delay: index * 0.05 }}
            className="flex items-center gap-1"
          >
            {/* Separator */}
            {index > 0 && (
              <motion.span
                initial={{ opacity: 0, scale: 0.8 }}
                animate={{ opacity: 1, scale: 1 }}
                className="flex-shrink-0"
                aria-hidden="true"
              >
                {separator}
              </motion.span>
            )}

            {/* Breadcrumb Item */}
            {item.href || item.onClick ? (
              <motion.button
                whileHover={{ scale: 1.02 }}
                whileTap={{ scale: 0.98 }}
                onClick={(e) => {
                  e.preventDefault();
                  item.onClick?.();
                  if (item.href) {
                    window.location.href = item.href;
                  }
                }}
                className={clsx(
                  'flex items-center gap-1.5 px-2 py-1 rounded-lg',
                  'transition-colors duration-150',
                  'focus:outline-none focus:ring-2 focus:ring-quanteon-primary focus:ring-offset-2 focus:ring-offset-quanteon-bg',
                  item.current
                    ? 'text-quanteon-text-primary font-medium cursor-default'
                    : 'text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary',
                  item.disabled && 'opacity-50 cursor-not-allowed pointer-events-none'
                )}
                aria-current={item.current ? 'page' : undefined}
                aria-label={item.tooltip || item.label}
                disabled={item.disabled}
                type="button"
              >
                {item.icon && <span className="flex-shrink-0" aria-hidden="true">{item.icon}</span>}
                <span className="truncate max-w-[150px] text-sm">{item.label}</span>
              </motion.button>
            ) : (
              <span
                className={clsx(
                  'flex items-center gap-1.5 px-2 py-1 rounded-lg text-sm',
                  item.current
                    ? 'text-quanteon-text-primary font-medium'
                    : 'text-quanteon-text-secondary'
                )}
                aria-current={item.current ? 'page' : undefined}
              >
                {item.icon && <span className="flex-shrink-0" aria-hidden="true">{item.icon}</span>}
                <span className="truncate max-w-[150px]">{item.label}</span>
              </span>
            )}
          </motion.li>
        ))}
      </ol>
    </nav>
  );
}

// Helper function to generate breadcrumbs from view mode
export function generateBreadcrumbs(
  activeView: string,
  workspaceName?: string,
  experimentName?: string,
  additionalItems?: BreadcrumbItem[]
): BreadcrumbItem[] {
  const items: BreadcrumbItem[] = [
    { label: 'Home', icon: <Home className="w-4 h-4" />, onClick: () => {}, tooltip: 'Go to overview' },
  ];

  if (workspaceName) {
    items.push({
      label: workspaceName,
      icon: <FolderGit2 className="w-4 h-4" />,
      onClick: () => {},
      tooltip: 'Workspace overview',
    });
  }

  if (experimentName) {
    items.push({
      label: experimentName,
      icon: <GitBranch className="w-4 h-4" />,
      onClick: () => {},
      tooltip: 'Experiment details',
    });
  }

  // View-specific items
  const viewItems: Record<string, BreadcrumbItem> = {
    overview: { label: 'Overview', icon: <Home className="w-4 h-4" />, current: true },
    studio: { label: 'Studio', icon: <Zap className="w-4 h-4" />, current: true },
    distributions: { label: 'Distributions', icon: <FileText className="w-4 h-4" />, current: true },
    lab: { label: 'Lab', icon: <Zap className="w-4 h-4" />, current: true },
    risk: { label: 'Risk Analysis', icon: <FileText className="w-4 h-4" />, current: true },
    sensitivity: { label: 'Sensitivity', icon: <FileText className="w-4 h-4" />, current: true },
    history: { label: 'History', icon: <FileText className="w-4 h-4" />, current: true },
    docs: { label: 'Documentation', icon: <FileText className="w-4 h-4" />, current: true },
    settings: { label: 'Settings', icon: <Settings className="w-4 h-4" />, current: true },
  };

  if (viewItems[activeView]) {
    items.push(viewItems[activeView]);
  }

  if (additionalItems) {
    items.push(...additionalItems);
  }

  return items;
}

export default Breadcrumb;