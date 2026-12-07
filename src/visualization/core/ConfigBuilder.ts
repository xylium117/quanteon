/**
 * Config Builder - Quanteon Visualization Library
 *
 * Declarative, builder-pattern configuration with JSON/TOML serialization
 * for reproducibility. Follows dataviz methodology: config is data, not code.
 */

import {
  ChartConfig,
  Margin,
  AxisConfig,
  LegendConfig,
  TooltipConfig,
  CrosshairConfig,
  ExportConfig
} from '../types/chart';

export abstract class ChartConfigBuilder<T extends Omit<ChartConfig, 'xAxis' | 'yAxis'> & { xAxis?: any; yAxis?: any }> {
  protected config: Partial<T> = {};

  // Dimensions
  width(w: number): this { this.config.width = w; return this; }
  height(h: number): this { this.config.height = h; return this; }
  margin(m: Margin): this { this.config.margin = m; return this; }

  // Theme
  theme(t: 'light' | 'dark' | 'auto'): this { this.config.theme = t; return this; }
  customTheme(t: Partial<ChartConfig['customTheme']>): this { this.config.customTheme = t; return this; }

  // Titles
  title(t: string): this { this.config.title = t; return this; }
  subtitle(s: string): this { this.config.subtitle = s; return this; }
  footnote(f: string): this { this.config.footnote = f; return this; }

  // Axes
  xAxis(cfg: AxisConfig): this { this.config.xAxis = cfg; return this; }
  yAxis(cfg: AxisConfig): this { this.config.yAxis = cfg; return this; }

  // Legend
  legend(cfg: LegendConfig): this { this.config.legend = cfg; return this; }
  showLegend(show: boolean): this {
    this.config.legend = { ...this.config.legend, show };
    return this;
  }
  legendPosition(pos: LegendConfig['position']): this {
    this.config.legend = { ...this.config.legend, position: pos } as T['legend'];
    return this;
  }

  // Interaction
  interactive(enabled: boolean): this { this.config.interactive = enabled; return this; }
  tooltip(cfg: TooltipConfig): this { this.config.tooltip = cfg; return this; }
  enableTooltip(enabled: boolean): this {
    this.config.tooltip = { ...this.config.tooltip, enabled };
    return this;
  }
  crosshair(cfg: CrosshairConfig): this { this.config.crosshair = cfg; return this; }
  enableCrosshair(enabled: boolean): this {
    this.config.crosshair = { ...this.config.crosshair, enabled } as T['crosshair'];
    return this;
  }

  // Export
  export(cfg: ExportConfig): this { this.config.export = cfg; return this; }
  exportFormats(formats: NonNullable<ChartConfig['export']>['formats']): this {
    this.config.export = { ...this.config.export, formats };
    return this;
  }

  // Accessibility
  texture(enabled: boolean): this { this.config.texture = enabled; return this; }
  ariaLabel(label: string): this { this.config.ariaLabel = label; return this; }
  ariaDescribedBy(id: string): this { this.config.ariaDescribedBy = id; return this; }

  // Animation
  animation(enabled: boolean): this { this.config.animation = enabled; return this; }
  animationDuration(ms: number): this { this.config.animationDuration = ms; return this; }
  animationEasing(easing: string): this { this.config.animationEasing = easing; return this; }

  abstract build(): T;

  // Serialization
  toJSON(): string {
    return JSON.stringify(this.config, null, 2);
  }

  toTOML(): string {
    return this.objectToTOML(this.config as Record<string, any>);
  }

  // Deserialization
  static fromJSON<T extends ChartConfig>(json: string): Partial<T> {
    return JSON.parse(json);
  }

  static fromTOML<T extends ChartConfig>(toml: string): Partial<T> {
    return this.parseTOML(toml) as Partial<T>;
  }

  protected objectToTOML(obj: Record<string, any>, prefix = ''): string {
    let result = '';
    for (const [key, value] of Object.entries(obj)) {
      const fullKey = prefix ? `${prefix}.${key}` : key;
      if (value === null || value === undefined) continue;
      if (Array.isArray(value)) {
        if (value.length > 0 && typeof value[0] === 'object') {
          value.forEach((item, i) => {
            result += this.objectToTOML(item, `${fullKey}[${i}]`);
          });
        } else {
          result += `${fullKey} = ${JSON.stringify(value)}\n`;
        }
      } else if (typeof value === 'object') {
        result += this.objectToTOML(value, fullKey);
      } else {
        result += `${fullKey} = ${JSON.stringify(value)}\n`;
      }
    }
    return result;
  }

  private static parseTOML(toml: string): Record<string, any> {
    const result: Record<string, any> = {};
    const lines = toml.split('\n');
    let currentObj = result;
    let currentPath: string[] = [];

    for (const line of lines) {
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith('#')) continue;

      const match = trimmed.match(/^([a-zA-Z_][a-zA-Z0-9_.\[\]]*)\s*=\s*(.+)$/);
      if (match) {
        const [, key, value] = match;
        const parts = key.split('.');
        let target = result;

        for (let i = 0; i < parts.length - 1; i++) {
          const part = parts[i];
          const arrayMatch = part.match(/^(.+)\[(\d+)\]$/);
          if (arrayMatch) {
            const [, arrName, index] = arrayMatch;
            if (!target[arrName]) target[arrName] = [];
            target[arrName][parseInt(index)] = target[arrName][parseInt(index)] || {};
            target = target[arrName][parseInt(index)];
          } else {
            target[part] = target[part] || {};
            target = target[part];
          }
        }

        const lastPart = parts[parts.length - 1];
        const arrayMatch = lastPart.match(/^(.+)\[(\d+)\]$/);
        let parsedValue: any;
        try {
          parsedValue = JSON.parse(value);
        } catch {
          parsedValue = value.replace(/^"|"$/g, '');
        }

        if (arrayMatch) {
          const [, arrName, index] = arrayMatch;
          if (!target[arrName]) target[arrName] = [];
          target[arrName][parseInt(index)] = parsedValue;
        } else {
          target[lastPart] = parsedValue;
        }
      }
    }

    return result;
  }
}

// Base chart config builder with common defaults
export class BaseChartConfigBuilder extends ChartConfigBuilder<ChartConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 40, left: 60 },
      theme: 'auto',
      interactive: true,
      animation: true,
      animationDuration: 300,
      animationEasing: 'cubic-bezier(0.4, 0, 0.2, 1)',
      legend: { show: true, position: 'bottom', orientation: 'horizontal' },
      tooltip: { enabled: true, showAllSeries: true },
      crosshair: { enabled: true, snapToData: true },
      export: { formats: ['svg', 'png', 'html'] }
    };
  }

  build(): ChartConfig {
    return this.config as ChartConfig;
  }
}

// Factory function for creating configs with defaults
export function createChartConfig<T extends ChartConfig>(
  builder: ChartConfigBuilder<T>
): T {
  return builder.build();
}