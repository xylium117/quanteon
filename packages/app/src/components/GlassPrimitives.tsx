import React, { useEffect, useId, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Check, ChevronDown, Minus, Plus, X, type LucideIcon } from "lucide-react";

export const CHART_COLORS = {
  primary: "var(--q-primary)",
  secondary: "var(--q-secondary)",
  accent: "var(--q-accent)",
  warning: "var(--q-warning)",
  danger: "var(--q-danger)",
  muted: "var(--q-text-muted)",
  grid: "var(--q-chart-grid)",
  series: [
    "var(--q-primary)",
    "var(--q-secondary)",
    "var(--q-accent)",
    "var(--q-warning)",
    "var(--q-danger)",
    "#38bdf8",
  ],
} as const;

export interface GlassCardProps {
  title?: React.ReactNode;
  subtitle?: React.ReactNode;
  icon?: LucideIcon;
  action?: React.ReactNode;
  accent?: "primary" | "secondary" | "accent" | "warning" | "danger";
  className?: string;
  children: React.ReactNode;
}

const ACCENT_VAR: Record<NonNullable<GlassCardProps["accent"]>, string> = {
  primary: "var(--q-primary)",
  secondary: "var(--q-secondary)",
  accent: "var(--q-accent)",
  warning: "var(--q-warning)",
  danger: "var(--q-danger)",
};

export const GlassCard: React.FC<GlassCardProps> = ({
  title,
  subtitle,
  icon: Icon,
  action,
  accent = "primary",
  className = "",
  children,
}) => {
  const accentColor = ACCENT_VAR[accent];
  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
      className={`q-glass relative rounded-2xl p-4 sm:p-5 overflow-hidden transition-colors duration-200 hover:border-[var(--q-border-strong)] ${className}`}
    >
      <div
        className="pointer-events-none absolute inset-x-0 top-0 h-[1px] opacity-75"
        style={{
          background: `linear-gradient(90deg, transparent, ${accentColor}, transparent)`,
        }}
      />
      {(title || action) && (
        <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
          <div className="flex items-start gap-2.5 min-w-0">
            {Icon && (
              <div
                className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border"
                style={{
                  borderColor: `color-mix(in srgb, ${accentColor} 35%, transparent)`,
                  backgroundColor: `color-mix(in srgb, ${accentColor} 12%, transparent)`,
                  color: accentColor,
                }}
              >
                <Icon className="h-4 w-4" />
              </div>
            )}
            <div className="min-w-0">
              {title && (
                <h3 className="text-sm sm:text-base font-semibold tracking-tight text-[var(--q-text)]">
                  {title}
                </h3>
              )}
              {subtitle && (
                <p className="mt-0.5 text-xs text-[var(--q-text-muted)]">
                  {subtitle}
                </p>
              )}
            </div>
          </div>
          {action && <div className="shrink-0">{action}</div>}
        </div>
      )}
      {children}
    </motion.section>
  );
};

export interface StatTileProps {
  label: React.ReactNode;
  value: React.ReactNode;
  sublabel?: React.ReactNode;
  icon?: LucideIcon;
  accent?: "primary" | "secondary" | "accent" | "warning" | "danger";
}

export const StatTile: React.FC<StatTileProps> = ({
  label,
  value,
  sublabel,
  icon: Icon,
  accent = "primary",
}) => {
  const accentColor = ACCENT_VAR[accent];
  return (
    <motion.div
      initial={{ opacity: 0, y: 10, scale: 0.98 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      whileHover={{ y: -2 }}
      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      className="q-glass relative rounded-2xl p-4 overflow-hidden transition-colors duration-200 hover:border-[var(--q-border-strong)]"
    >
      <div
        className="pointer-events-none absolute -right-6 -top-6 h-20 w-20 rounded-full blur-2xl opacity-20"
        style={{ background: accentColor }}
      />
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-medium uppercase tracking-wider text-[var(--q-text-muted)]">
          {label}
        </span>
        {Icon && (
          <Icon className="h-4 w-4 shrink-0" style={{ color: accentColor }} />
        )}
      </div>
      <div
        className="mt-2 font-mono text-xl sm:text-2xl font-bold tracking-tight truncate"
        style={{ color: accentColor }}
      >
        {value}
      </div>
      {sublabel && (
        <div className="mt-1 text-[11px] text-[var(--q-text-muted)] truncate">
          {sublabel}
        </div>
      )}
    </motion.div>
  );
};

export interface NeonButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "secondary" | "ghost" | "danger";
  size?: "sm" | "md";
}

export const NeonButton: React.FC<NeonButtonProps> = ({
  variant = "primary",
  size = "md",
  className = "",
  children,
  ...props
}) => {
  const sizeCls =
    size === "sm" ? "px-3 py-1.5 text-xs rounded-xl" : "px-4 py-2 text-xs sm:text-sm rounded-xl";

  const variantCls =
    variant === "primary"
      ? "bg-[var(--q-primary)] text-slate-950 font-semibold q-neon-glow hover:brightness-110 active:scale-[0.98]"
      : variant === "danger"
        ? "bg-[color-mix(in_srgb,var(--q-danger)_18%,transparent)] text-[var(--q-danger)] border border-[color-mix(in_srgb,var(--q-danger)_40%,transparent)] hover:bg-[color-mix(in_srgb,var(--q-danger)_28%,transparent)] font-medium"
        : variant === "ghost"
          ? "text-[var(--q-text-muted)] hover:text-[var(--q-text)] hover:bg-white/5 font-medium"
          : "q-glass text-[var(--q-text)] hover:border-[var(--q-primary)] font-medium";

  return (
    <motion.button
      type="button"
      whileHover={props.disabled ? undefined : { y: -1 }}
      whileTap={props.disabled ? undefined : { scale: 0.97 }}
      transition={{ type: "spring", stiffness: 420, damping: 26 }}
      className={`inline-flex items-center justify-center gap-2 transition-colors duration-150 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed ${sizeCls} ${variantCls} ${className}`}
      {...(props as React.ComponentProps<typeof motion.button>)}
    >
      {children}
    </motion.button>
  );
};

export interface FloatingModalProps {
  open: boolean;
  onClose: () => void;
  title: React.ReactNode;
  subtitle?: React.ReactNode;
  maxWidth?: string;
  footer?: React.ReactNode;
  children: React.ReactNode;
}

export const FloatingModal: React.FC<FloatingModalProps> = ({
  open,
  onClose,
  title,
  subtitle,
  maxWidth = "max-w-2xl",
  footer,
  children,
}) => {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.16 }}
          className="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-black/65 backdrop-blur-md"
          onClick={onClose}
          role="dialog"
          aria-modal="true"
        >
          <motion.div
            initial={{ opacity: 0, scale: 0.94, y: 18 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.94, y: 18 }}
            transition={{ type: "spring", stiffness: 360, damping: 28 }}
            className={`q-glass-modal relative w-full ${maxWidth} max-h-[90vh] flex flex-col rounded-2xl overflow-hidden`}
            onClick={(e) => e.stopPropagation()}
          >
            <div
              className="pointer-events-none absolute inset-x-0 top-0 h-[1.5px]"
              style={{
                background:
                  "linear-gradient(90deg, transparent, var(--q-primary), var(--q-accent), transparent)",
              }}
            />
            <div className="flex items-start justify-between gap-4 border-b border-[var(--q-border)] px-5 py-4 shrink-0">
              <div className="min-w-0">
                <h2 className="text-base sm:text-lg font-bold text-[var(--q-text)]">
                  {title}
                </h2>
                {subtitle && (
                  <p className="mt-0.5 text-xs text-[var(--q-text-muted)]">
                    {subtitle}
                  </p>
                )}
              </div>
              <button
                type="button"
                onClick={onClose}
                aria-label="Close modal"
                className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border border-[var(--q-border)] text-[var(--q-text-muted)] hover:border-[var(--q-primary)] hover:text-[var(--q-text)] transition-colors cursor-pointer"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="flex-1 overflow-y-auto px-5 py-4">{children}</div>
            {footer && (
              <div className="flex items-center justify-end gap-2 border-t border-[var(--q-border)] px-5 py-3.5 shrink-0">
                {footer}
              </div>
            )}
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

export interface RangeControlProps {
  label: React.ReactNode;
  value: number;
  min: number;
  max: number;
  step: number;
  format?: (v: number) => string;
  onChange: (v: number) => void;
}

export const RangeControl: React.FC<RangeControlProps> = ({
  label,
  value,
  min,
  max,
  step,
  format = (v) => String(v),
  onChange,
}) => {
  const [active, setActive] = useState(false);
  const pct =
    max > min ? Math.min(100, Math.max(0, ((value - min) / (max - min)) * 100)) : 0;

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-2 text-xs">
        <span className="text-[var(--q-text-muted)] font-medium truncate">
          {label}
        </span>
        <span className="rounded-lg border border-[var(--q-border)] bg-[var(--q-bg-input)] px-2 py-0.5 font-mono text-[11px] font-semibold text-[var(--q-primary)]">
          {format(value)}
        </span>
      </div>
      <div className="group relative flex h-6 w-full items-center select-none">
        {/* Glass Track */}
        <div className="relative h-2 w-full overflow-hidden rounded-full border border-[var(--q-border)] bg-[var(--q-bg-input)] shadow-inner">
          {/* Glowing Neon Fill */}
          <div
            className="h-full rounded-full transition-[width] duration-75"
            style={{
              width: `${pct}%`,
              background:
                "linear-gradient(90deg, color-mix(in srgb, var(--q-primary) 70%, var(--q-accent)), var(--q-primary))",
              boxShadow: "0 0 12px rgba(var(--q-primary-rgb), 0.6)",
            }}
          />
        </div>

        {/* Custom Neon Frosted Thumb */}
        <div
          className={`pointer-events-none absolute top-1/2 h-4 w-4 -translate-y-1/2 -translate-x-1/2 rounded-full border-2 border-[var(--q-primary)] bg-[var(--q-bg)] transition-transform duration-100 ${
            active ? "scale-125" : "group-hover:scale-115"
          }`}
          style={{
            left: `${pct}%`,
            boxShadow: active
              ? "0 0 0 5px rgba(var(--q-primary-rgb), 0.22), 0 0 16px rgba(var(--q-primary-rgb), 0.85)"
              : "0 0 10px rgba(var(--q-primary-rgb), 0.55)",
          }}
        >
          <span
            className="absolute inset-1 rounded-full"
            style={{ backgroundColor: "var(--q-primary)" }}
          />
        </div>

        {/* Accessible Full-Area Range Input Overlay */}
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          onPointerDown={() => setActive(true)}
          onPointerUp={() => setActive(false)}
          onBlur={() => setActive(false)}
          onChange={(e) => onChange(parseFloat(e.target.value))}
          aria-label={typeof label === "string" ? label : undefined}
          className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
        />
      </div>
    </div>
  );
};

export interface GlassSelectOption {
  value: string;
  label: string;
  description?: string;
}

export interface GlassSelectProps {
  label?: string;
  value: string;
  options: GlassSelectOption[];
  onChange: (value: string) => void;
  placeholder?: string;
  className?: string;
  compact?: boolean;
}

export const GlassSelect: React.FC<GlassSelectProps> = ({
  label,
  value,
  options,
  onChange,
  placeholder = "Select...",
  className = "",
  compact = false,
}) => {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  const selectedOption = options.find((o) => o.value === value);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={rootRef} className={`relative flex flex-col gap-1.5 ${className}`}>
      {label && (
        <span className="text-xs font-medium text-[var(--q-text-muted)]">
          {label}
        </span>
      )}
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="listbox"
        aria-expanded={open}
        className={`q-input flex w-full items-center justify-between gap-2 rounded-xl text-left transition-all cursor-pointer hover:border-[var(--q-border-strong)] ${
          compact ? "px-2.5 py-1.5 text-xs" : "px-3 py-2 text-xs"
        } ${open ? "border-[var(--q-primary)] shadow-[0_0_0_3px_rgba(var(--q-primary-rgb),0.16)]" : ""}`}
      >
        <span className="truncate font-medium text-[var(--q-text)]">
          {selectedOption?.label ?? placeholder}
        </span>
        <ChevronDown
          className={`h-3.5 w-3.5 shrink-0 text-[var(--q-primary)] transition-transform duration-200 ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>

      <AnimatePresence>
        {open && (
          <motion.div
            initial={{ opacity: 0, y: -6, scale: 0.97 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -6, scale: 0.97 }}
            transition={{ duration: 0.14, ease: "easeOut" }}
            role="listbox"
            className="q-glass-modal absolute left-0 right-0 top-full z-50 mt-1.5 min-w-[180px] overflow-hidden rounded-2xl"
          >
            <div
              className="pointer-events-none absolute inset-x-0 top-0 h-[1px] z-10"
              style={{
                background:
                  "linear-gradient(90deg, transparent, var(--q-primary), transparent)",
              }}
            />
            <div className="max-h-60 overflow-y-auto overscroll-contain p-1.5">
              {options.map((opt) => {
                const isSelected = opt.value === value;
                return (
                  <button
                    key={opt.value}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    onClick={() => {
                      onChange(opt.value);
                      setOpen(false);
                    }}
                    className={`flex w-full items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left text-xs transition-all cursor-pointer ${
                      isSelected
                        ? "bg-[color-mix(in_srgb,var(--q-primary)_18%,transparent)] text-[var(--q-primary)] font-semibold"
                        : "text-[var(--q-text)] hover:bg-white/8"
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="truncate">{opt.label}</div>
                      {opt.description && (
                        <div className="truncate text-[10px] text-[var(--q-text-muted)]">
                          {opt.description}
                        </div>
                      )}
                    </div>
                    {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                  </button>
                );
              })}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};

export interface PillTab<T extends string> {
  id: T;
  label: string;
  icon?: LucideIcon;
}

export function PillTabs<T extends string>({
  tabs,
  active,
  onChange,
}: {
  tabs: PillTab<T>[];
  active: T;
  onChange: (id: T) => void;
}) {
  const pillGroupId = useId();
  return (
    <div className="inline-flex flex-wrap items-center gap-1 rounded-2xl border border-[var(--q-border)] bg-[var(--q-bg-input)] p-1">
      {tabs.map((tab) => {
        const Icon = tab.icon;
        const isActive = tab.id === active;
        return (
          <button
            key={tab.id}
            type="button"
            onClick={() => onChange(tab.id)}
            className={`relative inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-semibold transition-colors cursor-pointer ${
              isActive
                ? "text-slate-950"
                : "text-[var(--q-text-muted)] hover:text-[var(--q-text)]"
            }`}
          >
            {isActive && (
              <motion.span
                layoutId={`pill-active-${pillGroupId}`}
                transition={{ type: "spring", stiffness: 420, damping: 32 }}
                className="absolute inset-0 rounded-xl bg-[var(--q-primary)] q-neon-glow"
              />
            )}
            <span className="relative z-10 inline-flex items-center gap-1.5">
              {Icon && <Icon className="h-3.5 w-3.5" />}
              <span>{tab.label}</span>
            </span>
          </button>
        );
      })}
    </div>
  );
}

export interface GlassNumberInputProps {
  label?: string;
  value: number;
  onChange: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  compact?: boolean;
  prefix?: string;
  suffix?: string;
  className?: string;
  ariaLabel?: string;
}

export const GlassNumberInput: React.FC<GlassNumberInputProps> = ({
  label,
  value,
  onChange,
  min,
  max,
  step = 1,
  compact = false,
  prefix,
  suffix,
  className = "",
  ariaLabel,
}) => {
  const [draft, setDraft] = useState(String(value));
  const [focused, setFocused] = useState(false);

  useEffect(() => {
    if (!focused) {
      setDraft(String(value));
    }
  }, [value, focused]);

  const clampAndRound = (raw: number) => {
    let next = raw;
    if (min !== undefined && next < min) next = min;
    if (max !== undefined && next > max) next = max;
    return Number(next.toFixed(6));
  };

  const adjust = (delta: number) => {
    const next = clampAndRound((Number.isFinite(value) ? value : 0) + delta);
    onChange(next);
    setDraft(String(next));
  };

  const handleInputChange = (raw: string) => {
    setDraft(raw);
    if (raw.trim() === "" || raw === "-" || raw === "." || raw === "-.") return;
    const parsed = Number(raw);
    if (Number.isFinite(parsed)) {
      onChange(clampAndRound(parsed));
    }
  };

  const handleBlur = () => {
    setFocused(false);
    const parsed = Number(draft);
    if (Number.isFinite(parsed) && draft.trim() !== "") {
      const clean = clampAndRound(parsed);
      onChange(clean);
      setDraft(String(clean));
    } else {
      setDraft(String(value));
    }
  };

  const atMin = min !== undefined && value <= min;
  const atMax = max !== undefined && value >= max;

  return (
    <div className={`flex flex-col gap-1.5 ${className}`}>
      {label && (
        <span className="text-xs font-medium text-[var(--q-text-muted)]">
          {label}
        </span>
      )}
      <div
        className={`q-input flex items-center overflow-hidden rounded-xl transition-all ${
          focused
            ? "border-[var(--q-primary)] shadow-[0_0_0_3px_rgba(var(--q-primary-rgb),0.18)]"
            : "hover:border-[var(--q-border-strong)]"
        }`}
      >
        <button
          type="button"
          onClick={() => adjust(-step)}
          disabled={atMin}
          aria-label={`Decrease ${label ?? ariaLabel ?? "value"}`}
          className={`flex shrink-0 items-center justify-center border-r border-[var(--q-border)] text-[var(--q-text-muted)] transition-colors hover:bg-[color-mix(in_srgb,var(--q-primary)_14%,transparent)] hover:text-[var(--q-primary)] disabled:opacity-35 disabled:cursor-not-allowed cursor-pointer ${
            compact ? "h-6 w-6" : "h-8 w-8"
          }`}
        >
          <Minus className={compact ? "h-3 w-3" : "h-3.5 w-3.5"} />
        </button>

        {prefix && (
          <span className="pl-2 font-mono text-[10px] text-[var(--q-text-dim)] select-none">
            {prefix}
          </span>
        )}

        <input
          type="text"
          inputMode="decimal"
          value={draft}
          aria-label={ariaLabel ?? label}
          onFocus={() => setFocused(true)}
          onBlur={handleBlur}
          onChange={(e) => handleInputChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowUp") {
              e.preventDefault();
              adjust(step);
            } else if (e.key === "ArrowDown") {
              e.preventDefault();
              adjust(-step);
            }
          }}
          className={`min-w-0 flex-1 bg-transparent text-center font-mono font-semibold text-[var(--q-text)] focus:outline-none ${
            compact ? "px-1.5 py-0.5 text-[11px]" : "px-2 py-1.5 text-xs"
          }`}
        />

        {suffix && (
          <span className="pr-2 font-mono text-[10px] text-[var(--q-text-dim)] select-none">
            {suffix}
          </span>
        )}

        <button
          type="button"
          onClick={() => adjust(step)}
          disabled={atMax}
          aria-label={`Increase ${label ?? ariaLabel ?? "value"}`}
          className={`flex shrink-0 items-center justify-center border-l border-[var(--q-border)] text-[var(--q-text-muted)] transition-colors hover:bg-[color-mix(in_srgb,var(--q-primary)_14%,transparent)] hover:text-[var(--q-primary)] disabled:opacity-35 disabled:cursor-not-allowed cursor-pointer ${
            compact ? "h-6 w-6" : "h-8 w-8"
          }`}
        >
          <Plus className={compact ? "h-3 w-3" : "h-3.5 w-3.5"} />
        </button>
      </div>
    </div>
  );
};

export interface GlassCheckboxProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: React.ReactNode;
  description?: string;
  children?: React.ReactNode;
  className?: string;
  alignTop?: boolean;
}

export const GlassCheckbox: React.FC<GlassCheckboxProps> = ({
  checked,
  onChange,
  label,
  description,
  children,
  className = "",
  alignTop = false,
}) => (
  <label
    className={`group inline-flex ${
      alignTop ? "items-start" : "items-center"
    } gap-2.5 cursor-pointer select-none ${className}`}
  >
    <input
      type="checkbox"
      checked={checked}
      onChange={(e) => onChange(e.target.checked)}
      className="peer sr-only"
    />
    <span
      className={`relative flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-md border transition-all duration-150 peer-focus-visible:ring-2 peer-focus-visible:ring-[var(--q-primary)] peer-focus-visible:ring-offset-1 peer-focus-visible:ring-offset-[var(--q-bg)] ${
        alignTop ? "mt-0.5" : ""
      } ${
        checked
          ? "border-[var(--q-primary)] text-slate-950"
          : "border-[var(--q-border-strong)] bg-[var(--q-bg-input)] group-hover:border-[var(--q-primary)]"
      }`}
      style={
        checked
          ? {
              background:
                "linear-gradient(135deg, var(--q-primary), color-mix(in srgb, var(--q-primary) 55%, var(--q-accent)))",
              boxShadow: "0 0 12px rgba(var(--q-primary-rgb), 0.55)",
            }
          : undefined
      }
    >
      <Check
        className={`h-3 w-3 stroke-[3] transition-all duration-150 ${
          checked ? "scale-100 opacity-100" : "scale-50 opacity-0"
        }`}
      />
    </span>
    {children ?? (
      (label || description) && (
        <span className="flex flex-col">
          {label && (
            <span className="text-xs font-medium text-[var(--q-text)] group-hover:text-[var(--q-primary)] transition-colors">
              {label}
            </span>
          )}
          {description && (
            <span className="text-[11px] text-[var(--q-text-muted)]">
              {description}
            </span>
          )}
        </span>
      )
    )}
  </label>
);

export const ChartFrame: React.FC<{
  height?: number;
  children: React.ReactNode;
}> = ({ height = 320, children }) => (
  <div className="w-full min-w-0" style={{ height }}>
    {children}
  </div>
);

export const GlassTooltip: React.FC<{
  active?: boolean;
  payload?: Array<{
    name?: string;
    value?: number | string;
    color?: string;
  }>;
  label?: string | number;
  labelPrefix?: React.ReactNode;
  valueFormatter?: (v: number) => string;
}> = ({
  active,
  payload,
  label,
  labelPrefix = "",
  valueFormatter = (v) =>
    Math.abs(v) >= 1000 ? v.toLocaleString(undefined, { maximumFractionDigits: 2 }) : v.toFixed(4),
}) => {
  if (!active || !payload || payload.length === 0) return null;
  return (
    <div className="q-glass-modal rounded-xl px-3 py-2.5 text-xs shadow-xl">
      {label !== undefined && (
        <div className="mb-1.5 font-mono text-[11px] font-semibold text-[var(--q-text-muted)]">
          {labelPrefix}
          {typeof label === "number" ? label.toFixed(3) : label}
        </div>
      )}
      <div className="flex flex-col gap-1">
        {payload.map((entry, idx) => (
          <div key={idx} className="flex items-center justify-between gap-4">
            <span className="flex items-center gap-1.5 text-[var(--q-text-muted)]">
              <span
                className="h-2 w-2 rounded-full shrink-0"
                style={{ backgroundColor: entry.color || "var(--q-primary)" }}
              />
              {entry.name}
            </span>
            <span className="font-mono font-semibold text-[var(--q-text)]">
              {typeof entry.value === "number"
                ? valueFormatter(entry.value)
                : entry.value}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
};
