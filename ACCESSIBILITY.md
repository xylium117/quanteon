# Accessibility Statement

Quanteon is a solo-maintained open-source project by **Ayushman Sarkar** (`xylium117`). We are committed to making Quanteon usable by as many people as possible, regardless of ability or assistive technology.

## Target Standard

We strive toward **WCAG 2.1 Level AA** conformance across our web interfaces (`@quanteon/app` and the Documentation Portal) and clear, legible terminal output in the `qnt` CLI.

## Scope

This statement applies to:

- **Web Workbench** (`@quanteon/app`)
- **Documentation Portal** (`docs/`, hosted at [xylium117.github.io/quanteon](https://xylium117.github.io/quanteon/))
- **Unified CLI** (`qnt`)
- **Generated Charts & Visualizations** (`qvizz`)

## Current Accessibility Measures

- **Semantic Markup & Landmarks**: HTML documents declare `lang="en"`, descriptive `<title>` elements, and structured headings.
- **ARIA Support on Interactive Primitives**: Core UI controls in `GlassPrimitives.tsx` expose explicit ARIA semantics, including `role="dialog"`, `aria-modal="true"`, `role="listbox"`, `role="option"`, `aria-expanded`, `aria-selected`, and descriptive `aria-label` attributes on icon and stepper buttons.
- **Keyboard Navigation**: Interactive modals, dropdowns, tabs, and form controls are designed to be operable via keyboard.
- **Selectable Colour Themes & Legible Typography**: The web workbench and documentation portal offer multiple colour themes and pair `Space Grotesk` with `JetBrains Mono` for clear numeric and code legibility.

## Known Limitations

As an actively evolving scientific computing project maintained by a single developer, some areas currently have limitations:

- **Data Visualizations**: Interactive Recharts charts and `qvizz`-generated SVG/HTML plots may have incomplete screen-reader narration for dense series, tooltips, or hover states.
- **Mathematical & Diagram Rendering**: Complex KaTeX formulas and Mermaid flow diagrams may not be fully announced by all screen readers.
- **High-Density Quantitative Tables**: Large simulation, portfolio, and backtest tables can require horizontal scrolling on narrow viewports or high zoom levels.
- **Neon / Glassmorphic Contrast & Motion**: Certain neon accent combinations over translucent glass surfaces may have reduced contrast, and some UI animations do not yet uniformly honour `prefers-reduced-motion`.

## Reporting an Accessibility Barrier

If you encounter an accessibility issue or have a suggestion to improve usability, please open an issue using our dedicated template:

- [Report an Accessibility Issue](https://github.com/xylium117/quanteon/issues/new?template=accessibility.yml)

When reporting, please include:

1. The affected surface (Web Workbench, Documentation Portal, `qnt` CLI, or `qvizz` charts).
2. Steps to reproduce the barrier.
3. Your operating system, browser, and any assistive technology used (if applicable).

As Quanteon is maintained by a single developer, please allow reasonable time for triage and remediation. Confirmed accessibility barriers are prioritized alongside functional bugs.

## License

This project is licensed under the [MIT License](LICENSE).
