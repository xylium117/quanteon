import React, { forwardRef, useEffect, useRef, type ReactNode } from "react";
import { cn } from "@/utils/cn";
import katex from "katex";
import "katex/dist/katex.min.css";

export type LaTeXDisplayMode = "inline" | "block";

export interface LaTeXProps {
  children: ReactNode;
  displayMode?: LaTeXDisplayMode;
  errorColor?: string;
  className?: string;
  onError?: (error: Error) => void;
}

function renderMath(
  content: string,
  displayMode: LaTeXDisplayMode,
  errorColor: string,
): React.ReactElement | string {
  try {
    const html = katex.renderToString(content, {
      displayMode: displayMode === "block",
      throwOnError: true,
      strict: false,
      trust: true,
    });
    return <span dangerouslySetInnerHTML={{ __html: html }} />;
  } catch (error) {
    return (
      <span
        className="font-mono text-sm"
        style={{ color: errorColor, borderBottom: `1px dashed ${errorColor}` }}
        title={error instanceof Error ? error.message : "LaTeX render error"}
      >
        {content}
      </span>
    );
  }
}

export const LaTeX = forwardRef<HTMLSpanElement, LaTeXProps>(
  (
    {
      children,
      displayMode = "inline",
      errorColor = "currentColor",
      className,
      onError,
    },
    ref,
  ) => {
    const content = typeof children === "string" ? children : String(children);
    const elementRef = useRef<HTMLSpanElement>(null);

    useEffect(() => {
      if (!elementRef.current) return;

      try {
        katex.render(content, elementRef.current, {
          displayMode: displayMode === "block",
          throwOnError: true,
          strict: false,
          trust: true,
        });
      } catch (error) {
        const err = error instanceof Error ? error : new Error(String(error));
        onError?.(err);
        elementRef.current.innerHTML = "";
        const errorSpan = document.createElement("span");
        errorSpan.className = "font-mono text-sm";
        errorSpan.style.color = errorColor;
        errorSpan.style.borderBottom = `1px dashed ${errorColor}`;
        errorSpan.title = err.message;
        errorSpan.textContent = content;
        elementRef.current.appendChild(errorSpan);
      }
    }, [content, displayMode, errorColor, onError]);

    return (
      <span
        ref={(el) => {
          elementRef.current = el;
          if (ref) {
            if (typeof ref === "function") ref(el);
            else ref.current = el;
          }
        }}
        className={cn(
          "relative",
          displayMode === "block" && "block my-2 overflow-x-auto",
          displayMode === "inline" && "inline-block align-middle",
          className,
        )}
        data-latex={content}
      />
    );
  },
);

LaTeX.displayName = "LaTeX";

export const LaTeXBlock = ({
  children,
  ...props
}: Omit<LaTeXProps, "displayMode">) => (
  <LaTeX displayMode="block" {...props}>
    {children}
  </LaTeX>
);

export const LaTeXInline = ({
  children,
  ...props
}: Omit<LaTeXProps, "displayMode">) => (
  <LaTeX displayMode="inline" {...props}>
    {children}
  </LaTeX>
);
