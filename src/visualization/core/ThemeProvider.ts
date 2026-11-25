/**
 * Theme Provider - Quanteon Visualization Library
 *
 * Manages theme registration, resolution, and CSS variable generation.
 * Follows dataviz methodology: themes are selected (not auto-flipped),
 * dark mode is explicit, light/dark tokens defined in CSS.
 */

import { Theme } from '../types/chart';
import { defaultLightTheme } from '../themes/defaultLight';
import { defaultDarkTheme } from '../themes/defaultDark';

export class ThemeProvider {
  private themes: Map<string, Theme> = new Map();
  private defaultLight: Theme;
  private defaultDark: Theme;

  constructor() {
    this.defaultLight = defaultLightTheme;
    this.defaultDark = defaultDarkTheme;
    this.registerTheme(this.defaultLight);
    this.registerTheme(this.defaultDark);
  }

  registerTheme(theme: Theme): void {
    const key = `${theme.name}-${theme.mode}`;
    this.themes.set(key, theme);
  }

  getTheme(name: string, mode: 'light' | 'dark'): Theme {
    const key = `${name}-${mode}`;
    const theme = this.themes.get(key);
    if (theme) return theme;

    // Fallback to defaults
    if (mode === 'light') return this.defaultLight;
    return this.defaultDark;
  }

  getDefaultTheme(mode: 'light' | 'dark'): Theme {
    return mode === 'light' ? this.defaultLight : this.defaultDark;
  }

  getThemeForMode(mode: 'light' | 'dark' | 'auto'): Theme {
    if (mode === 'auto') {
      // In browser, check prefers-color-scheme
      if (typeof window !== 'undefined' && window.matchMedia) {
        return window.matchMedia('(prefers-color-scheme: dark)').matches
          ? this.defaultDark
          : this.defaultLight;
      }
      return this.defaultLight;
    }
    return this.getDefaultTheme(mode);
  }

  getCSSVariables(theme: Theme): Record<string, string> {
    const vars: Record<string, string> = {
      '--surface-1': theme.surface,
      '--surface-elevated': theme.surfaceElevated,
      '--page-plane': theme.pagePlane,
      '--text-primary': theme.textPrimary,
      '--text-secondary': theme.textSecondary,
      '--text-muted': theme.textMuted,
      '--gridline': theme.gridline,
      '--baseline': theme.baseline,
      '--border': theme.border,
      '--delta-up-good': theme.deltaUpGood,
      '--delta-down-good': theme.deltaDownGood,
      '--texture-pattern': theme.texturePattern
    };

    // Categorical series
    theme.categorical.slots.forEach((color, i) => {
      vars[`--series-${i + 1}`] = color;
    });

    // Sequential ramp
    Object.entries(theme.sequential.steps).forEach(([step, color]) => {
      vars[`--sequential-${step}`] = color;
    });

    // Diverging
    Object.entries(theme.diverging.positive.steps).forEach(([step, color]) => {
      vars[`--diverging-pos-${step}`] = color;
    });
    Object.entries(theme.diverging.negative.steps).forEach(([step, color]) => {
      vars[`--diverging-neg-${step}`] = color;
    });
    vars['--diverging-mid'] = theme.diverging.midpoint;

    // Status
    vars['--status-good'] = theme.status.good;
    vars['--status-warning'] = theme.status.warning;
    vars['--status-serious'] = theme.status.serious;
    vars['--status-critical'] = theme.status.critical;

    return vars;
  }

  injectCSSVariables(theme: Theme, root: HTMLElement = document.documentElement): void {
    const vars = this.getCSSVariables(theme);
    Object.entries(vars).forEach(([key, value]) => {
      root.style.setProperty(key, value);
    });

    // Set color-scheme for form controls
    root.style.setProperty('color-scheme', theme.mode);
  }

  createThemeStyleElement(theme: Theme, selector: string = '.viz-root'): HTMLStyleElement {
    const vars = this.getCSSVariables(theme);
    const style = document.createElement('style');

    let css = `${selector} {\n`;
    Object.entries(vars).forEach(([key, value]) => {
      css += `  ${key}: ${value};\n`;
    });
    css += `  color-scheme: ${theme.mode};\n`;
    css += `}\n`;

    // Dark mode media query (OS preference)
    if (theme.mode === 'dark') {
      css += `@media (prefers-color-scheme: dark) {\n`;
      css += `  :root:where(:not([data-theme="light"])) ${selector} {\n`;
      Object.entries(vars).forEach(([key, value]) => {
        css += `    ${key}: ${value};\n`;
      });
      css += `    color-scheme: dark;\n`;
      css += `  }\n`;
      css += `}\n`;
    }

    // Explicit dark theme via data-theme attribute (user toggle wins)
    css += `:root[data-theme="dark"] ${selector} {\n`;
    const darkTheme = this.getDefaultTheme('dark');
    const darkVars = this.getCSSVariables(darkTheme);
    Object.entries(darkVars).forEach(([key, value]) => {
      css += `  ${key}: ${value};\n`;
    });
    css += `  color-scheme: dark;\n`;
    css += `}\n`;

    // Explicit light theme via data-theme attribute
    css += `:root[data-theme="light"] ${selector} {\n`;
    const lightVars = this.getCSSVariables(this.getDefaultTheme('light'));
    Object.entries(lightVars).forEach(([key, value]) => {
      css += `  ${key}: ${value};\n`;
    });
    css += `  color-scheme: light;\n`;
    css += `}\n`;

    style.textContent = css;
    return style;
  }

  listThemes(): Array<{ name: string; mode: 'light' | 'dark' }> {
    return Array.from(this.themes.values()).map(t => ({ name: t.name, mode: t.mode }));
  }
}

// Singleton instance
export const themeProvider = new ThemeProvider();

// Utility to resolve theme from config
export function resolveTheme(configTheme: 'light' | 'dark' | 'auto' | undefined): Theme {
  return themeProvider.getThemeForMode(configTheme ?? 'auto');
}