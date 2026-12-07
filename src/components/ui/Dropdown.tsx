import React, {
  forwardRef,
  useState,
  useRef,
  useEffect,
  useMemo,
  type HTMLAttributes,
  type ReactNode,
  type KeyboardEvent,
  type MouseEvent,
} from "react";
import { motion, AnimatePresence } from "framer-motion";
import { cn } from "@/utils/cn";
import { ChevronDown, Check, X } from "lucide-react";

export type DropdownPosition =
  | "bottom"
  | "top"
  | "left"
  | "right"
  | "bottom-start"
  | "bottom-end"
  | "top-start"
  | "top-end";

export interface DropdownItem {
  label: ReactNode;
  value?: string;
  onClick?: () => void;
  disabled?: boolean;
  divider?: boolean;
  icon?: ReactNode;
  shortcut?: string;
  danger?: boolean;
  checked?: boolean;
  subMenu?: DropdownItem[];
}

export interface DropdownProps extends HTMLAttributes<HTMLDivElement> {
  trigger: ReactNode;
  items: DropdownItem[];
  position?: DropdownPosition;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  align?: "start" | "center" | "end";
  offset?: number;
  closeOnSelect?: boolean;
  closeOnOutsideClick?: boolean;
}

interface DropdownMenuProps extends Omit<HTMLAttributes<HTMLDivElement>, "onSelect"> {
  items: DropdownItem[];
  onSelect?: (item: DropdownItem) => void;
  closeOnSelect?: boolean;
  level?: number;
}

interface DropdownTriggerProps extends HTMLAttributes<HTMLButtonElement> {
  children: ReactNode;
  "aria-haspopup"?: "menu" | "listbox" | "tree" | "grid" | "dialog";
}

const positionStyles: Record<DropdownPosition, string> = {
  bottom: "top-full left-1/2 -translate-x-1/2 mt-1.5",
  top: "bottom-full left-1/2 -translate-x-1/2 mb-1.5",
  left: "right-full top-1/2 -translate-y-1/2 mr-1.5",
  right: "left-full top-1/2 -translate-y-1/2 ml-1.5",
  "bottom-start": "top-full left-0 mt-1.5",
  "bottom-end": "top-full right-0 mt-1.5",
  "top-start": "bottom-full left-0 mb-1.5",
  "top-end": "bottom-full right-0 mb-1.5",
};

const alignStyles: Record<"start" | "center" | "end", string> = {
  start: "",
  center: "left-1/2 -translate-x-1/2",
  end: "right-0",
};

function flattenItems(
  items: DropdownItem[],
): { item: DropdownItem; index: number; parentIndex: number }[] {
  const result: { item: DropdownItem; index: number; parentIndex: number }[] =
    [];
  items.forEach((item, parentIndex) => {
    if (!item.divider) {
      result.push({ item, index: result.length, parentIndex });
    }
    if (item.subMenu) {
      item.subMenu.forEach((subItem, subIndex) => {
        if (!subItem.divider) {
          result.push({ item: subItem, index: result.length, parentIndex });
        }
      });
    }
  });
  return result;
}

export const Dropdown = forwardRef<HTMLDivElement, DropdownProps>(
  (
    {
      trigger,
      items,
      position = "bottom-start",
      open: controlledOpen,
      onOpenChange,
      align = "start",
      offset = 4,
      closeOnSelect = true,
      closeOnOutsideClick = true,
      className,
      id,
      ...props
    },
    ref,
  ) => {
    const [isOpen, setIsOpen] = useState(false);
    const [highlightedIndex, setHighlightedIndex] = useState(-1);
    const triggerRef = useRef<HTMLButtonElement>(null);
    const menuRef = useRef<HTMLDivElement>(null);
    const flatItems = useMemo(() => flattenItems(items), [items]);

    const isControlled = controlledOpen !== undefined;
    const currentOpen = isControlled ? controlledOpen : isOpen;

    const handleOpenChange = (newOpen: boolean) => {
      if (!isControlled) setIsOpen(newOpen);
      onOpenChange?.(newOpen);
      if (!newOpen) setHighlightedIndex(-1);
    };

    const handleTriggerClick = () => handleOpenChange(!currentOpen);

    const handleKeyDown = (e: KeyboardEvent) => {
      const enabledItems = flatItems.filter((f) => !f.item.disabled);
      const maxIndex = enabledItems.length - 1;

      switch (e.key) {
        case "ArrowDown":
          e.preventDefault();
          if (!currentOpen) {
            handleOpenChange(true);
          } else {
            setHighlightedIndex((prev) => Math.min(prev + 1, maxIndex));
          }
          break;
        case "ArrowUp":
          e.preventDefault();
          if (currentOpen) {
            setHighlightedIndex((prev) => Math.max(prev - 1, 0));
          }
          break;
        case "ArrowRight":
          e.preventDefault();
          break;
        case "ArrowLeft":
          e.preventDefault();
          break;
        case "Enter":
        case " ":
          e.preventDefault();
          if (highlightedIndex >= 0 && enabledItems[highlightedIndex]) {
            const item = enabledItems[highlightedIndex].item;
            if (!item.disabled) {
              item.onClick?.();
              if (closeOnSelect) handleOpenChange(false);
            }
          }
          break;
        case "Escape":
          handleOpenChange(false);
          triggerRef.current?.focus();
          break;
        case "Tab":
          handleOpenChange(false);
          break;
        case "Home":
          e.preventDefault();
          setHighlightedIndex(0);
          break;
        case "End":
          e.preventDefault();
          setHighlightedIndex(maxIndex);
          break;
      }
    };

    useEffect(() => {
      if (currentOpen) {
        setHighlightedIndex(0);
      }
    }, [currentOpen]);

    useEffect(() => {
      const handleClickOutside = (e: globalThis.MouseEvent) => {
        if (!closeOnOutsideClick) return;
        if (triggerRef.current && triggerRef.current.contains(e.target as Node))
          return;
        if (menuRef.current && menuRef.current.contains(e.target as Node))
          return;
        handleOpenChange(false);
      };

      document.addEventListener("mousedown", handleClickOutside);
      return () =>
        document.removeEventListener("mousedown", handleClickOutside);
    }, [closeOnOutsideClick]);

    useEffect(() => {
      if (highlightedIndex >= 0 && menuRef.current) {
        const itemElements = menuRef.current.querySelectorAll(
          '[role="menuitem"]:not([disabled])',
        );
        const target = itemElements[highlightedIndex] as HTMLElement;
        target?.scrollIntoView({ block: "nearest" });
      }
    }, [highlightedIndex]);

    const generatedId = React.useId();
    const triggerId = id || `dropdown-${generatedId}`;
    const menuId = `${triggerId}-menu`;

    const triggerElement = React.Children.only(trigger) as React.ReactElement<any>;
    const triggerProps = triggerElement.props as any;

    return (
      <div
        ref={ref}
        className={cn("relative inline-flex", className)}
        {...props}
      >
        {React.cloneElement(triggerElement, {
          ref: triggerRef,
          id: triggerId,
          "aria-haspopup": "menu",
          "aria-expanded": currentOpen,
          "aria-controls": menuId,
          onClick: (e: React.MouseEvent) => {
            e.stopPropagation();
            triggerProps.onClick?.(e);
            handleTriggerClick();
          },
          onKeyDown: (e: KeyboardEvent) => {
            triggerProps.onKeyDown?.(e);
            handleKeyDown(e);
          },
          className: cn(triggerProps.className),
        })}

        <AnimatePresence>
          {currentOpen && (
            <motion.div
              ref={menuRef}
              id={menuId}
              role="menu"
              initial={{
                opacity: 0,
                scale: 0.95,
                y: position.startsWith("top") ? 4 : -4,
              }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{
                opacity: 0,
                scale: 0.95,
                y: position.startsWith("top") ? 4 : -4,
              }}
              transition={{ duration: 0.15, ease: [0.4, 0, 0.2, 1] }}
              className={cn(
                "fixed z-50 min-w-[180px] max-w-[320px]",
                "bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg shadow-lg",
                "overflow-hidden",
                "py-1",
                positionStyles[position],
                alignStyles[align],
              )}
              style={
                {
                  "--dropdown-offset": `${offset}px`,
                } as React.CSSProperties
              }
            >
              <DropdownMenu
                items={items}
                onSelect={(item) => {
                  item.onClick?.();
                  if (closeOnSelect) handleOpenChange(false);
                }}
                closeOnSelect={closeOnSelect}
                highlightedIndex={highlightedIndex}
                setHighlightedIndex={setHighlightedIndex}
              />
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    );
  },
);

Dropdown.displayName = "Dropdown";

interface DropdownMenuPropsInternal extends Omit<HTMLAttributes<HTMLDivElement>, "onSelect"> {
  items: DropdownItem[];
  onSelect?: (item: DropdownItem) => void;
  closeOnSelect?: boolean;
  highlightedIndex: number;
  setHighlightedIndex: (index: number) => void;
  level?: number;
}

export const DropdownMenu = forwardRef<HTMLDivElement, DropdownMenuPropsInternal>(
  (
    {
      items,
      onSelect,
      closeOnSelect,
      highlightedIndex,
      setHighlightedIndex,
      level = 0,
      className,
      ...props
    },
    ref,
  ) => {
    const menuItems = useMemo(() => {
      const result: (DropdownItem & { flatIndex: number })[] = [];
      let flatIndex = 0;

      items.forEach((item) => {
        if (item.divider) {
          result.push({ ...item, divider: true, flatIndex: -1 });
        } else {
          result.push({ ...item, flatIndex });
          flatIndex++;
        }
      });

      return result;
    }, [items]);

    const handleItemClick = (item: DropdownItem) => {
      if (item.disabled) return;
      onSelect?.(item);
    };

    const handleKeyDown = (
      e: KeyboardEvent,
      item: DropdownItem,
      index: number,
    ) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        handleItemClick(item);
      } else if (e.key === "ArrowRight" && item.subMenu) {
        e.preventDefault();
      } else if (e.key === "ArrowLeft" && level > 0) {
        e.preventDefault();
      }
    };

    return (
      <div ref={ref} className={cn("flex flex-col", className)} {...props}>
        {menuItems.map((item, index) =>
          item.divider ? (
            <div
              key={`divider-${index}`}
              className="h-px bg-quanteon-border my-1 mx-2"
              role="separator"
              aria-orientation="horizontal"
            />
          ) : (
            <DropdownMenuItem
              key={item.value || `item-${index}`}
              item={item}
              index={item.flatIndex}
              highlightedIndex={highlightedIndex}
              setHighlightedIndex={setHighlightedIndex}
              onSelect={handleItemClick}
              level={level}
            />
          ),
        )}
      </div>
    );
  },
);

interface DropdownMenuItemProps {
  item: DropdownItem & { flatIndex: number };
  index: number;
  highlightedIndex: number;
  setHighlightedIndex: (index: number) => void;
  onSelect: (item: DropdownItem) => void;
  level: number;
}

const DropdownMenuItem = ({
  item,
  index,
  highlightedIndex,
  setHighlightedIndex,
  onSelect,
  level,
}: DropdownMenuItemProps) => {
  const isHighlighted = index === highlightedIndex;
  const hasSubMenu = !!item.subMenu && item.subMenu.length > 0;

  const handleMouseEnter = () => {
    if (!item.disabled) setHighlightedIndex(index);
  };

  const handleMouseLeave = () => {
    setHighlightedIndex(-1);
  };

  const handleClick = () => {
    if (!item.disabled) onSelect(item);
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      handleClick();
    } else if (e.key === "ArrowRight" && hasSubMenu) {
      e.preventDefault();
    }
  };

  return (
    <button
      type="button"
      role="menuitem"
      tabIndex={isHighlighted ? 0 : -1}
      disabled={item.disabled}
      aria-disabled={item.disabled}
      aria-selected={item.checked}
      aria-haspopup={hasSubMenu}
      aria-expanded={false}
      onClick={handleClick}
      onMouseEnter={handleMouseEnter}
      onMouseLeave={handleMouseLeave}
      onKeyDown={handleKeyDown}
      className={cn(
        "flex items-center gap-3 px-3 py-2 text-left w-full",
        "transition-colors duration-150",
        "focus:outline-none focus:bg-quanteon-primary/10",
        item.disabled
          ? "opacity-40 cursor-not-allowed text-quanteon-text-secondary"
          : "text-quanteon-text-primary hover:bg-quanteon-primary/10",
        item.danger && "text-quanteon-error hover:bg-quanteon-error/10",
        isHighlighted &&
          !item.disabled &&
          "bg-quanteon-primary/10 text-quanteon-primary",
      )}
    >
      {item.icon && (
        <span className="flex-shrink-0 w-5 h-5" aria-hidden="true">
          {item.icon}
        </span>
      )}
      <span className="flex-1 truncate">{item.label}</span>
      {item.shortcut && (
        <span className="flex-shrink-0 text-xs text-quanteon-text-secondary font-mono">
          {item.shortcut}
        </span>
      )}
      {item.checked && !hasSubMenu && (
        <Check
          className="flex-shrink-0 h-4 w-4 text-quanteon-primary"
          aria-hidden="true"
        />
      )}
      {hasSubMenu && (
        <ChevronDown
          className="flex-shrink-0 h-4 w-4 text-quanteon-text-secondary"
          aria-hidden="true"
        />
      )}
    </button>
  );
};

export const DropdownTrigger = forwardRef<
  HTMLButtonElement,
  DropdownTriggerProps
>(
  (
    { children, className, "aria-haspopup": ariaHasPopup = "menu", ...props },
    ref,
  ) => (
    <button
      ref={ref}
      type="button"
      aria-haspopup={ariaHasPopup}
      className={cn("inline-flex items-center gap-2", className)}
      {...props}
    >
      {children}
      <ChevronDown
        className="h-4 w-4 flex-shrink-0 transition-transform duration-200"
        aria-hidden="true"
      />
    </button>
  ),
);

DropdownTrigger.displayName = "DropdownTrigger";

export const DropdownDivider = () => (
  <div
    className="h-px bg-quanteon-border my-1 mx-2"
    role="separator"
    aria-orientation="horizontal"
  />
);

export const DropdownItemComponent = ({
  children,
  ...props
}: HTMLAttributes<HTMLButtonElement>) => (
  <button
    type="button"
    role="menuitem"
    className="flex items-center gap-2 px-3 py-2 w-full text-left"
    {...props}
  >
    {children}
  </button>
);
