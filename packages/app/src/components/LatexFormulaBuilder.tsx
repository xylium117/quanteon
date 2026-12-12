import React, { useMemo, useRef } from "react";
import katex from "katex";
import "katex/dist/katex.min.css";

/**
 * Convert a Quanteon expression formula into clean display LaTeX.
 */
export function formulaToLatex(formula: string): string {
  if (!formula.trim()) return "\\text{(empty)}";
  let tex = formula.trim();

  // Common math functions -> LaTeX
  tex = tex.replace(/\bsqrt\(([^()]+)\)/g, "\\sqrt{$1}");
  tex = tex.replace(/\bexp\(([^()]+)\)/g, "e^{$1}");
  tex = tex.replace(/\bstep\(([^()]+)\)/g, "\\mathbf{1}_{\\{$1 \\ge 0\\}}");
  tex = tex.replace(/\bifelse\(([^,]+),([^,]+),([^)]+)\)/g, "\\begin{cases} $2 & \\text{if } $1 > 0 \\\\ $3 & \\text{otherwise} \\end{cases}");
  tex = tex.replace(/\babs\(([^()]+)\)/g, "\\left|$1\\right|");
  tex = tex.replace(/\b(log|ln|sin|cos|tan|min|max)\b/g, "\\$1");
  tex = tex.replace(/\bpi\b/gi, "\\pi");

  // Exponents like x^2 or (a+b)^2
  tex = tex.replace(/\^([a-zA-Z0-9_.]+)/g, "^{$1}");

  // Multiplication dot
  tex = tex.replace(/\s*\*\s*/g, " \\cdot ");

  // Subscript underscores in variable identifiers (e.g. pi_est -> pi_{\text{est}})
  tex = tex.replace(/\b([a-zA-Z]+)_([a-zA-Z0-9]+)\b/g, "$1_{\\text{$2}}");

  return tex;
}

export const LatexRender: React.FC<{
  latex: string;
  displayMode?: boolean;
  className?: string;
}> = ({ latex, displayMode = false, className = "" }) => {
  const html = useMemo(() => {
    try {
      return katex.renderToString(latex, {
        displayMode,
        throwOnError: false,
        strict: false,
      });
    } catch {
      return latex;
    }
  }, [latex, displayMode]);

  return (
    <span
      className={className}
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
};

const BUILDER_TOKENS: { label: string; insert: string; latex?: string }[] = [
  { label: "+", insert: " + " },
  { label: "−", insert: " - " },
  { label: "×", insert: " * " },
  { label: "÷", insert: " / " },
  { label: "xʸ", insert: "^2", latex: "x^2" },
  { label: "√", insert: "sqrt()", latex: "\\sqrt{x}" },
  { label: "eˣ", insert: "exp()", latex: "e^x" },
  { label: "ln", insert: "log()", latex: "\\ln" },
  { label: "|x|", insert: "abs()" },
  { label: "sin", insert: "sin()" },
  { label: "cos", insert: "cos()" },
  { label: "max", insert: "max(0, )" },
  { label: "min", insert: "min(, )" },
  { label: "1{·≥0}", insert: "step()", latex: "\\mathbf{1}_{\\ge 0}" },
  { label: "if", insert: "ifelse(, 1, 0)" },
  { label: "π", insert: "pi", latex: "\\pi" },
];

export const LatexExpressionBuilder: React.FC<{
  symbol: string;
  formula: string;
  availableSymbols: string[];
  onChange: (nextFormula: string) => void;
}> = ({ symbol, formula, availableSymbols, onChange }) => {
  const inputRef = useRef<HTMLInputElement>(null);

  const insertToken = (snippet: string) => {
    const el = inputRef.current;
    if (!el) {
      onChange(formula + snippet);
      return;
    }
    const start = el.selectionStart ?? formula.length;
    const end = el.selectionEnd ?? formula.length;
    const next = formula.slice(0, start) + snippet + formula.slice(end);
    onChange(next);
    window.requestAnimationFrame(() => {
      el.focus();
      const cursor = snippet.endsWith("()") ? start + snippet.length - 1 : start + snippet.length;
      el.setSelectionRange(cursor, cursor);
    });
  };

  const fullLatex = `${formulaToLatex(symbol || "y")} = ${formulaToLatex(formula)}`;

  return (
    <div className="flex flex-col gap-2.5">
      {/* Formula Input */}
      <input
        ref={inputRef}
        value={formula}
        onChange={(e) => onChange(e.target.value)}
        placeholder="e.g. sqrt(x^2 + y^2) or scale * step(1 - r2)"
        className="q-input w-full rounded-xl px-3 py-2 text-xs font-mono"
      />

      {/* Live KaTeX Preview */}
      <div className="flex items-center justify-between gap-2 rounded-xl border border-[var(--q-border)] bg-[color-mix(in_srgb,var(--q-primary)_6%,var(--q-bg-input))] px-3.5 py-2.5 overflow-x-auto">
        <LatexRender
          latex={fullLatex}
          className="text-sm text-[var(--q-text)]"
        />
        <span className="shrink-0 rounded-md border border-[var(--q-border)] px-1.5 py-0.5 font-mono text-[9px] uppercase text-[var(--q-text-dim)]">
          LaTeX
        </span>
      </div>

      {/* Clickable Variable Chips */}
      {availableSymbols.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[10px] font-semibold uppercase tracking-wider text-[var(--q-text-dim)] mr-1">
            Vars:
          </span>
          {availableSymbols.map((sym) => (
            <button
              key={sym}
              type="button"
              onClick={() => insertToken(sym)}
              className="rounded-lg border border-[color-mix(in_srgb,var(--q-primary)_35%,transparent)] bg-[color-mix(in_srgb,var(--q-primary)_12%,transparent)] px-2 py-0.5 font-mono text-[11px] font-semibold text-[var(--q-primary)] hover:bg-[var(--q-primary)] hover:text-slate-950 transition-colors cursor-pointer"
            >
              {sym}
            </button>
          ))}
        </div>
      )}

      {/* Clickable Math / LaTeX Function Palette */}
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="text-[10px] font-semibold uppercase tracking-wider text-[var(--q-text-dim)] mr-1">
          Build:
        </span>
        {BUILDER_TOKENS.map((tok) => (
          <button
            key={tok.label}
            type="button"
            onClick={() => insertToken(tok.insert)}
            className="rounded-lg border border-[var(--q-border)] bg-[var(--q-bg-input)] px-2 py-0.5 text-[11px] font-medium text-[var(--q-text)] hover:border-[var(--q-primary)] hover:text-[var(--q-primary)] transition-colors cursor-pointer"
          >
            {tok.latex ? <LatexRender latex={tok.latex} /> : tok.label}
          </button>
        ))}
      </div>
    </div>
  );
};
