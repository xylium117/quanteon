import React, { useEffect } from "react";
import { BookOpen, ExternalLink } from "lucide-react";
import { GlassCard, NeonButton } from "../components/GlassPrimitives";
import { DOCS_URL } from "../components/PageGuideModal";

export const DocumentationPage: React.FC = () => {
  useEffect(() => {
    window.open(DOCS_URL, "_blank", "noopener,noreferrer");
  }, []);

  return (
    <div className="flex flex-col gap-5">
      <GlassCard
        title="Quanteon Scientific Documentation"
        subtitle="Hosted at xylium117.github.io/quanteon"
        icon={BookOpen}
        accent="primary"
      >
        <div className="flex flex-col items-center justify-center py-12 text-center gap-4">
          <p className="max-w-lg text-sm text-[var(--q-text-muted)]">
            Full API reference, Rust crate documentation, LaTeX mathematical derivations, and
            architectural guides are hosted on GitHub Pages.
          </p>
          <a href={DOCS_URL} target="_blank" rel="noopener noreferrer">
            <NeonButton>
              <BookOpen className="h-4 w-4" />
              Open Documentation
              <ExternalLink className="h-3.5 w-3.5" />
            </NeonButton>
          </a>
        </div>
      </GlassCard>
    </div>
  );
};
