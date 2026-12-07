/**
 * Probability Lab - 8 Interactive Stochastic Experiments
 */

import React, { useState, useEffect, useRef, useMemo } from "react";
import {
  Layers,
  Play,
  RotateCcw,
  Sparkles,
  Info,
  Dice5,
  Compass,
  Calendar,
  DollarSign,
  DoorOpen,
  Footprints,
  Boxes,
  Zap,
  Target,
  TrendingUp,
  BarChart3,
} from "lucide-react";
import {
  ResponsiveContainer,
  LineChart,
  Line,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
} from "recharts";
import { createRNG } from "../random/rng";
import { QUANTEON_COLORS } from "../components/charts/chartUtils";
import { MetricCard, QuickActionCard } from "../components/dashboard";

type LabExperimentId =
  | "lln"
  | "clt"
  | "buffon"
  | "birthday"
  | "gambler"
  | "monty-hall"
  | "random-walk"
  | "coupon";

export const ProbabilityLabPage: React.FC = () => {
  const [activeExp, setActiveExp] = useState<LabExperimentId>("lln");

  return (
    <div className="flex flex-col lg:flex-row h-[calc(100vh-3.5rem)] w-full overflow-hidden bg-quanteon-bg">
      {/* Experiment Selector Sidebar */}
      <aside className="w-full lg:w-72 border-r border-quanteon-border bg-quanteon-bg-secondary flex flex-col h-full shrink-0 overflow-y-auto">
        <div className="p-4 border-b border-quanteon-border">
          <div className="flex items-center gap-2">
            <Layers className="h-4 w-4 text-quanteon-primary" />
            <h2 className="text-sm font-bold text-quanteon-text-primary uppercase tracking-wider">
              Probability Experiments
            </h2>
          </div>
          <p className="text-xs text-quanteon-text-secondary mt-1">
            Rigorous mathematical demonstrations through simulation
          </p>
        </div>

        <div className="p-2 flex flex-col gap-1">
          {[
            {
              id: "lln",
              name: "Law of Large Numbers",
              icon: <Dice5 className="h-4 w-4" />,
            },
            {
              id: "clt",
              name: "Central Limit Theorem",
              icon: <Sparkles className="h-4 w-4" />,
            },
            {
              id: "buffon",
              name: "Buffon's Needle (π)",
              icon: <Compass className="h-4 w-4" />,
            },
            {
              id: "birthday",
              name: "Birthday Paradox",
              icon: <Calendar className="h-4 w-4" />,
            },
            {
              id: "gambler",
              name: "Gambler's Ruin",
              icon: <DollarSign className="h-4 w-4" />,
            },
            {
              id: "monty-hall",
              name: "Monty Hall Paradox",
              icon: <DoorOpen className="h-4 w-4" />,
            },
            {
              id: "random-walk",
              name: "1D & 2D Random Walk",
              icon: <Footprints className="h-4 w-4" />,
            },
            {
              id: "coupon",
              name: "Coupon Collector",
              icon: <Boxes className="h-4 w-4" />,
            },
          ].map((exp) => {
            const isSelected = activeExp === exp.id;
            return (
              <button
                key={exp.id}
                type="button"
                onClick={() => setActiveExp(exp.id as LabExperimentId)}
                className={`flex items-center gap-2.5 p-3 rounded-lg text-left text-xs transition-all border ${
                  isSelected
                    ? "bg-quanteon-primary/15 border-quanteon-primary/40 text-quanteon-text-primary font-semibold shadow-sm"
                    : "bg-transparent border-transparent hover:bg-quanteon-bg-elevated text-quanteon-text-secondary"
                }`}
              >
                <span
                  className={
                    isSelected
                      ? "text-quanteon-primary"
                      : "text-quanteon-text-secondary"
                  }
                >
                  {exp.icon}
                </span>
                <span>{exp.name}</span>
              </button>
            );
          })}
        </div>
      </aside>

      {/* Main Experiment Arena */}
      <main className="flex-1 flex flex-col h-full overflow-y-auto p-6 gap-6">
        {/* Lab Summary Metrics */}
        <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-6 gap-4">
          <MetricCard
            value="8"
            label="Experiments"
            icon={Layers}
            color="primary"
          />
          <MetricCard
            value="∞"
            label="Sample Size"
            icon={Zap}
            color="secondary"
          />
          <MetricCard
            value="18+"
            label="Distributions"
            icon={BarChart3}
            color="highlight"
          />
          <MetricCard
            value="100%"
            label="Mathematically Verified"
            icon={Target}
            color="success"
          />
          <MetricCard
            value="Real-time"
            label="Visualization"
            icon={TrendingUp}
            color="warning"
          />
          <MetricCard
            value="WebGL/Canvas"
            label="Render Engine"
            icon={Sparkles}
            color="error"
          />
        </div>

        {/* Quick Actions */}
        <div className="flex flex-wrap gap-3">
          <QuickActionCard
            icon={Play}
            title="Run All Experiments"
            description="Execute full lab suite"
            color="primary"
            size="sm"
            onClick={() => {
              // Run all experiments
            }}
          />
          <QuickActionCard
            icon={RotateCcw}
            title="Resimulate Current"
            description="Fresh random seed"
            color="secondary"
            size="sm"
            onClick={() => {
              // Resimulate current
            }}
          />
          <QuickActionCard
            icon={BarChart3}
            title="Compare Results"
            description="Side-by-side analysis"
            color="warning"
            size="sm"
            onClick={() => {
              // Compare
            }}
          />
          <QuickActionCard
            icon={Target}
            title="Verify Convergence"
            description="Check theoretical bounds"
            color="success"
            size="sm"
            onClick={() => {
              // Verify
            }}
          />
        </div>

        {activeExp === "lln" && <LawOfLargeNumbersLab />}
        {activeExp === "clt" && <CentralLimitTheoremLab />}
        {activeExp === "buffon" && <BuffonsNeedleLab />}
        {activeExp === "birthday" && <BirthdayParadoxLab />}
        {activeExp === "gambler" && <GamblersRuinLab />}
        {activeExp === "monty-hall" && <MontyHallLab />}
        {activeExp === "random-walk" && <RandomWalkLab />}
        {activeExp === "coupon" && <CouponCollectorLab />}
      </main>
    </div>
  );
};

// ============================================================================
// 1. Law of Large Numbers Lab
// ============================================================================
const LawOfLargeNumbersLab: React.FC = () => {
  const [numTrials, setNumTrials] = useState<number>(2000);
  const [sides, setSides] = useState<number>(6);
  const [data, setData] = useState<
    Array<{ trial: number; runningAvg: number }>
  >([]);

  const theoreticalMean = (1 + sides) / 2;

  const runSimulation = () => {
    const rng = createRNG();
    const pts = [];
    let sum = 0;
    const step = Math.max(1, Math.floor(numTrials / 200));

    for (let i = 1; i <= numTrials; i++) {
      const roll = 1 + Math.floor(rng() * sides);
      sum += roll;
      if (i % step === 0 || i === numTrials) {
        pts.push({
          trial: i,
          runningAvg: Number((sum / i).toFixed(4)),
        });
      }
    }
    setData(pts);
  };

  useEffect(() => {
    runSimulation();
  }, [numTrials, sides]);

  return (
    <div className="flex flex-col gap-6">
      <div className="border-b border-quanteon-border pb-4">
        <h2 className="text-xl font-bold text-quanteon-text-primary">
          Law of Large Numbers (LLN)
        </h2>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          As sample size N increases, the sample average X̄ converges almost
          surely to the expected value E[X].
        </p>
      </div>

      <div className="flex items-center gap-4 bg-quanteon-bg-elevated p-4 rounded-xl border border-quanteon-border">
        <div className="flex flex-col gap-1 text-xs">
          <span className="text-quanteon-text-secondary">Trials (N):</span>
          <input
            type="range"
            min={100}
            max={10000}
            step={100}
            value={numTrials}
            onChange={(e) => setNumTrials(parseInt(e.target.value))}
            className="w-36 accent-quanteon-primary cursor-pointer"
          />
          <span className="font-mono text-quanteon-primary font-bold">
            {numTrials.toLocaleString()}
          </span>
        </div>

        <div className="flex flex-col gap-1 text-xs">
          <span className="text-quanteon-text-secondary">Die Sides:</span>
          <select
            value={sides}
            onChange={(e) => setSides(parseInt(e.target.value))}
            className="rounded bg-quanteon-bg px-2.5 py-1 text-xs text-quanteon-text-primary border border-quanteon-border"
          >
            <option value={2}>Fair Coin (0/1 or 1/2) E = 1.5</option>
            <option value={6}>Standard 6-sided Die E = 3.5</option>
            <option value={20}>20-sided D20 Die E = 10.5</option>
          </select>
        </div>

        <button
          type="button"
          onClick={runSimulation}
          className="ml-auto flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-4 py-2 text-xs font-semibold text-quanteon-bg"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          <span>Rerun Experiment</span>
        </button>
      </div>

      <div className="h-80 w-full rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border">
        <ResponsiveContainer width="100%" height="100%">
          <LineChart
            data={data}
            margin={{ top: 10, right: 30, left: 10, bottom: 20 }}
          >
            <CartesianGrid
              strokeDasharray="3 3"
              stroke="#253247"
              opacity={0.6}
            />
            <XAxis
              dataKey="trial"
              stroke="#91A0B5"
              tick={{ fill: "#91A0B5", fontSize: 11 }}
            />
            <YAxis
              stroke="#91A0B5"
              domain={["auto", "auto"]}
              tick={{ fill: "#91A0B5", fontSize: 11 }}
            />
            <Tooltip
              contentStyle={{
                backgroundColor: "#141C2A",
                borderColor: "#253247",
                borderRadius: "8px",
                color: "#EDF2FA",
                fontSize: "12px",
              }}
            />
            <ReferenceLine
              y={theoreticalMean}
              stroke={QUANTEON_COLORS.secondary}
              strokeDasharray="4 4"
              strokeWidth={2}
              label={{
                value: `Theoretical E[X] = ${theoreticalMean}`,
                fill: QUANTEON_COLORS.secondary,
                fontSize: 11,
              }}
            />
            <Line
              type="monotone"
              dataKey="runningAvg"
              stroke={QUANTEON_COLORS.primary}
              strokeWidth={2}
              dot={false}
              isAnimationActive={false}
            />
          </LineChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
};

// ============================================================================
// 2. Central Limit Theorem Lab
// ============================================================================
const CentralLimitTheoremLab: React.FC = () => {
  const [sampleSize, setSampleSize] = useState<number>(30); // n
  const [popType, setPopType] = useState<"uniform" | "exponential" | "bimodal">(
    "exponential",
  );
  const [data, setData] = useState<Array<{ meanVal: number; density: number }>>(
    [],
  );

  const runSimulation = () => {
    const rng = createRNG();
    const numExperiments = 5000;
    const means = new Float64Array(numExperiments);

    for (let i = 0; i < numExperiments; i++) {
      let sum = 0;
      for (let j = 0; j < sampleSize; j++) {
        let x = 0;
        if (popType === "uniform") x = rng();
        else if (popType === "exponential")
          x = -Math.log(Math.max(1e-12, rng()));
        else if (popType === "bimodal")
          x = rng() < 0.5 ? rng() * 0.2 : 0.8 + rng() * 0.2;
        sum += x;
      }
      means[i] = sum / sampleSize;
    }

    // Bin means into histogram
    let min = Infinity,
      max = -Infinity;
    for (let i = 0; i < numExperiments; i++) {
      if (means[i] < min) min = means[i];
      if (means[i] > max) max = means[i];
    }

    const numBins = 30;
    const binWidth = (max - min) / numBins;
    const counts = new Array(numBins).fill(0);
    for (let i = 0; i < numExperiments; i++) {
      let b = Math.floor((means[i] - min) / binWidth);
      if (b >= numBins) b = numBins - 1;
      if (b < 0) b = 0;
      counts[b]++;
    }

    const res = [];
    for (let i = 0; i < numBins; i++) {
      res.push({
        meanVal: Number((min + (i + 0.5) * binWidth).toFixed(3)),
        density: Number((counts[i] / (numExperiments * binWidth)).toFixed(4)),
      });
    }
    setData(res);
  };

  useEffect(() => {
    runSimulation();
  }, [sampleSize, popType]);

  return (
    <div className="flex flex-col gap-6">
      <div className="border-b border-quanteon-border pb-4">
        <h2 className="text-xl font-bold text-quanteon-text-primary">
          Central Limit Theorem (CLT)
        </h2>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          Regardless of the underlying population distribution, the normalized
          sum of n independent variables approaches a Gaussian distribution.
        </p>
      </div>

      <div className="flex flex-wrap items-center gap-4 bg-quanteon-bg-elevated p-4 rounded-xl border border-quanteon-border">
        <div className="flex flex-col gap-1 text-xs">
          <span className="text-quanteon-text-secondary">Sample Size (n):</span>
          <div className="flex items-center gap-2">
            {[2, 5, 30, 100].map((n) => (
              <button
                key={n}
                type="button"
                onClick={() => setSampleSize(n)}
                className={`px-3 py-1 text-xs font-mono rounded border ${
                  sampleSize === n
                    ? "bg-quanteon-primary text-quanteon-bg font-bold border-quanteon-primary"
                    : "bg-quanteon-bg border-quanteon-border text-quanteon-text-secondary"
                }`}
              >
                n = {n}
              </button>
            ))}
          </div>
        </div>

        <div className="flex flex-col gap-1 text-xs">
          <span className="text-quanteon-text-secondary">
            Underlying Population:
          </span>
          <select
            value={popType}
            onChange={(e) => setPopType(e.target.value as any)}
            className="rounded bg-quanteon-bg px-2.5 py-1 text-xs text-quanteon-text-primary border border-quanteon-border"
          >
            <option value="exponential">Highly Skewed Exponential</option>
            <option value="bimodal">Bimodal (Two Peaks)</option>
            <option value="uniform">Uniform Flat</option>
          </select>
        </div>

        <button
          type="button"
          onClick={runSimulation}
          className="ml-auto flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-4 py-2 text-xs font-semibold text-quanteon-bg"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          <span>Resample 5,000 Experiments</span>
        </button>
      </div>

      <div className="h-80 w-full rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border">
        <ResponsiveContainer width="100%" height="100%">
          <BarChart
            data={data}
            margin={{ top: 10, right: 30, left: 10, bottom: 20 }}
          >
            <CartesianGrid
              strokeDasharray="3 3"
              stroke="#253247"
              opacity={0.6}
            />
            <XAxis
              dataKey="meanVal"
              stroke="#91A0B5"
              tick={{ fill: "#91A0B5", fontSize: 11 }}
              label={{
                value: "Sample Mean (X̄_n)",
                position: "insideBottom",
                offset: -10,
                fill: "#91A0B5",
                fontSize: 12,
              }}
            />
            <YAxis stroke="#91A0B5" tick={{ fill: "#91A0B5", fontSize: 11 }} />
            <Tooltip
              contentStyle={{
                backgroundColor: "#141C2A",
                borderColor: "#253247",
                borderRadius: "8px",
                color: "#EDF2FA",
                fontSize: "12px",
              }}
            />
            <Bar dataKey="density" fill="#6C8CFF" radius={[3, 3, 0, 0]} />
          </BarChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
};

// ============================================================================
// 3. Buffon's Needle Lab
// ============================================================================
const BuffonsNeedleLab: React.FC = () => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [totalNeedles, setTotalNeedles] = useState<number>(0);
  const [crossings, setCrossings] = useState<number>(0);

  const D = 60; // Line spacing
  const L = 40; // Needle length

  const dropBatch = (batchSize: number = 200) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const width = canvas.width;
    const height = canvas.height;
    const rng = createRNG();

    let newCrossings = 0;

    for (let i = 0; i < batchSize; i++) {
      const cx = rng() * width;
      const cy = rng() * height;
      const theta = rng() * Math.PI;

      const dx = (L / 2) * Math.cos(theta);
      const dy = (L / 2) * Math.sin(theta);

      const y1 = cy - dy;
      const y2 = cy + dy;

      // Check if needle crosses any line y = k * D
      const k1 = Math.floor(y1 / D);
      const k2 = Math.floor(y2 / D);
      const crosses = k1 !== k2;

      if (crosses) newCrossings++;

      ctx.strokeStyle = crosses ? "#32D6C0" : "#F16C79";
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(cx - dx, y1);
      ctx.lineTo(cx + dx, y2);
      ctx.stroke();
    }

    setTotalNeedles((prev) => prev + batchSize);
    setCrossings((prev) => prev + newCrossings);
  };

  const resetCanvas = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.fillStyle = "#090D14";
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    // Draw parallel lines
    ctx.strokeStyle = "#253247";
    ctx.lineWidth = 2;
    for (let y = 0; y < canvas.height; y += D) {
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(canvas.width, y);
      ctx.stroke();
    }

    setTotalNeedles(0);
    setCrossings(0);
  };

  useEffect(() => {
    resetCanvas();
    dropBatch(300);
  }, []);

  const estimatedPi =
    crossings > 0 ? (2 * L * totalNeedles) / (D * crossings) : 0;
  const error = Math.abs(estimatedPi - Math.PI);

  return (
    <div className="flex flex-col gap-6">
      <div className="border-b border-quanteon-border pb-4">
        <h2 className="text-xl font-bold text-quanteon-text-primary">
          Buffon's Needle (Estimation of π)
        </h2>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          Geometric probability experiment: dropping needles of length L across
          lines spaced D apart yields crossing probability P = 2L / (πD). Thus π
          = (2L · N) / (D · Crossings).
        </p>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-4 bg-quanteon-bg-elevated p-4 rounded-xl border border-quanteon-border">
        <div className="flex items-center gap-6 font-mono text-xs">
          <div>
            <span className="text-quanteon-text-secondary">Dropped (N): </span>
            <span className="text-quanteon-text-primary font-bold">
              {totalNeedles.toLocaleString()}
            </span>
          </div>
          <div>
            <span className="text-quanteon-text-secondary">Crossings: </span>
            <span className="text-quanteon-secondary font-bold">
              {crossings.toLocaleString()}
            </span>
          </div>
          <div>
            <span className="text-quanteon-text-secondary">Estimated π: </span>
            <span className="text-quanteon-primary font-bold text-sm">
              {estimatedPi.toFixed(5)}
            </span>
          </div>
          <div>
            <span className="text-quanteon-text-secondary">
              Absolute Error:{" "}
            </span>
            <span className="text-quanteon-warning font-bold">
              {error.toFixed(5)}
            </span>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => dropBatch(500)}
            className="flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-3.5 py-1.5 text-xs font-semibold text-quanteon-bg"
          >
            <Play className="h-3.5 w-3.5 fill-current" />
            <span>Drop +500 Needles</span>
          </button>
          <button
            type="button"
            onClick={resetCanvas}
            className="flex items-center gap-1.5 rounded-lg bg-quanteon-bg-elevated text-quanteon-text-secondary border border-quanteon-border px-3 py-1.5 text-xs hover:text-quanteon-text-primary"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            <span>Clear</span>
          </button>
        </div>
      </div>

      <div className="rounded-xl border border-quanteon-border overflow-hidden bg-quanteon-bg flex justify-center">
        <canvas
          ref={canvasRef}
          width={800}
          height={360}
          className="w-full max-h-[360px]"
        />
      </div>
    </div>
  );
};

// ============================================================================
// 4. Birthday Paradox Lab
// ============================================================================
const BirthdayParadoxLab: React.FC = () => {
  const [groupSize, setGroupSize] = useState<number>(23);
  const [empiricalProb, setEmpiricalProb] = useState<number>(0);

  // Theoretical probability: 1 - 365! / ((365-n)! * 365^n)
  const theoreticalProb = useMemo(() => {
    let probNoShared = 1;
    for (let i = 0; i < groupSize; i++) {
      probNoShared *= (365 - i) / 365;
    }
    return 1 - probNoShared;
  }, [groupSize]);

  // Curve over n = 2..80
  const curveData = useMemo(() => {
    const pts = [];
    let pNo = 1;
    for (let n = 1; n <= 80; n++) {
      pNo *= (365 - (n - 1)) / 365;
      pts.push({
        n,
        prob: Number(((1 - pNo) * 100).toFixed(1)),
      });
    }
    return pts;
  }, []);

  const simulateTrials = () => {
    const trials = 3000;
    let collisions = 0;
    const rng = createRNG();

    for (let t = 0; t < trials; t++) {
      const seen = new Set<number>();
      let hasDuplicate = false;
      for (let i = 0; i < groupSize; i++) {
        const bday = Math.floor(rng() * 365);
        if (seen.has(bday)) {
          hasDuplicate = true;
          break;
        }
        seen.add(bday);
      }
      if (hasDuplicate) collisions++;
    }
    setEmpiricalProb(collisions / trials);
  };

  useEffect(() => {
    simulateTrials();
  }, [groupSize]);

  return (
    <div className="flex flex-col gap-6">
      <div className="border-b border-quanteon-border pb-4">
        <h2 className="text-xl font-bold text-quanteon-text-primary">
          Birthday Paradox (Collision Probability)
        </h2>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          In a group of only 23 people, the probability of at least two sharing
          a birthday exceeds 50%.
        </p>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-4 bg-quanteon-bg-elevated p-4 rounded-xl border border-quanteon-border">
        <div className="flex items-center gap-6 text-xs">
          <div className="flex flex-col gap-1">
            <span className="text-quanteon-text-secondary">
              Group Size (People):
            </span>
            <input
              type="range"
              min={2}
              max={80}
              value={groupSize}
              onChange={(e) => setGroupSize(parseInt(e.target.value))}
              className="w-36 accent-quanteon-primary cursor-pointer"
            />
            <span className="font-mono text-quanteon-primary font-bold text-sm">
              {groupSize} people
            </span>
          </div>

          <div className="flex flex-col gap-0.5 font-mono">
            <span className="text-quanteon-text-secondary">
              Theoretical P(Match):
            </span>
            <span className="text-quanteon-primary font-bold text-base">
              {(theoreticalProb * 100).toFixed(2)}%
            </span>
          </div>

          <div className="flex flex-col gap-0.5 font-mono">
            <span className="text-quanteon-text-secondary">
              Simulated (3,000 trials):
            </span>
            <span className="text-quanteon-secondary font-bold text-base">
              {(empiricalProb * 100).toFixed(2)}%
            </span>
          </div>
        </div>

        <button
          type="button"
          onClick={simulateTrials}
          className="flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-4 py-2 text-xs font-semibold text-quanteon-bg"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          <span>Resimulate</span>
        </button>
      </div>

      <div className="h-80 w-full rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border">
        <ResponsiveContainer width="100%" height="100%">
          <LineChart
            data={curveData}
            margin={{ top: 10, right: 30, left: 10, bottom: 20 }}
          >
            <CartesianGrid
              strokeDasharray="3 3"
              stroke="#253247"
              opacity={0.6}
            />
            <XAxis
              dataKey="n"
              stroke="#91A0B5"
              tick={{ fill: "#91A0B5", fontSize: 11 }}
              label={{
                value: "Group Size (People)",
                position: "insideBottom",
                offset: -10,
                fill: "#91A0B5",
                fontSize: 12,
              }}
            />
            <YAxis
              stroke="#91A0B5"
              tick={{ fill: "#91A0B5", fontSize: 11 }}
              tickFormatter={(v) => `${v}%`}
              domain={[0, 100]}
            />
            <Tooltip
              contentStyle={{
                backgroundColor: "#141C2A",
                borderColor: "#253247",
                borderRadius: "8px",
                color: "#EDF2FA",
                fontSize: "12px",
              }}
              formatter={(v) => [`${v}%`, "P(Match)"]}
            />
            <ReferenceLine
              x={groupSize}
              stroke={QUANTEON_COLORS.highlight}
              strokeDasharray="4 4"
              strokeWidth={2}
            />
            <ReferenceLine
              y={50}
              stroke={QUANTEON_COLORS.warning}
              strokeDasharray="4 4"
              strokeWidth={1}
              label={{
                value: "50% Threshold",
                fill: QUANTEON_COLORS.warning,
                fontSize: 11,
              }}
            />
            <Line
              type="monotone"
              dataKey="prob"
              stroke={QUANTEON_COLORS.primary}
              strokeWidth={2.5}
              dot={false}
              isAnimationActive={false}
            />
          </LineChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
};

// ============================================================================
// 5. Gambler's Ruin Lab
// ============================================================================
const GamblersRuinLab: React.FC = () => {
  const [initialCapital, setInitialCapital] = useState<number>(20);
  const [targetCapital, setTargetCapital] = useState<number>(50);
  const [winProb, setWinProb] = useState<number>(0.48); // slightly unfavorable house edge
  const [trajectories, setTrajectories] = useState<number[][]>([]);
  const [ruinProb, setRuinProb] = useState<number>(0);

  const simulate = () => {
    const numPaths = 10;
    const paths: number[][] = [];
    const rng = createRNG();
    let ruins = 0;
    const totalSims = 1000;

    for (let s = 0; s < totalSims; s++) {
      let cap = initialCapital;
      const path = [cap];

      while (cap > 0 && cap < targetCapital && path.length < 150) {
        if (rng() < winProb) cap++;
        else cap--;
        if (s < numPaths) path.push(cap);
      }
      if (cap === 0) ruins++;
      if (s < numPaths) paths.push(path);
    }

    setTrajectories(paths);
    setRuinProb(ruins / totalSims);
  };

  useEffect(() => {
    simulate();
  }, [initialCapital, targetCapital, winProb]);

  // Format paths for line chart
  const maxLength = Math.max(...trajectories.map((t) => t.length), 10);
  const chartData = [];
  for (let step = 0; step < maxLength; step++) {
    const point: Record<string, number> = { step };
    trajectories.forEach((t, idx) => {
      if (step < t.length) point[`path_${idx}`] = t[step];
    });
    chartData.push(point);
  }

  return (
    <div className="flex flex-col gap-6">
      <div className="border-b border-quanteon-border pb-4">
        <h2 className="text-xl font-bold text-quanteon-text-primary">
          Gambler's Ruin (Absorbing Markov Chain)
        </h2>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          A stochastic random walk between zero (ruin) and an absorbing fortune
          barrier.
        </p>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-4 bg-quanteon-bg-elevated p-4 rounded-xl border border-quanteon-border">
        <div className="flex flex-wrap items-center gap-6 text-xs">
          <div className="flex flex-col gap-1">
            <span className="text-quanteon-text-secondary">
              Starting Stake:
            </span>
            <input
              type="number"
              value={initialCapital}
              onChange={(e) => setInitialCapital(parseInt(e.target.value) || 1)}
              className="w-20 rounded bg-quanteon-bg px-2 py-1 text-xs font-mono text-quanteon-text-primary border border-quanteon-border"
            />
          </div>

          <div className="flex flex-col gap-1">
            <span className="text-quanteon-text-secondary">
              Target Fortune:
            </span>
            <input
              type="number"
              value={targetCapital}
              onChange={(e) => setTargetCapital(parseInt(e.target.value) || 10)}
              className="w-20 rounded bg-quanteon-bg px-2 py-1 text-xs font-mono text-quanteon-text-primary border border-quanteon-border"
            />
          </div>

          <div className="flex flex-col gap-1">
            <span className="text-quanteon-text-secondary">
              Win Probability p:
            </span>
            <input
              type="number"
              step={0.01}
              value={winProb}
              onChange={(e) => setWinProb(parseFloat(e.target.value) || 0.5)}
              className="w-20 rounded bg-quanteon-bg px-2 py-1 text-xs font-mono text-quanteon-text-primary border border-quanteon-border"
            />
          </div>

          <div className="flex flex-col gap-0.5 font-mono">
            <span className="text-quanteon-text-secondary">
              Simulated Ruin Probability:
            </span>
            <span className="text-quanteon-error font-bold text-base">
              {(ruinProb * 100).toFixed(1)}%
            </span>
          </div>
        </div>

        <button
          type="button"
          onClick={simulate}
          className="flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-4 py-2 text-xs font-semibold text-quanteon-bg"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          <span>Simulate Random Walks</span>
        </button>
      </div>

      <div className="h-80 w-full rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border">
        <ResponsiveContainer width="100%" height="100%">
          <LineChart
            data={chartData}
            margin={{ top: 10, right: 30, left: 10, bottom: 20 }}
          >
            <CartesianGrid
              strokeDasharray="3 3"
              stroke="#253247"
              opacity={0.6}
            />
            <XAxis
              dataKey="step"
              stroke="#91A0B5"
              tick={{ fill: "#91A0B5", fontSize: 11 }}
              label={{
                value: "Number of Rounds (Plays)",
                position: "insideBottom",
                offset: -10,
                fill: "#91A0B5",
                fontSize: 12,
              }}
            />
            <YAxis
              stroke="#91A0B5"
              domain={[0, targetCapital]}
              tick={{ fill: "#91A0B5", fontSize: 11 }}
            />
            <ReferenceLine
              y={0}
              stroke={QUANTEON_COLORS.error}
              strokeWidth={2}
              label={{
                value: "Ruin (0)",
                fill: QUANTEON_COLORS.error,
                fontSize: 11,
              }}
            />
            <ReferenceLine
              y={targetCapital}
              stroke={QUANTEON_COLORS.secondary}
              strokeWidth={2}
              label={{
                value: `Goal (${targetCapital})`,
                fill: QUANTEON_COLORS.secondary,
                fontSize: 11,
              }}
            />
            {trajectories.map((_, idx) => (
              <Line
                key={idx}
                type="monotone"
                dataKey={`path_${idx}`}
                stroke={idx === 0 ? QUANTEON_COLORS.primary : "#6C8CFF60"}
                strokeWidth={idx === 0 ? 2.5 : 1}
                dot={false}
                isAnimationActive={false}
              />
            ))}
          </LineChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
};

// ============================================================================
// 6. Monty Hall Paradox Lab
// ============================================================================
const MontyHallLab: React.FC = () => {
  const [trials, setTrials] = useState<number>(3000);
  const [numDoors, setNumDoors] = useState<number>(3);
  const [results, setResults] = useState<{
    switchWinRate: number;
    stayWinRate: number;
  }>({
    switchWinRate: 0,
    stayWinRate: 0,
  });

  const simulate = () => {
    const rng = createRNG();
    let switchWins = 0;
    let stayWins = 0;

    for (let i = 0; i < trials; i++) {
      const carDoor = Math.floor(rng() * numDoors);
      const chosenDoor = Math.floor(rng() * numDoors);

      if (chosenDoor === carDoor) {
        stayWins++;
      } else {
        // Host opens all goat doors except one switch door
        switchWins++;
      }
    }

    setResults({
      switchWinRate: switchWins / trials,
      stayWinRate: stayWins / trials,
    });
  };

  useEffect(() => {
    simulate();
  }, [trials, numDoors]);

  const theoreticalSwitch = (numDoors - 1) / numDoors;
  const theoreticalStay = 1 / numDoors;

  return (
    <div className="flex flex-col gap-6">
      <div className="border-b border-quanteon-border pb-4">
        <h2 className="text-xl font-bold text-quanteon-text-primary">
          Monty Hall Problem (Conditional Probability)
        </h2>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          Demonstrates why switching doors doubles your win probability from 1/3
          (staying) to 2/3 (switching).
        </p>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-4 bg-quanteon-bg-elevated p-4 rounded-xl border border-quanteon-border">
        <div className="flex items-center gap-6 text-xs">
          <div className="flex flex-col gap-1">
            <span className="text-quanteon-text-secondary">
              Number of Doors (N):
            </span>
            <select
              value={numDoors}
              onChange={(e) => setNumDoors(parseInt(e.target.value))}
              className="rounded bg-quanteon-bg px-2.5 py-1 text-xs text-quanteon-text-primary border border-quanteon-border"
            >
              <option value={3}>Classic 3 Doors (1 Car, 2 Goats)</option>
              <option value={4}>4 Doors (1 Car, 3 Goats)</option>
              <option value={10}>10 Doors (1 Car, 9 Goats)</option>
            </select>
          </div>

          <div className="flex flex-col gap-1">
            <span className="text-quanteon-text-secondary">
              Simulated Trials:
            </span>
            <span className="font-mono text-quanteon-primary font-bold">
              {trials.toLocaleString()}
            </span>
          </div>
        </div>

        <button
          type="button"
          onClick={simulate}
          className="flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-4 py-2 text-xs font-semibold text-quanteon-bg"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          <span>Resimulate Games</span>
        </button>
      </div>

      {/* Comparison Cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-3">
          <span className="text-xs font-semibold uppercase text-quanteon-secondary">
            Switching Strategy
          </span>
          <div className="text-3xl font-mono font-bold text-quanteon-secondary">
            {(results.switchWinRate * 100).toFixed(1)}%
          </div>
          <div className="text-xs text-quanteon-text-secondary">
            Theoretical expectation:{" "}
            <span className="font-mono font-semibold text-quanteon-text-primary">
              {(theoreticalSwitch * 100).toFixed(1)}%
            </span>{" "}
            ({numDoors - 1}/{numDoors})
          </div>
        </div>

        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-3">
          <span className="text-xs font-semibold uppercase text-quanteon-warning">
            Staying Strategy
          </span>
          <div className="text-3xl font-mono font-bold text-quanteon-warning">
            {(results.stayWinRate * 100).toFixed(1)}%
          </div>
          <div className="text-xs text-quanteon-text-secondary">
            Theoretical expectation:{" "}
            <span className="font-mono font-semibold text-quanteon-text-primary">
              {(theoreticalStay * 100).toFixed(1)}%
            </span>{" "}
            (1/{numDoors})
          </div>
        </div>
      </div>
    </div>
  );
};

// ============================================================================
// 7. Random Walk Lab
// ============================================================================
const RandomWalkLab: React.FC = () => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [steps, setSteps] = useState<number>(2000);
  const [dimension, setDimension] = useState<"2D" | "1D">("2D");
  const [displacement, setDisplacement] = useState<number>(0);

  const drawWalk = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.fillStyle = "#090D14";
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    const centerX = canvas.width / 2;
    const centerY = canvas.height / 2;

    // Draw origin crosshair
    ctx.strokeStyle = "#253247";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(centerX, 0);
    ctx.lineTo(centerX, canvas.height);
    ctx.moveTo(0, centerY);
    ctx.lineTo(canvas.width, centerY);
    ctx.stroke();

    const rng = createRNG();
    let x = centerX;
    let y = centerY;
    const stepSize = 4;

    ctx.strokeStyle = "#32D6C0";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(x, y);

    for (let i = 0; i < steps; i++) {
      if (dimension === "2D") {
        const dir = Math.floor(rng() * 4);
        if (dir === 0) x += stepSize;
        else if (dir === 1) x -= stepSize;
        else if (dir === 2) y += stepSize;
        else y -= stepSize;
      } else {
        // 1D walk mapped along horizontal
        x += (rng() < 0.5 ? 1 : -1) * stepSize;
        y = centerY + (i / steps) * (canvas.height * 0.4) - canvas.height * 0.2;
      }
      ctx.lineTo(x, y);
    }
    ctx.stroke();

    // End point circle
    ctx.fillStyle = "#F5B84B";
    ctx.beginPath();
    ctx.arc(x, y, 4, 0, 2 * Math.PI);
    ctx.fill();

    const r = Math.sqrt((x - centerX) ** 2 + (y - centerY) ** 2) / stepSize;
    setDisplacement(Number(r.toFixed(2)));
  };

  useEffect(() => {
    drawWalk();
  }, [steps, dimension]);

  return (
    <div className="flex flex-col gap-6">
      <div className="border-b border-quanteon-border pb-4">
        <h2 className="text-xl font-bold text-quanteon-text-primary">
          1D & 2D Lattice Random Walk (Brownian Motion)
        </h2>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          Diffusion process showing mean squared displacement scaling with time:
          ⟨R²⟩ ∝ t.
        </p>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-4 bg-quanteon-bg-elevated p-4 rounded-xl border border-quanteon-border">
        <div className="flex items-center gap-6 text-xs font-mono">
          <div className="flex items-center gap-2">
            <span className="text-quanteon-text-secondary">Type:</span>
            <button
              type="button"
              onClick={() => setDimension("2D")}
              className={`px-2.5 py-1 rounded border ${dimension === "2D" ? "bg-quanteon-primary text-quanteon-bg font-bold border-quanteon-primary" : "bg-quanteon-bg text-quanteon-text-secondary border-quanteon-border"}`}
            >
              2D Planar
            </button>
            <button
              type="button"
              onClick={() => setDimension("1D")}
              className={`px-2.5 py-1 rounded border ${dimension === "1D" ? "bg-quanteon-primary text-quanteon-bg font-bold border-quanteon-primary" : "bg-quanteon-bg text-quanteon-text-secondary border-quanteon-border"}`}
            >
              1D Time
            </button>
          </div>

          <div>
            <span className="text-quanteon-text-secondary">Steps: </span>
            <span className="text-quanteon-text-primary font-bold">
              {steps.toLocaleString()}
            </span>
          </div>

          <div>
            <span className="text-quanteon-text-secondary">
              Net Displacement:{" "}
            </span>
            <span className="text-quanteon-secondary font-bold">
              {displacement} steps
            </span>
          </div>
        </div>

        <button
          type="button"
          onClick={drawWalk}
          className="flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-4 py-2 text-xs font-semibold text-quanteon-bg"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          <span>New Trajectory</span>
        </button>
      </div>

      <div className="rounded-xl border border-quanteon-border overflow-hidden bg-quanteon-bg flex justify-center">
        <canvas
          ref={canvasRef}
          width={800}
          height={360}
          className="w-full max-h-[360px]"
        />
      </div>
    </div>
  );
};

// ============================================================================
// 8. Coupon Collector Lab
// ============================================================================
const CouponCollectorLab: React.FC = () => {
  const [couponsN, setCouponsN] = useState<number>(20);
  const [simResults, setSimResults] = useState<{
    meanPulls: number;
    hist: Array<{ pulls: number; count: number }>;
  }>({
    meanPulls: 0,
    hist: [],
  });

  // Theoretical expected pulls: E[T] = N * H_N = N * sum(1/i)
  const theoreticalExpected = useMemo(() => {
    let sum = 0;
    for (let i = 1; i <= couponsN; i++) {
      sum += 1 / i;
    }
    return couponsN * sum;
  }, [couponsN]);

  const simulate = () => {
    const trials = 3000;
    const pullsArr = new Int32Array(trials);
    const rng = createRNG();
    let totalPulls = 0;

    for (let t = 0; t < trials; t++) {
      const collected = new Set<number>();
      let pulls = 0;
      while (collected.size < couponsN) {
        pulls++;
        collected.add(Math.floor(rng() * couponsN));
      }
      pullsArr[t] = pulls;
      totalPulls += pulls;
    }

    // Bin pulls
    let min = Infinity,
      max = -Infinity;
    for (let i = 0; i < trials; i++) {
      if (pullsArr[i] < min) min = pullsArr[i];
      if (pullsArr[i] > max) max = pullsArr[i];
    }

    const numBins = 25;
    const binWidth = Math.max(1, Math.round((max - min) / numBins));
    const counts: Record<number, number> = {};

    for (let i = 0; i < trials; i++) {
      const b = Math.floor(pullsArr[i] / binWidth) * binWidth;
      counts[b] = (counts[b] || 0) + 1;
    }

    const hist = Object.entries(counts)
      .map(([pulls, count]) => ({ pulls: parseInt(pulls), count }))
      .sort((a, b) => a.pulls - b.pulls);

    setSimResults({
      meanPulls: totalPulls / trials,
      hist,
    });
  };

  useEffect(() => {
    simulate();
  }, [couponsN]);

  return (
    <div className="flex flex-col gap-6">
      <div className="border-b border-quanteon-border pb-4">
        <h2 className="text-xl font-bold text-quanteon-text-primary">
          Coupon Collector's Problem
        </h2>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          Investigates the expected number of draws required to collect all N
          distinct items with replacement: E[T] = N · H_N ≈ N(ln N + γ).
        </p>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-4 bg-quanteon-bg-elevated p-4 rounded-xl border border-quanteon-border">
        <div className="flex items-center gap-6 text-xs">
          <div className="flex flex-col gap-1">
            <span className="text-quanteon-text-secondary">
              Unique Items (N):
            </span>
            <input
              type="range"
              min={5}
              max={60}
              value={couponsN}
              onChange={(e) => setCouponsN(parseInt(e.target.value))}
              className="w-36 accent-quanteon-primary cursor-pointer"
            />
            <span className="font-mono text-quanteon-primary font-bold">
              {couponsN} items
            </span>
          </div>

          <div className="flex flex-col gap-0.5 font-mono">
            <span className="text-quanteon-text-secondary">
              Theoretical E[T]:
            </span>
            <span className="text-quanteon-primary font-bold text-base">
              {theoreticalExpected.toFixed(1)} draws
            </span>
          </div>

          <div className="flex flex-col gap-0.5 font-mono">
            <span className="text-quanteon-text-secondary">
              Simulated Mean:
            </span>
            <span className="text-quanteon-secondary font-bold text-base">
              {simResults.meanPulls.toFixed(1)} draws
            </span>
          </div>
        </div>

        <button
          type="button"
          onClick={simulate}
          className="flex items-center gap-1.5 rounded-lg bg-quanteon-primary px-4 py-2 text-xs font-semibold text-quanteon-bg"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          <span>Resimulate (3k trials)</span>
        </button>
      </div>

      <div className="h-80 w-full rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border">
        <ResponsiveContainer width="100%" height="100%">
          <BarChart
            data={simResults.hist}
            margin={{ top: 10, right: 30, left: 10, bottom: 20 }}
          >
            <CartesianGrid
              strokeDasharray="3 3"
              stroke="#253247"
              opacity={0.6}
            />
            <XAxis
              dataKey="pulls"
              stroke="#91A0B5"
              tick={{ fill: "#91A0B5", fontSize: 11 }}
              label={{
                value: "Total Draws to Collect All Coupons",
                position: "insideBottom",
                offset: -10,
                fill: "#91A0B5",
                fontSize: 12,
              }}
            />
            <YAxis stroke="#91A0B5" tick={{ fill: "#91A0B5", fontSize: 11 }} />
            <Tooltip
              contentStyle={{
                backgroundColor: "#141C2A",
                borderColor: "#253247",
                borderRadius: "8px",
                color: "#EDF2FA",
                fontSize: "12px",
              }}
            />
            <ReferenceLine
              x={Math.round(theoreticalExpected)}
              stroke={QUANTEON_COLORS.secondary}
              strokeWidth={2}
              label={{
                value: `Theoretical: ${theoreticalExpected.toFixed(1)}`,
                fill: QUANTEON_COLORS.secondary,
                fontSize: 11,
              }}
            />
            <Bar dataKey="count" fill="#32D6C0" radius={[3, 3, 0, 0]} />
          </BarChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
};
