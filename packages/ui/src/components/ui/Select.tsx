import React, {
  forwardRef,
  useState,
  useRef,
  useEffect,
  useMemo,
  type HTMLAttributes,
  type SelectHTMLAttributes,
  type ReactNode,
  type ChangeEvent,
} from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { cn } from '@/utils/cn';
import { ChevronDown, ChevronUp, X, Search, Check } from 'lucide-react';

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean;
  group?: string;
}

export interface SelectGroup {
  label: string;
  options: SelectOption[];
}

export type SelectValue = string | string[] | null;

export interface SelectProps extends Omit<HTMLAttributes<HTMLDivElement>, 'onChange' | 'defaultValue'> {
  name?: string;
  disabled?: boolean;
  required?: boolean;
  label?: string;
  error?: string;
  helperText?: string;
  placeholder?: string;
  options: SelectOption[] | SelectGroup[];
  value?: SelectValue;
  onChange?: (value: SelectValue) => void;
  multiple?: boolean;
  searchable?: boolean;
  size?: 'sm' | 'md' | 'lg';
  fullWidth?: boolean;
  clearable?: boolean;
  maxHeight?: number;
}

const sizeStyles = {
  sm: 'px-3 py-1.5 text-sm',
  md: 'px-4 py-2 text-base',
  lg: 'px-5 py-2.5 text-lg',
};

const triggerSizeStyles = {
  sm: 'min-h-[36px]',
  md: 'min-h-[44px]',
  lg: 'min-h-[52px]',
};

const labelSizeStyles = {
  sm: 'text-xs',
  md: 'text-sm',
  lg: 'text-base',
};

function flattenOptions(options: (SelectOption | SelectGroup)[]): { options: SelectOption[]; groups: Map<string, SelectOption[]> } {
  const flat: SelectOption[] = [];
  const groups = new Map<string, SelectOption[]>();

  for (const opt of options) {
    if ('options' in opt) {
      groups.set(opt.label, opt.options);
      flat.push(...opt.options);
    } else {
      flat.push(opt);
    }
  }

  return { options: flat, groups };
}

export const Select = forwardRef<HTMLDivElement, SelectProps>(
  (
    {
      label,
      error,
      helperText,
      placeholder = 'Select an option',
      options,
      value,
      onChange,
      multiple = false,
      searchable = false,
      size = 'md',
      fullWidth = false,
      clearable = false,
      maxHeight = 280,
      disabled,
      required,
      id,
      className,
      ...props
    },
    ref,
  ) => {
    const [isOpen, setIsOpen] = useState(false);
    const [searchQuery, setSearchQuery] = useState('');
    const [highlightedIndex, setHighlightedIndex] = useState(-1);
    const triggerRef = useRef<HTMLButtonElement>(null);
    const listRef = useRef<HTMLDivElement>(null);
    const searchInputRef = useRef<HTMLInputElement>(null);

    const { options: flatOptions, groups } = useMemo(() => flattenOptions(options), [options]);

    const filteredOptions = useMemo(() => {
      if (!searchQuery) return flatOptions;
      return flatOptions.filter(
        (opt) =>
          opt.label.toLowerCase().includes(searchQuery.toLowerCase()) ||
          opt.value.toLowerCase().includes(searchQuery.toLowerCase()),
      );
    }, [flatOptions, searchQuery]);

    const isGrouped = groups.size > 0;

    const selectedValues = useMemo(() => {
      if (value === null || value === undefined) return [];
      return Array.isArray(value) ? value : [value];
    }, [value]);

    const selectedOptions = useMemo(() => {
      return flatOptions.filter((opt) => selectedValues.includes(opt.value));
    }, [flatOptions, selectedValues]);

    const handleSelect = (option: SelectOption) => {
      if (option.disabled) return;

      if (multiple) {
        const newValues = selectedValues.includes(option.value)
          ? selectedValues.filter((v) => v !== option.value)
          : [...selectedValues, option.value];
        onChange?.(newValues);
      } else {
        onChange?.(option.value);
        setIsOpen(false);
      }
      setSearchQuery('');
      setHighlightedIndex(-1);
    };

    const handleClear = (e: React.MouseEvent) => {
      e.stopPropagation();
      onChange?.(multiple ? [] : null);
      setSearchQuery('');
    };

    const handleKeyDown = (e: React.KeyboardEvent) => {
      const visibleOptions = filteredOptions.filter((opt) => !opt.disabled);
      const maxIndex = visibleOptions.length - 1;

      switch (e.key) {
        case 'ArrowDown':
          e.preventDefault();
          setHighlightedIndex((prev) => Math.min(prev + 1, maxIndex));
          break;
        case 'ArrowUp':
          e.preventDefault();
          setHighlightedIndex((prev) => Math.max(prev - 1, 0));
          break;
        case 'Enter':
        case ' ':
          e.preventDefault();
          if (highlightedIndex >= 0 && visibleOptions[highlightedIndex]) {
            handleSelect(visibleOptions[highlightedIndex]);
          }
          break;
        case 'Escape':
          setIsOpen(false);
          break;
        case 'Tab':
          setIsOpen(false);
          break;
        default:
          if (!searchable && e.key.length === 1) {
            setSearchQuery((prev) => prev + e.key);
            setTimeout(() => setSearchQuery(''), 1000);
          }
      }
    };

    useEffect(() => {
      const handleClickOutside = (e: MouseEvent) => {
        if (triggerRef.current && !triggerRef.current.contains(e.target as Node)) {
          if (listRef.current && !listRef.current.contains(e.target as Node)) {
            setIsOpen(false);
          }
        }
      };

      document.addEventListener('mousedown', handleClickOutside);
      return () => document.removeEventListener('mousedown', handleClickOutside);
    }, []);

    useEffect(() => {
      if (isOpen && searchable && searchInputRef.current) {
        searchInputRef.current.focus();
      }
    }, [isOpen, searchable]);

    useEffect(() => {
      if (isOpen) {
        setHighlightedIndex(-1);
      }
    }, [isOpen, searchQuery]);

    const generatedId = React.useId();
    const triggerId = id || `select-${generatedId}`;
    const listId = `${triggerId}-list`;
    const errorId = error ? `${triggerId}-error` : undefined;
    const helperId = helperText && !error ? `${triggerId}-helper` : undefined;

    return (
      <div
        ref={ref}
        className={cn('relative', fullWidth && 'w-full', className)}
        {...props}
      >
        {label && (
          <label
            htmlFor={triggerId}
            className={cn(
              'font-medium text-quanteon-text-primary mb-1.5 block',
              labelSizeStyles[size],
              disabled && 'opacity-50',
            )}
          >
            {label}
            {required && (
              <span className="text-quanteon-error ml-1" aria-hidden="true">
                *
              </span>
            )}
          </label>
        )}
        <button
          ref={triggerRef}
          type="button"
          id={triggerId}
          disabled={disabled}
          aria-haspopup="listbox"
          aria-expanded={isOpen}
          aria-controls={listId}
          aria-invalid={!!error}
          aria-describedby={cn(errorId, helperId)}
          aria-multiselectable={multiple}
          aria-required={required}
          onClick={() => !disabled && setIsOpen(!isOpen)}
          onKeyDown={handleKeyDown}
          className={cn(
            'w-full relative flex items-center justify-between',
            'rounded-lg border bg-quanteon-bg-secondary text-quanteon-text-primary',
            'focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40 focus:border-transparent',
            'disabled:opacity-50 disabled:cursor-not-allowed',
            'transition-all duration-200 text-left',
            error
              ? 'border-quanteon-error focus:ring-quanteon-error/40'
              : 'border-quanteon-border hover:border-quanteon-primary/50',
            triggerSizeStyles[size],
            sizeStyles[size],
            'pr-10',
          )}
        >
          <div className="flex flex-wrap items-center gap-1.5 flex-1 min-w-0">
            {multiple ? (
              selectedOptions.length > 0 ? (
                selectedOptions.map((opt) => (
                  <span
                    key={opt.value}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded text-sm bg-quanteon-primary/20 text-quanteon-primary"
                  >
                    {opt.label}
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        handleSelect(opt);
                      }}
                      className="hover:bg-quanteon-primary/30 rounded p-0.5"
                      aria-label={`Remove ${opt.label}`}
                    >
                      <X className="h-3 w-3" />
                    </button>
                  </span>
                ))
              ) : (
                <span className="text-quanteon-text-secondary/60">{placeholder}</span>
              )
            ) : (
              selectedOptions[0] ? (
                <span>{selectedOptions[0].label}</span>
              ) : (
                <span className="text-quanteon-text-secondary/60">{placeholder}</span>
              )
            )}
          </div>
          {searchable && isOpen && (
            <input
              ref={searchInputRef}
              type="text"
              value={searchQuery}
              onChange={(e: ChangeEvent<HTMLInputElement>) => {
                e.stopPropagation();
                setSearchQuery(e.target.value);
                setHighlightedIndex(-1);
              }}
              onKeyDown={(e) => e.stopPropagation()}
              onClick={(e) => e.stopPropagation()}
              placeholder="Search..."
              className="absolute inset-0 w-full px-4 py-2 bg-transparent focus:outline-none text-quanteon-text-primary placeholder:text-quanteon-text-secondary/50"
              aria-label="Search options"
            />
          )}
          <div className="absolute right-3 flex items-center gap-1 pointer-events-none">
            {clearable && selectedValues.length > 0 && !disabled && (
              <button
                type="button"
                onClick={handleClear}
                className="p-1 text-quanteon-text-secondary hover:text-quanteon-text-primary transition-colors"
                aria-label="Clear selection"
              >
                <X className="h-4 w-4" />
              </button>
            )}
            {isOpen ? (
              <ChevronUp className="h-4 w-4 text-quanteon-text-secondary" />
            ) : (
              <ChevronDown className="h-4 w-4 text-quanteon-text-secondary" />
            )}
          </div>
        </button>

        <AnimatePresence>
          {isOpen && (
            <motion.div
              id={listId}
              ref={listRef}
              role="listbox"
              aria-multiselectable={multiple}
              aria-label={label || 'Options'}
              initial={{ opacity: 0, y: -8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -8 }}
              transition={{ duration: 0.15 }}
              className={cn(
                'absolute z-50 w-full mt-1.5 rounded-lg border border-quanteon-border',
                'bg-quanteon-bg-elevated shadow-lg overflow-hidden',
                'max-h-[280px] overflow-y-auto',
                size === 'sm' && 'text-sm',
                size === 'md' && 'text-base',
                size === 'lg' && 'text-lg',
              )}
              style={{ maxHeight }}
            >
              {searchable && (
                <div className="p-2 border-b border-quanteon-border">
                  <div className="relative">
                    <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-quanteon-text-secondary" />
                    <input
                      ref={searchInputRef}
                      type="text"
                      value={searchQuery}
                      onChange={(e) => {
                        setSearchQuery(e.target.value);
                        setHighlightedIndex(-1);
                      }}
                      placeholder="Search options..."
                      className="w-full pl-9 pr-4 py-2 rounded bg-quanteon-bg-secondary border border-quanteon-border text-quanteon-text-primary placeholder:text-quanteon-text-secondary/50 focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40 focus:border-transparent"
                      aria-label="Search options"
                    />
                  </div>
                </div>
              )}
              {filteredOptions.length === 0 ? (
                <div className="px-4 py-6 text-center text-quanteon-text-secondary">
                  {searchQuery ? 'No matching options' : 'No options available'}
                </div>
              ) : (
                <>
                  {isGrouped ? (
                    Array.from(groups.entries()).map(([groupLabel, groupOptions]) => (
                      <div key={groupLabel}>
                        <div className="px-3 py-1.5 text-xs font-medium text-quanteon-text-secondary uppercase tracking-wider bg-quanteon-bg-secondary border-b border-quanteon-border">
                          {groupLabel}
                        </div>
                        {groupOptions
                          .filter((opt) =>
                            searchQuery
                              ? opt.label.toLowerCase().includes(searchQuery.toLowerCase()) ||
                                opt.value.toLowerCase().includes(searchQuery.toLowerCase())
                              : true,
                          )
                          .map((option, index) => (
                            <OptionItem
                              key={option.value}
                              option={option}
                              isSelected={selectedValues.includes(option.value)}
                              isHighlighted={highlightedIndex === index}
                              onSelect={handleSelect}
                              multiple={multiple}
                              size={size}
                            />
                          ))}
                      </div>
                    ))
                  ) : (
                    filteredOptions.map((option, index) => (
                      <OptionItem
                        key={option.value}
                        option={option}
                        isSelected={selectedValues.includes(option.value)}
                        isHighlighted={highlightedIndex === index}
                        onSelect={handleSelect}
                        multiple={multiple}
                        size={size}
                      />
                    ))
                  )}
                </>
              )}
            </motion.div>
          )}
        </AnimatePresence>

        {error && (
          <p
            id={errorId}
            className={cn(
              'text-quanteon-error flex items-center gap-1 mt-1.5',
              size === 'sm' && 'text-xs',
              size === 'md' && 'text-sm',
              size === 'lg' && 'text-base',
            )}
            role="alert"
          >
            <svg
              className="h-3.5 w-3.5 flex-shrink-0"
              viewBox="0 0 24 24"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm1 15h-2v-2h2v2zm0-4h-2V7h2v6z" />
            </svg>
            {error}
          </p>
        )}
        {helperText && !error && (
          <p
            id={helperId}
            className={cn(
              'text-quanteon-text-secondary mt-1.5',
              size === 'sm' && 'text-xs',
              size === 'md' && 'text-sm',
              size === 'lg' && 'text-base',
            )}
          >
            {helperText}
          </p>
        )}
      </div>
    );
  },
);

interface OptionItemProps {
  option: SelectOption;
  isSelected: boolean;
  isHighlighted: boolean;
  onSelect: (option: SelectOption) => void;
  multiple: boolean;
  size: 'sm' | 'md' | 'lg';
}

const optionSizeStyles = {
  sm: 'px-3 py-1.5',
  md: 'px-4 py-2',
  lg: 'px-5 py-2.5',
};

function OptionItem({
  option,
  isSelected,
  isHighlighted,
  onSelect,
  multiple,
  size,
}: OptionItemProps) {
  const handleClick = () => onSelect(option);
  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onSelect(option);
    }
  };

  return (
    <button
      type="button"
      role="option"
      aria-selected={isSelected}
      aria-disabled={option.disabled}
      disabled={option.disabled}
      onClick={handleClick}
      onKeyDown={handleKeyDown}
      className={cn(
        'w-full flex items-center gap-2',
        'hover:bg-quanteon-primary/10',
        'focus:outline-none focus:bg-quanteon-primary/10',
        option.disabled && 'opacity-40 cursor-not-allowed',
        isSelected && 'bg-quanteon-primary/10 text-quanteon-primary',
        optionSizeStyles[size],
      )}
      tabIndex={isHighlighted ? 0 : -1}
    >
      {multiple ? (
        <span className={cn('flex-shrink-0', isSelected ? 'text-quanteon-primary' : 'text-quanteon-border')}>
          {isSelected ? (
            <svg className="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3">
              <polyline points="20 6 9 17 4 12" />
            </svg>
          ) : (
            <svg className="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <rect x="3" y="3" width="18" height="18" rx="2" />
            </svg>
          )}
        </span>
      ) : (
        <span className="flex-shrink-0 w-4 h-4">
          {isSelected && (
            <Check className="h-4 w-4 text-quanteon-primary" />
          )}
        </span>
      )}
      <span className="truncate flex-1">{option.label}</span>
    </button>
  );
}

Select.displayName = 'Select';