import React from 'react';
import { clsx } from 'clsx';
import { motion } from 'framer-motion';

interface NavItemProps {
  id: string;
  label: string;
  icon: React.ReactNode;
  isActive: boolean;
  isCollapsed: boolean;
  badge?: string | number;
  shortcut?: string;
  onClick: () => void;
  onHover?: (id: string | null) => void;
}

export const NavItem: React.FC<NavItemProps> = ({
  id,
  label,
  icon,
  isActive,
  isCollapsed,
  badge,
  shortcut,
  onClick,
  onHover,
}) => {
  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={() => onHover?.(id)}
      onMouseLeave={() => onHover?.(null)}
      className={clsx(
        'group relative flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-medium transition-all duration-150',
        isActive
          ? 'bg-quanteon-primary/15 text-quanteon-primary font-semibold shadow-sm border border-quanteon-primary/30'
          : 'text-quanteon-text-secondary hover:bg-quanteon-bg-elevated hover:text-quanteon-text-primary'
      )}
      title={isCollapsed ? label : undefined}
    >
      {isActive && (
        <motion.div
          layoutId="activeNavIndicator"
          className="absolute left-0 top-1.5 bottom-1.5 w-1 rounded-r-full bg-quanteon-primary"
          transition={{ type: 'spring', stiffness: 350, damping: 30 }}
        />
      )}

      <span
        className={clsx(
          'flex h-5 w-5 shrink-0 items-center justify-center transition-colors',
          isActive ? 'text-quanteon-primary' : 'text-quanteon-text-secondary group-hover:text-quanteon-text-primary'
        )}
      >
        {icon}
      </span>

      {!isCollapsed && (
        <span className="flex-1 truncate text-left">{label}</span>
      )}

      {!isCollapsed && badge !== undefined && (
        <span className="rounded-full bg-quanteon-bg-elevated px-2 py-0.5 text-xs text-quanteon-text-secondary border border-quanteon-border">
          {badge}
        </span>
      )}

      {!isCollapsed && shortcut && (
        <kbd className="hidden rounded bg-quanteon-bg px-1.5 py-0.5 text-[10px] text-quanteon-text-secondary border border-quanteon-border/60 group-hover:inline-block">
          {shortcut}
        </kbd>
      )}
    </button>
  );
};
