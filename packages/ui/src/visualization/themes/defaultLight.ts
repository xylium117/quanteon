/**
 * Default Light Theme - Quanteon Visualization Library
 *
 * Validated against surface #fcfcfb per dataviz methodology.
 * All palettes pass the six checks: lightness band, chroma floor,
 * CVD separation (Delta E >= 8 target, >= 6 floor), normal vision (>= 15),
 * contrast (>= 3:1), documented palette only.
 *
 * Reference: dataviz/references/palette.md
 */

import { Theme } from '../types/chart';

export const defaultLightTheme: Theme = {
  name: 'quanteon-light',
  mode: 'light',

  // Surfaces - validated against #fcfcfb
  surface: '#fcfcfb',
  surfaceElevated: '#ffffff',
  pagePlane: '#f9f9f7',

  // Text - primary meets 4.5:1 on surface, secondary 3:1, muted decorative
  textPrimary: '#0b0b0b',
  textSecondary: '#52514e',
  textMuted: '#898781',
  textOnFill: '#ffffff', // Override per fill luminance in palette.md

  // Categorical palette - 8 slots, fixed order (CVD safety mechanism)
  // Order: blue, orange, aqua, yellow, magenta, green, violet, red
  // Adjacent pairs validated: worst CVD Delta E 9.1, normal vision 19.6
  // Slots 1-3 validate all-pairs for scatter/bubble/choropleth/small-multiples
  categorical: {
    slots: [
      '#2a78d6',  // Slot 1: blue
      '#eb6834',  // Slot 2: orange
      '#1baf7a',  // Slot 3: aqua
      '#eda100',  // Slot 4: yellow
      '#e87ba4',  // Slot 5: magenta
      '#008300',  // Slot 6: green
      '#6250d6',  // Slot 7: violet
      '#e34948'   // Slot 8: red
    ] as const
  },

  // Sequential ramp - single hue (blue), light->dark
  // Steps 100-700, step 100 is near-zero (allowed to recede toward surface)
  // For ordinal use (discrete ordered), start at step 250 (#86b6ef, 2.06:1)
  sequential: {
    hue: 'blue',
    steps: {
      100: '#cde2fb',
      150: '#b7d3f6',
      200: '#9ec5f4',
      250: '#86b6ef',
      300: '#6da7ec',
      350: '#5598e7',
      400: '#3987e5',
      450: '#2a78d6',
      500: '#256abf',
      550: '#1c5cab',
      600: '#184f95',
      650: '#104281',
      700: '#0d366b'
    }
  },

  // Diverging palette - blue <-> red (warm/cool poles)
  // Neutral midpoint is gray (#f0efec on light)
  // Equal step count per arm
  diverging: {
    positive: {
      hue: 'blue',
      steps: {
        100: '#cde2fb',
        200: '#9ec5f4',
        300: '#6da7ec',
        400: '#3987e5',
        500: '#256abf',
        600: '#184f95',
        700: '#0d366b'
      }
    },
    negative: {
      hue: 'red',
      steps: {
        100: '#fce8e8',
        200: '#f9cbcb',
        300: '#f5a9a9',
        400: '#f08282',
        500: '#e85c5c',
        600: '#d03b3b',
        700: '#a02b2b'
      }
    },
    midpoint: '#f0efec'
  },

  // Status palette - fixed, never themed
  // Good = #0ca30c (3.27:1 on light), Warning = #fab219 (1.79:1, icon+label required)
  // Serious = #ec835a (2.57:1, icon+label), Critical = #d03b3b (4.68:1)
  // Distinct from categorical slots so status never impersonates a series
  status: {
    good: '#0ca30c',
    warning: '#fab219',
    serious: '#ec835a',
    critical: '#d03b3b'
  },

  // Chart chrome
  gridline: '#e1e0d9',       // Hairline (1px), solid, recessive
  baseline: '#c3c2b7',       // Axis baseline
  border: 'rgba(11,11,11,0.10)', // Hairline ring

  // Delta colors
  deltaUpGood: '#006300',    // Success text on light
  deltaDownGood: '#d03b3b',  // Critical for down-is-bad

  // Texture - 45° and 135° hand-drawn lines, tone-on-tone
  // SVG pattern ID referenced by charts when texture enabled
  texturePattern: 'quanteon-texture-45'
};

export function getLightThemeCSSVariables(): Record<string, string> {
  const t = defaultLightTheme;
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