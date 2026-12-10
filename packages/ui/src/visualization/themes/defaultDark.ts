/**
 * Default Dark Theme - Quanteon Visualization Library
 *
 * Validated against surface #1a1a19 per dataviz methodology.
 * Same hue families as light theme, stepped for dark surface contrast.
 * All palettes pass the six checks on dark surface.
 *
 * Reference: dataviz/references/palette.md
 */

import { Theme } from '../types/chart';

export const defaultDarkTheme: Theme = {
  name: 'quanteon-dark',
  mode: 'dark',

  // Surfaces - validated against #1a1a19
  surface: '#1a1a19',
  surfaceElevated: '#232322',
  pagePlane: '#0d0d0d',

  // Text - primary meets 4.5:1 on surface, secondary 3:1, muted decorative
  textPrimary: '#f0efec',
  textSecondary: '#c3c2b7',
  textMuted: '#898781',
  textOnFill: '#ffffff', // Override per fill luminance in palette.md

  // Categorical palette - same 8 hues, stepped for dark surface
  // OKLCH L ~ 0.48-0.67, >= 3:1 on dark surface
  // Adjacent pairs validated: worst CVD Delta E 8.4, normal vision 19.3
  // Slots 1-3 validate all-pairs for scatter/bubble/choropleth/small-multiples
  categorical: {
    slots: [
      '#3987e5',  // Slot 1: blue (lightened from #2a78d6)
      '#d95926',  // Slot 2: orange
      '#199e70',  // Slot 3: aqua
      '#c98500',  // Slot 4: yellow
      '#d55181',  // Slot 5: magenta
      '#0ca30c',  // Slot 6: green (lightened, matches status.good)
      '#9085e9',  // Slot 7: violet
      '#e66767'   // Slot 8: red
    ] as const
  },

  // Sequential ramp - blue hue, steps adjusted for dark surface
  // Lightest steps recede toward surface; for ordinal start no darker than 600
  sequential: {
    hue: 'blue',
    steps: {
      100: '#0d366b',   // Darkest - near surface
      150: '#104281',
      200: '#184f95',
      250: '#1c5cab',
      300: '#256abf',
      350: '#2a78d6',
      400: '#3987e5',
      450: '#5598e7',
      500: '#6da7ec',
      550: '#86b6ef',
      600: '#9ec5f4',   // Lightest for ordinal (2.15:1 on dark surface)
      650: '#b7d3f6',
      700: '#cde2fb'
    }
  },

  // Diverging palette - blue <-> red, neutral midpoint #383835
  diverging: {
    positive: {
      hue: 'blue',
      steps: {
        100: '#0d366b',
        200: '#184f95',
        300: '#2a78d6',
        400: '#3987e5',
        500: '#5598e7',
        600: '#86b6ef',
        700: '#cde2fb'
      }
    },
    negative: {
      hue: 'red',
      steps: {
        100: '#a02b2b',
        200: '#d03b3b',
        300: '#e85c5c',
        400: '#f08282',
        500: '#f5a9a9',
        600: '#f9cbcb',
        700: '#fce8e8'
      }
    },
    midpoint: '#383835'
  },

  // Status palette - fixed, same steps as light
  // All clear 3:1 on dark surface (#1a1a19)
  // Good = #0ca30c (5.19:1), matches categorical slot 6
  status: {
    good: '#0ca30c',
    warning: '#fab219',
    serious: '#ec835a',
    critical: '#d03b3b'
  },

  // Chart chrome
  gridline: '#2c2c2a',       // Hairline (1px), solid, recessive
  baseline: '#383835',       // Axis baseline
  border: 'rgba(255,255,255,0.10)', // Hairline ring

  // Delta colors
  deltaUpGood: '#0ca30c',    // Success text on dark (same as status.good)
  deltaDownGood: '#e66767',  // Series red for down-is-bad

  // Texture - 45° and 135° hand-drawn lines, tone-on-tone
  texturePattern: 'quanteon-texture-45-dark'
};

export function getDarkThemeCSSVariables(): Record<string, string> {
  const t = defaultDarkTheme;
  return {
    '--surface-1': t.surface,
    '--surface-elevated': t.surfaceElevated,
    '--page-plane': t.pagePlane,
    '--text-primary': t.textPrimary,
    '--text-secondary': t.textSecondary,
    '--text-muted': t.textMuted,
    '--series-1': t.categorical.slots[0],
    '--series-2': t.categorical.slots[1],
    '--series-3': t.categorical.slots[2],
    '--series-4': t.categorical.slots[3],
    '--series-5': t.categorical.slots[4],
    '--series-6': t.categorical.slots[5],
    '--series-7': t.categorical.slots[6],
    '--series-8': t.categorical.slots[7],
    '--sequential-100': t.sequential.steps[100],
    '--sequential-200': t.sequential.steps[200],
    '--sequential-300': t.sequential.steps[300],
    '--sequential-400': t.sequential.steps[400],
    '--sequential-500': t.sequential.steps[500],
    '--sequential-600': t.sequential.steps[600],
    '--sequential-700': t.sequential.steps[700],
    '--diverging-pos-100': t.diverging.positive.steps[100],
    '--diverging-pos-300': t.diverging.positive.steps[300],
    '--diverging-pos-500': t.diverging.positive.steps[500],
    '--diverging-pos-700': t.diverging.positive.steps[700],
    '--diverging-neg-100': t.diverging.negative.steps[100],
    '--diverging-neg-300': t.diverging.negative.steps[300],
    '--diverging-neg-500': t.diverging.negative.steps[500],
    '--diverging-neg-700': t.diverging.negative.steps[700],
    '--diverging-mid': t.diverging.midpoint,
    '--status-good': t.status.good,
    '--status-warning': t.status.warning,
    '--status-serious': t.status.serious,
    '--status-critical': t.status.critical,
    '--gridline': t.gridline,
    '--baseline': t.baseline,
    '--border': t.border,
    '--delta-up-good': t.deltaUpGood,
    '--delta-down-good': t.deltaDownGood
  };
}