/**
 * Scientific Documentation & Educational Experience
 */

import React, { useState } from "react";
import {
  BookOpen,
  ChevronDown,
  ChevronRight,
  Sparkles,
  Layers,
  Sigma,
  HelpCircle,
  Code2,
  CheckCircle,
  Zap,
  FileText,
  Download,
  ArrowUpRight,
} from "lucide-react";
import { MetricCard, QuickActionCard } from "../components/dashboard";

interface DocSection {
  id: string;
  title: string;
  category: string;
  content: React.ReactNode;
}

export const DocumentationPage: React.FC = () => {
  const [activeSectionId, setActiveSectionId] =
    useState<string>("intro-monte-carlo");

  const SECTIONS: DocSection[] = [
    {
      id: "intro-monte-carlo",
      title: "What is Monte Carlo Simulation?",
      category: "Fundamentals",
      content: (
        <div className="flex flex-col gap-4 leading-relaxed">
          <p>
            Monte Carlo simulation is a mathematical technique that uses
            repeated pseudo-random sampling to approximate numerical results for
            problems that may be deterministic in principle but intractable
            analytically, or stochastic by nature.
          </p>
          <p>
            First formalized by{" "}
            <strong>
              Stanislaw Ulam, John von Neumann, and Nicholas Metropolis
            </strong>{" "}
            during the Manhattan Project in the 1940s, the technique rests upon
            the fundamental insight that a definite integral:
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-center text-quanteon-primary text-sm">
            I = ∫ g(x) · f(x) dx = E_f[g(X)]
          </div>
          <p>
            can be estimated as the arithmetic sample average of independent
            draws:
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-center text-quanteon-secondary text-sm">
            Î_N = (1 / N) · Σ_{"{i=1}"}^N g(X_i), where X_i ~ f(x)
          </div>
        </div>
      ),
    },
    {
      id: "lln-clt",
      title: "Law of Large Numbers & Central Limit Theorem",
      category: "Mathematical Foundations",
      content: (
        <div className="flex flex-col gap-4 leading-relaxed">
          <h4 className="text-sm font-bold text-quanteon-text-primary">
            Strong Law of Large Numbers (SLLN)
          </h4>
          <p>
            If X₁, X₂, ... are independent and identically distributed (IID)
            with finite expectation E[|X|] &lt; ∞, then:
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-center text-quanteon-primary text-sm">
            P( lim_{"{N→∞}"} (1/N) · Σ X_i = μ ) = 1
          </div>
          <p>
            The sample mean converges almost surely to the true expected value.
          </p>

          <h4 className="text-sm font-bold text-quanteon-text-primary mt-2">
            Central Limit Theorem (CLT)
          </h4>
          <p>
            Regardless of the parent distribution of X_i (provided variance σ²
            &lt; ∞ exists), the error of the sample mean is asymptotically
            normally distributed:
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-center text-quanteon-secondary text-sm">
            √N · (X̄_N - μ) →^{"{d}"} N(0, σ²)
          </div>
          <p>
            This establishes the universal Monte Carlo error convergence rate:
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-center text-quanteon-highlight text-sm">
            Standard Error = σ / √N = O(1 / √N)
          </div>
        </div>
      ),
    },
    {
      id: "sampling-methods",
      title: "Sampling Strategies & Variance Reduction",
      category: "Computational Techniques",
      content: (
        <div className="flex flex-col gap-4 leading-relaxed">
          <h4 className="text-sm font-bold text-quanteon-text-primary">
            1. Standard Monte Carlo (IID)
          </h4>
          <p>
            Pure pseudo-random sampling. Error decreases at rate 1/√N regardless
            of the dimensionality of the problem.
          </p>

          <h4 className="text-sm font-bold text-quanteon-text-primary">
            2. Stratified Sampling
          </h4>
          <p>
            Partitions the unit hypercube into non-overlapping strata and forces
            equal sample counts in each stratum. This eliminates variance
            between strata.
          </p>

          <h4 className="text-sm font-bold text-quanteon-text-primary">
            3. Latin Hypercube Sampling (LHS)
          </h4>
          <p>
            A multidimensional generalization of stratified sampling. Partitions
            each of the d dimensions into N equally spaced intervals and draws
            one sample per interval using random permutation. Ensures complete
            marginal space-filling.
          </p>

          <h4 className="text-sm font-bold text-quanteon-text-primary">
            4. Antithetic Variates
          </h4>
          <p>
            Generates pairs of negatively correlated variates (U and 1 - U). If
            the model function g is monotonic, Cov(g(U), g(1-U)) &lt; 0, which
            directly cancels out variance:
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-center text-quanteon-secondary text-sm">
            Var((g(U) + g(1-U)) / 2) = (Var(g(U)) + Cov(g(U), g(1-U))) / 2 &lt;
            Var(g(U)) / 2
          </div>

          <h4 className="text-sm font-bold text-quanteon-text-primary">
            5. Importance Sampling
          </h4>
          <p>
            Replaces the nominal distribution f(x) with a biased proposal
            distribution g(x) focused on critical/rare tail events. Samples are
            weighted by the likelihood ratio w(x) = f(x) / g(x).
          </p>
        </div>
      ),
    },
    {
      id: "risk-metrics",
      title: "Value at Risk (VaR) & Expected Shortfall (CVaR)",
      category: "Risk Analysis",
      content: (
        <div className="flex flex-col gap-4 leading-relaxed">
          <h4 className="text-sm font-bold text-quanteon-text-primary">
            Value at Risk (VaR_α)
          </h4>
          <p>
            The maximum loss not exceeded with confidence level α over a given
            horizon. Mathematically, it is the (1 - α)-quantile of the
            profit/loss distribution:
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-center text-quanteon-error text-sm">
            VaR_α = -inf {"{ l : P(Loss ≤ l) ≥ α }"}
          </div>

          <h4 className="text-sm font-bold text-quanteon-text-primary mt-2">
            Conditional Value at Risk (CVaR_α)
          </h4>
          <p>
            Also known as <strong>Expected Shortfall (ES)</strong>. Whereas VaR
            answers <em>"How bad can losses get?"</em>, CVaR answers{" "}
            <em>
              "If things breach VaR, what is our expected loss in the tail?"
            </em>
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-center text-quanteon-warning text-sm">
            CVaR_α = E[ Loss | Loss &gt; VaR_α ]
          </div>
          <p>
            CVaR is a <strong>coherent risk measure</strong> (it satisfies
            sub-additivity: Risk(A + B) ≤ Risk(A) + Risk(B)), whereas VaR is
            non-subadditive and can fail to capture tail risk.
          </p>
        </div>
      ),
    },
    {
      id: "welford-algorithm",
      title: "Online Statistics: Welford's Algorithm",
      category: "Numerical Accuracy",
      content: (
        <div className="flex flex-col gap-4 leading-relaxed">
          <p>
            Computing variance by the naive formula Var = E[X²] - (E[X])²
            suffers from catastrophic numerical cancellation when variance is
            small relative to the squared mean.
          </p>
          <p>
            QUANTEON implements{" "}
            <strong>B.P. Welford's (1962) online update algorithm</strong>{" "}
            extended to 4th moments (Terriberry), updating running mean, M2
            (variance), M3 (skewness), and M4 (kurtosis) in a single pass
            without storing all samples:
          </p>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border font-mono text-xs text-left text-quanteon-text-primary">
            δ = x_n - μ_{"{n-1}"}
            <br />
            μ_n = μ_{"{n-1}"} + δ / n<br />
            M2_n = M2_{"{n-1}"} + δ · (x_n - μ_n)
            <br />
            s²_n = M2_n / (n - 1)
          </div>
        </div>
      ),
    },
  ];

  const activeDoc =
    SECTIONS.find((s) => s.id === activeSectionId) || SECTIONS[0];

  return (
    <div className="flex flex-col lg:flex-row h-[calc(100vh-3.5rem)] w-full overflow-hidden bg-quanteon-bg">
      {/* Sidebar Table of Contents */}
      <aside className="w-full lg:w-72 border-r border-quanteon-border bg-quanteon-bg-secondary flex flex-col h-full shrink-0 overflow-y-auto p-4 gap-2">
        <div className="flex items-center gap-2 border-b border-quanteon-border pb-3 mb-2">
          <BookOpen className="h-4 w-4 text-quanteon-primary" />
          <h2 className="text-sm font-bold text-quanteon-text-primary uppercase tracking-wider">
            Documentation
          </h2>
        </div>

        {SECTIONS.map((sec) => {
          const isSelected = sec.id === activeSectionId;
          return (
            <button
              key={sec.id}
              type="button"
              onClick={() => setActiveSectionId(sec.id)}
              className={`flex items-center justify-between p-2.5 rounded-lg text-left text-xs transition-all border ${
                isSelected
                  ? "bg-quanteon-primary/15 border-quanteon-primary/40 text-quanteon-text-primary font-semibold"
                  : "bg-transparent border-transparent hover:bg-quanteon-bg-elevated text-quanteon-text-secondary"
              }`}
            >
              <span>{sec.title}</span>
              <ChevronRight className="h-3.5 w-3.5 opacity-60" />
            </button>
          );
        })}
      </aside>

      {/* Main Content Article */}
      <main className="flex-1 flex flex-col h-full overflow-y-auto p-8 max-w-4xl mx-auto gap-6">
        {/* Documentation Metrics */}
        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-4">
          <MetricCard
            value={SECTIONS.length}
            label="Document Sections"
            icon={FileText}
            color="primary"
          />
          <MetricCard
            value={SECTIONS.filter((s) => s.category === "Fundamentals").length}
            label="Fundamentals"
            icon={BookOpen}
            color="secondary"
          />
          <MetricCard
            value={
              SECTIONS.filter((s) => s.category === "Mathematical Foundations")
                .length
            }
            label="Math Foundations"
            icon={Sigma}
            color="highlight"
          />
          <MetricCard
            value={
              SECTIONS.filter((s) => s.category === "Computational Techniques")
                .length
            }
            label="Techniques"
            icon={Zap}
            color="warning"
          />
          <MetricCard
            value={
              SECTIONS.filter((s) => s.category === "Risk Analysis").length
            }
            label="Risk Analysis"
            icon={ArrowUpRight}
            color="error"
          />
          <MetricCard
            value={
              SECTIONS.filter((s) => s.category === "Numerical Accuracy").length
            }
            label="Numerical Methods"
            icon={Code2}
            color="success"
          />
        </div>

        {/* Quick Actions */}
        <div className="flex flex-wrap gap-3">
          <QuickActionCard
            icon={Download}
            title="Export as PDF"
            description="Complete documentation"
            color="primary"
            size="sm"
            onClick={() => {
              // Export PDF
            }}
          />
          <QuickActionCard
            icon={BookOpen}
            title="Open Notebook"
            description="Interactive examples"
            color="secondary"
            size="sm"
            onClick={() => {
              // Open notebook
            }}
          />
          <QuickActionCard
            icon={Code2}
            title="View Source Code"
            description="GitHub repository"
            color="warning"
            size="sm"
            onClick={() => {
              // View source
            }}
          />
          <QuickActionCard
            icon={Sparkles}
            title="Run Examples"
            description="Live simulations"
            color="success"
            size="sm"
            onClick={() => {
              // Run examples
            }}
          />
        </div>

        <div>
          <span className="text-xs font-semibold text-quanteon-primary uppercase tracking-wider">
            {activeDoc.category}
          </span>
          <h1 className="text-2xl font-bold text-quanteon-text-primary mt-1">
            {activeDoc.title}
          </h1>
        </div>

        <div className="rounded-xl bg-quanteon-bg-elevated p-6 border border-quanteon-border text-sm text-quanteon-text-primary/90">
          {activeDoc.content}
        </div>
      </main>
    </div>
  );
};
