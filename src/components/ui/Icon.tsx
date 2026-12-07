import React, { forwardRef, type SVGAttributes, type ComponentType } from 'react';
import { motion } from 'framer-motion';
import * as LucideIcons from 'lucide-react';
import { cn } from '@/utils/cn';

export type IconName = keyof typeof LucideIcons | (string & {});

export type IconSize = 'xs' | 'sm' | 'md' | 'lg' | 'xl' | '2xl' | number;

export type IconWeight = 'thin' | 'light' | 'normal' | 'bold';

export interface IconProps extends Omit<SVGAttributes<SVGSVGElement>, 'ref'> {
  name: IconName;
  size?: IconSize;
  weight?: IconWeight;
  color?: string;
  className?: string;
  animated?: boolean;
  animationType?: 'spin' | 'pulse' | 'bounce' | 'shake';
  'aria-label'?: string;
  'aria-hidden'?: boolean;
}

const sizeMap: Record<string, string> = {
  xs: 'h-3 w-3',
  sm: 'h-4 w-4',
  md: 'h-5 w-5',
  lg: 'h-6 w-6',
  xl: 'h-8 w-8',
  '2xl': 'h-10 w-10',
};

const weightMap: Record<IconWeight, number> = {
  thin: 1,
  light: 1.5,
  normal: 2,
  bold: 2.5,
};

type LucideComponent = React.ForwardRefExoticComponent<
  LucideIcons.LucideProps & React.RefAttributes<SVGSVGElement>
>;

function resolveLucideIcon(name: IconName): LucideComponent | undefined {
  const map = LucideIcons as unknown as Record<string, LucideComponent | undefined>;
  if (map[name]) return map[name];
  const pascal = name
    .split('-')
    .map((part) => (part ? part.charAt(0).toUpperCase() + part.slice(1) : ''))
    .join('');
  return map[pascal];
}

export const Icon = forwardRef<SVGSVGElement, IconProps>(
  (
    {
      name,
      size = 'md',
      weight = 'normal',
      color,
      className,
      animated = false,
      animationType = 'spin',
      'aria-label': ariaLabel,
      'aria-hidden': ariaHidden = !ariaLabel,
      ...props
    },
    ref,
  ) => {
    const LucideIcon = resolveLucideIcon(name);

    if (!LucideIcon) {
      console.warn(`Icon "${name}" not found in lucide-react`);
      return null;
    }

    const sizeClass = typeof size === 'number' ? `h-[${size}px] w-[${size}px]` : sizeMap[size] || sizeMap.md;

    const animationClasses = animated
      ? animationType === 'spin'
        ? 'animate-spin'
        : animationType === 'pulse'
        ? 'animate-pulse'
        : animationType === 'bounce'
        ? 'animate-bounce'
        : animationType === 'shake'
        ? 'animate-[shake_0.5s_ease-in-out]'
        : ''
      : '';

    return (
      <LucideIcon
        ref={ref}
        className={cn(
          'inline-block',
          sizeClass,
          animationClasses,
          className,
        )}
        strokeWidth={weightMap[weight]}
        stroke={color || 'currentColor'}
        aria-label={ariaLabel}
        aria-hidden={ariaHidden}
        {...props}
      />
    );
  },
);

Icon.displayName = 'Icon';

export interface IconButtonProps extends Omit<React.ButtonHTMLAttributes<HTMLButtonElement>, 'children'> {
  icon: IconName;
  size?: IconSize;
  weight?: IconWeight;
  color?: string;
  variant?: 'ghost' | 'outline' | 'solid' | 'soft';
  rounded?: 'none' | 'sm' | 'md' | 'lg' | 'full';
  children?: React.ReactNode;
  loading?: boolean;
  'aria-label'?: string;
}

const variantStyles = {
  ghost: 'bg-transparent hover:bg-quanteon-bg-elevated text-quanteon-text-secondary hover:text-quanteon-text-primary',
  outline: 'bg-transparent border border-quanteon-border text-quanteon-text-primary hover:bg-quanteon-bg-elevated',
  solid: 'bg-quanteon-primary text-quanteon-bg hover:bg-quanteon-primary/90',
  soft: 'bg-quanteon-primary/15 text-quanteon-primary hover:bg-quanteon-primary/25',
};

const roundedStyles = {
  none: 'rounded-none',
  sm: 'rounded-sm',
  md: 'rounded-md',
  lg: 'rounded-lg',
  full: 'rounded-full',
};

const sizeStyles: Record<string, string> = {
  xs: 'p-1.5',
  sm: 'p-2',
  md: 'p-2.5',
  lg: 'p-3',
  xl: 'p-4',
  '2xl': 'p-5',
};

const iconSizeMap: Record<string, string> = {
  xs: 'h-3.5 w-3.5',
  sm: 'h-4 w-4',
  md: 'h-5 w-5',
  lg: 'h-6 w-6',
  xl: 'h-7 w-7',
  '2xl': 'h-8 w-8',
};

export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(
  (
    {
      icon,
      size = 'md',
      weight = 'normal',
      color,
      variant = 'ghost',
      rounded = 'md',
      children,
      loading = false,
      className,
      disabled,
      'aria-label': ariaLabel,
      ...props
    },
    ref,
  ) => {
    const LucideIcon = resolveLucideIcon(icon);

    if (!LucideIcon) {
      console.warn(`Icon "${icon}" not found in lucide-react`);
      return null;
    }

    const isDisabled = disabled || loading;
    const sizeKey = typeof size === 'number' ? 'md' : size;

    return (
      <button
        ref={ref}
        type="button"
        disabled={isDisabled}
        aria-label={ariaLabel}
        aria-busy={loading}
        aria-disabled={isDisabled}
        className={cn(
          'inline-flex items-center justify-center transition-all duration-200',
          'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-quanteon-primary/40 focus-visible:ring-offset-2 focus-visible:ring-offset-quanteon-bg',
          'disabled:opacity-50 disabled:cursor-not-allowed',
          'active:scale-[0.95]',
          variantStyles[variant],
          roundedStyles[rounded],
          sizeStyles[sizeKey] || sizeStyles.md,
          className,
        )}
        {...props}
      >
        {loading ? (
          <motion.svg
            className="animate-spin h-5 w-5"
            xmlns="http://www.w3.org/2000/svg"
            fill="none"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <circle
              className="opacity-25"
              cx="12"
              cy="12"
              r="10"
              stroke="currentColor"
              strokeWidth="3"
            />
            <path
              className="opacity-75"
              fill="currentColor"
              d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"
            />
          </motion.svg>
        ) : (
          <LucideIcon
            className={cn(iconSizeMap[sizeKey] || iconSizeMap.md)}
            strokeWidth={weightMap[weight]}
            stroke={color || 'currentColor'}
            aria-hidden="true"
          />
        )}
        {children && <span className="ml-2">{children}</span>}
      </button>
    );
  },
);

IconButton.displayName = 'IconButton';

export const createIcon = (name: IconName): ComponentType<Omit<IconProps, 'name'>> => {
  const Component = forwardRef<SVGSVGElement, Omit<IconProps, 'name'>>(
    (props, ref) => <Icon ref={ref} name={name} {...props} />,
  );
  Component.displayName = `Icon${name.charAt(0).toUpperCase() + name.slice(1)}`;
  return Component;
};

export const CommonIcons = {
  // Navigation
  chevronLeft: createIcon('chevron-left'),
  chevronRight: createIcon('chevron-right'),
  chevronUp: createIcon('chevron-up'),
  chevronDown: createIcon('chevron-down'),
  chevronsLeft: createIcon('chevrons-left'),
  chevronsRight: createIcon('chevrons-right'),
  chevronsUp: createIcon('chevrons-up'),
  chevronsDown: createIcon('chevrons-down'),

  // Actions
  plus: createIcon('plus'),
  minus: createIcon('minus'),
  x: createIcon('x'),
  check: createIcon('check'),
  checkCircle: createIcon('check-circle'),
  checkSquare: createIcon('check-square'),
  search: createIcon('search'),
  filter: createIcon('filter'),
  settings: createIcon('settings'),
  moreHorizontal: createIcon('more-horizontal'),
  moreVertical: createIcon('more-vertical'),

  // File/Document
  file: createIcon('file'),
  fileText: createIcon('file-text'),
  folder: createIcon('folder'),
  folderOpen: createIcon('folder-open'),
  download: createIcon('download'),
  upload: createIcon('upload'),
  copy: createIcon('copy'),
  edit: createIcon('edit'),
  trash: createIcon('trash-2'),
  save: createIcon('save'),

  // Data/Charts
  barChart: createIcon('bar-chart'),
  lineChart: createIcon('line-chart'),
  pieChart: createIcon('pie-chart'),
  activity: createIcon('activity'),
  trendingUp: createIcon('trending-up'),
  trendingDown: createIcon('trending-down'),

  // Layout
  grid: createIcon('grid'),
  list: createIcon('list'),
  columns: createIcon('columns'),
  rows: createIcon('rows'),
  maximize: createIcon('maximize'),
  minimize: createIcon('minimize'),
  expand: createIcon('expand'),
  shrink: createIcon('shrink'),

  // Status
  alertCircle: createIcon('alert-circle'),
  alertTriangle: createIcon('alert-triangle'),
  info: createIcon('info'),
  helpCircle: createIcon('help-circle'),
  checkCircle2: createIcon('check-circle-2'),
  xCircle: createIcon('x-circle'),

  // User/Account
  user: createIcon('user'),
  users: createIcon('users'),
  userPlus: createIcon('user-plus'),
  userMinus: createIcon('user-minus'),
  logIn: createIcon('log-in'),
  logOut: createIcon('log-out'),

  // Time/Calendar
  clock: createIcon('clock'),
  calendar: createIcon('calendar'),
  calendarDays: createIcon('calendar-days'),
  timer: createIcon('timer'),
  history: createIcon('history'),

  // Communication
  mail: createIcon('mail'),
  messageSquare: createIcon('message-square'),
  send: createIcon('send'),
  bell: createIcon('bell'),
  bellOff: createIcon('bell-off'),

  // Media
  play: createIcon('play'),
  pause: createIcon('pause'),
  stop: createIcon('stop'),
  skipBack: createIcon('skip-back'),
  skipForward: createIcon('skip-forward'),
  volume2: createIcon('volume-2'),
  volumeX: createIcon('volume-x'),

  // System
  cpu: createIcon('cpu'),
  database: createIcon('database'),
  server: createIcon('server'),
  hardDrive: createIcon('hard-drive'),
  monitor: createIcon('monitor'),
  smartphone: createIcon('smartphone'),
  tablet: createIcon('tablet'),
  wifi: createIcon('wifi'),
  wifiOff: createIcon('wifi-off'),
  bluetooth: createIcon('bluetooth'),
  usb: createIcon('usb'),

  // Arrows/Directions
  arrowUp: createIcon('arrow-up'),
  arrowDown: createIcon('arrow-down'),
  arrowLeft: createIcon('arrow-left'),
  arrowRight: createIcon('arrow-right'),
  arrowUpRight: createIcon('arrow-up-right'),
  arrowDownRight: createIcon('arrow-down-right'),
  arrowUpLeft: createIcon('arrow-up-left'),
  arrowDownLeft: createIcon('arrow-down-left'),
  move: createIcon('move'),
  resize: createIcon('resize'),

  // Math/Science
  sigma: createIcon('sigma'),
  pi: createIcon('pi'),
  infinity: createIcon('infinity'),
  function: createIcon('function'),
  lambda: createIcon('lambda'),

  // Misc
  eye: createIcon('eye'),
  eyeOff: createIcon('eye-off'),
  lock: createIcon('lock'),
  unlock: createIcon('unlock'),
  key: createIcon('key'),
  shield: createIcon('shield'),
  flag: createIcon('flag'),
  bookmark: createIcon('bookmark'),
  tag: createIcon('tag'),
  hash: createIcon('hash'),
  link: createIcon('link'),
  link2: createIcon('link-2'),
  unlink: createIcon('unlink'),
  share: createIcon('share'),
  share2: createIcon('share-2'),
  externalLink: createIcon('external-link'),
  github: createIcon('github'),
  gitlab: createIcon('gitlab'),
  twitter: createIcon('twitter'),
  linkedin: createIcon('linkedin'),
};

export default Icon;