import React, { useEffect, useMemo, useState } from "react";
import {
  ResponsiveContainer,
  ComposedChart,
  Area,
  Line,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Cell,
} from "recharts";
import {
  Atom,
  Brain,
  GitBranch,
  Sigma,
  Sparkles,
  Waves,
} from "lucide-react";
import {
  SpectralRoughVolatilityEngine,
  computePathSignature,
  signatureMMD,
  leadLagTransform,
  FourierNeuralOperator1D,
  MartingaleNeuralSDE,
  solveQUBOSimulatedQuantumAnnealing,
  quantumAmplitudeEstimate,
  estimateCausalEffectDML,
  discoverCausalDAG,
  runStructuralCounterfactual,
  hbpiHestonCallMc,
  gemCnAmericanPut,
  runMsoeMlmc,
  solveChebTtDefectCorrection3d,
  digitalCallAadVibrato,
} from "@quanteon/core";
import {
  ensureWasmReady,
  runHbpiWithFallback,
  runGemCnWithFallback,
  runMsoEMlmcWithFallback,
  runChebTtWithFallback,
  runAadVibratoWithFallback,
} from "@quanteon/wasm";
import {
  GlassCard,
  StatTile,
  RangeControl,
  GlassCheckbox,
  PillTabs,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

type ResearchTab = "experimental" | "rough" | "signatures" | "neural" | "annealing" | "causal";

export const ResearchLabPage: React.FC = () => {
  const [tab, setTab] = useState<ResearchTab>("experimental");
  const [wasmReady, setWasmReady] = useState(false);

  useEffect(() => {
    let active = true;
    ensureWasmReady().then((ok) => {
      if (active) setWasmReady(ok);
    });
    return () => {
      active = false;
    };
  }, []);

  // Rough Vol Controls
  const [hurst, setHurst] = useState(0.12);
  const [eta, setEta] = useState(1.6);
  const [rho, setRho] = useState(-0.75);
  const [adaptiveHurst, setAdaptiveHurst] = useState(true);

  // Experimental Algorithms Live Summary (WASM when loaded, TS fallback otherwise)
  const experimentalSummary = useMemo(() => {
    const hbpi = runHbpiWithFallback(
      {
        s0: 100,
        v0: 0.04,
        kappa: 0.5,
        theta: 0.04,
        xi: 1.0,
        rate: 0.05,
        rho: -0.7,
        maturity: 1.0,
        strike: 100,
        steps: 32,
        paths: 500,
        seed: 42,
      },
      () =>
        hbpiHestonCallMc(
          { s0: 100, v0: 0.04, kappa: 0.5, theta: 0.04, xi: 1.0, rate: 0.05, rho: -0.7, maturity: 1.0 },
          100,
          32,
          500,
          42,
        ),
    );
    const gem = runGemCnWithFallback(
      {
        s0: 100,
        strike: 100,
        rate: 0.05,
        vol: 0.2,
        maturity: 1.0,
        spaceSteps: 64,
        timeSteps: 64,
        sMax: 400,
        eta: 1e-4,
        smoothPasses: 2,
        relax: 0.2,
      },
      () =>
        gemCnAmericanPut({
          s0: 100,
          strike: 100,
          rate: 0.05,
          vol: 0.2,
          maturity: 1.0,
          spaceSteps: 64,
          timeSteps: 64,
          sMax: 400,
          eta: 1e-4,
          smoothPasses: 2,
          relax: 0.2,
        }),
    );
    const mlmc = runMsoEMlmcWithFallback(
      {
        s0: 100,
        strike: 100,
        xi0: 0.04,
        hurst,
        eta,
        rho,
        maturity: 0.5,
        baseSteps: 8,
        maxLevels: 3,
        baseRank: 3,
        targetRmse: 0.1,
        pilotPaths: 64,
        seed: 42,
      },
      () =>
        runMsoeMlmc(
          {
            s0: 100,
            strike: 100,
            xi0: 0.04,
            hurst,
            eta,
            rho,
            maturity: 0.5,
            baseSteps: 8,
            refineFactor: 2,
            maxLevels: 3,
            baseRank: 3,
            targetRmse: 0.1,
            seed: 42,
          },
          64,
        ),
    );
    const cheb = runChebTtWithFallback(
      {
        nodesPerDim: 7,
        sMax: 200,
        strike: 100,
        rate: 0.05,
        vol0: 0.2,
        vol1: 0.25,
        vol2: 0.2,
        dt: 0.02,
        correctionSweeps: 4,
        damping: 0.7,
      },
      () =>
        solveChebTtDefectCorrection3d({
          nodesPerDim: 7,
          sMax: 200,
          strike: 100,
          rate: 0.05,
          vols: [0.2, 0.25, 0.2],
          dt: 0.02,
          correctionSweeps: 4,
          damping: 0.7,
        }),
    );
    const vib = runAadVibratoWithFallback(
      {
        s0: 100,
        strike: 100,
        rate: 0.05,
        vol: 0.2,
        maturity: 1.0,
        steps: 8,
        paths: 1000,
        seed: 42,
      },
      () =>
        digitalCallAadVibrato(
          { s0: 100, strike: 100, rate: 0.05, vol: 0.2, maturity: 1.0, steps: 8 },
          1000,
          42,
        ),
    );
    return { hbpi, gem, mlmc, cheb, vib, wasmReady };
  }, [hurst, eta, rho, wasmReady]);

  // Annealing Controls
  const [trotterSlices, setTrotterSlices] = useState(8);
  const [sweeps, setSweeps] = useState(160);

  // Causal Intervention Control
  const [shockValue, setShockValue] = useState(-2.5);

  // 1. SM-rBergomi Rough Volatility
  const roughData = useMemo(() => {
    const engine = new SpectralRoughVolatilityEngine({
      s0: 100,
      v0: 0.04,
      hurst,
      eta,
      rho,
      rate: 0.03,
      maturity: 1.0,
      steps: 120,
      numFactors: 8,
      adaptiveHurst: adaptiveHurst
        ? { hMin: Math.max(0.04, hurst - 0.05), hMax: Math.min(0.45, hurst + 0.14), vThreshold: 0.06, steepness: 25 }
        : undefined,
      seed: 42,
    });
    const path = engine.simulatePath(0);
    const pricing = engine.priceEuropeanOption(100, true, 120);
    const kernel = engine.getKernelApproximation();
    const rows = Array.from({ length: path.times.length }, (_, i) => ({
      t: Number(path.times[i]!.toFixed(2)),
      price: Number(path.prices[i]!.toFixed(2)),
      vol: Number((Math.sqrt(path.variances[i]!) * 100).toFixed(2)),
      hEff: Number(path.effectiveHurst[i]!.toFixed(3)),
    }));
    return { rows, pricing, kernel };
  }, [hurst, eta, rho, adaptiveHurst]);

  // 2. Path Signatures & Sig-MMD
  const sigData = useMemo(() => {
    const bullPath = Array.from({ length: 40 }, (_, i) => 100 + i * 0.45 + Math.sin(i * 0.4) * 1.8);
    const stressPath = Array.from({ length: 40 }, (_, i) => 100 - i * 0.35 + Math.cos(i * 0.7) * 3.6);
    const llBull = leadLagTransform(bullPath);
    const llStress = leadLagTransform(stressPath);
    const sigBull = computePathSignature(llBull, 3);
    const sigStress = computePathSignature(llStress, 3);

    const sampleA = [llBull, leadLagTransform(bullPath.map((v, i) => v + Math.sin(i) * 0.4))];
    const sampleB = [llStress, leadLagTransform(stressPath.map((v, i) => v - Math.cos(i) * 0.5))];
    const mmd = signatureMMD(sampleA, sampleB, 2);

    const bars = Array.from({ length: Math.min(12, sigBull.signature.length) }, (_, i) => ({
      term: `S_${i}`,
      bull: Number(sigBull.signature[i]!.toFixed(3)),
      stress: Number((sigStress.signature[i] ?? 0).toFixed(3)),
    }));
    return { mmd, bullNorm: sigBull.signature.length, logLen: sigBull.logSignature.length, bars };
  }, []);

  // 3. Fourier Neural Operator & Martingale Neural SDE
  const neuralData = useMemo(() => {
    const fno = new FourierNeuralOperator1D({ modes: 8, learningRate: 0.04, seed: 42 });
    const gridN = 32;
    const input = new Float64Array(gridN);
    const target = new Float64Array(gridN);
    for (let i = 0; i < gridN; i++) {
      const x = (i / (gridN - 1)) * 2 - 1;
      input[i] = Math.max(0, x);
      target[i] = Math.max(0, x) + 0.15 * Math.exp(-3 * x * x);
    }
    const loss = fno.fit([input], [target], 18);
    const pred = fno.forward(input, 48);

    const sde = new MartingaleNeuralSDE({
      s0: 100,
      rate: 0.04,
      maturity: 1.0,
      steps: 40,
      hiddenDim: 8,
      enforceMartingale: true,
      seed: 101,
    });
    const ensemble = sde.simulateEnsemble(120);

    const fnoRows = Array.from({ length: pred.length }, (_, i) => ({
      x: Number(((i / (pred.length - 1)) * 2 - 1).toFixed(2)),
      fnoOut: Number(pred[i]!.toFixed(4)),
      payoff: Number(Math.max(0, (i / (pred.length - 1)) * 2 - 1).toFixed(4)),
    }));
    return { loss, ensemble, fnoRows };
  }, []);

  // 4. Tensor Annealing (PIMC-SQA QUBO) & Chebyshev QAE
  const annealingData = useMemo(() => {
    const tickers = ["NVDA", "MSFT", "AAPL", "GOOG", "TLT", "GLD", "BTC", "SPX"];
    const mu = [0.22, 0.16, 0.14, 0.15, 0.04, 0.07, 0.28, 0.11];
    const n = tickers.length;
    const Q: number[][] = Array.from({ length: n }, (_, i) =>
      Array.from({ length: n }, (_, j) => (i === j ? 0.08 : 0.025)),
    );
    const c = mu.map((m) => -m);
    const sqa = solveQUBOSimulatedQuantumAnnealing(
      { Q, c, cardinality: 4, cardinalityPenalty: 0.6 },
      { trotterSlices, sweeps, beta: 4.5, initialTransverseField: 2.5, seed: 42 },
    );

    const qae = quantumAmplitudeEstimate((u) => Math.max(0, Math.exp(-0.5 * u * u) - 0.5), 32);

    const assetBars = tickers.map((t, i) => ({
      ticker: t,
      selected: sqa.bestBitstring[i] ?? 0,
      expectedRet: Number((mu[i]! * 100).toFixed(1)),
    }));
    return { sqa, qae, assetBars };
  }, [trotterSlices, sweeps]);

  // 5. Causal Discovery (NOTEARS + DML + Pearl do-Calculus)
  const causalData = useMemo(() => {
    const nodes = ["FedRate", "VIX", "CreditSpread", "EquityRet", "Liquidity"];
    const data: number[][] = [];
    const confounders: number[][] = [];
    const treatment: number[] = [];
    const outcome: number[] = [];

    let s = 1234;
    const rand = () => {
      let t = (s += 0x6d2b79f5);
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    const g = () =>
      Math.sqrt(-2 * Math.log(Math.max(1e-9, rand()))) * Math.cos(2 * Math.PI * rand());

    for (let i = 0; i < 120; i++) {
      const rate = g();
      const vix = 0.55 * rate + 0.6 * g();
      const spread = 0.5 * vix + 0.3 * rate + 0.5 * g();
      const liq = -0.45 * spread + 0.5 * g();
      const eq = -0.65 * vix - 0.4 * spread + 0.35 * liq + 0.4 * g();
      data.push([rate, vix, spread, eq, liq]);
      confounders.push([rate, spread]);
      treatment.push(vix);
      outcome.push(eq);
    }

    const dml = estimateCausalEffectDML(confounders, treatment, outcome, 5, 0.05);
    const dag = discoverCausalDAG(data, nodes, { l1Lambda: 0.05, threshold: 0.12, maxIters: 60 });
    const cf = runStructuralCounterfactual(dag, [0, 0, 0, 0, 0], "VIX", shockValue);

    const cfBars = nodes.map((n) => ({
      node: n,
      delta: Number((cf.causalDeltas[n] ?? 0).toFixed(3)),
    }));
    return { dml, dag, cf, cfBars };
  }, [shockValue]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Advanced Quantitative Research Lab
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Live <code className="text-[var(--q-primary)]">@quanteon/core/advanced</code> —
            SM-rBergomi, Path Signatures, FNO + Martingale Neural SDE, PIMC-SQA Tensor Annealing, and Causal Discovery.
          </p>
        </div>
        <PillTabs
          tabs={[
            { id: "experimental", label: "Experimental", icon: Sparkles },
            { id: "rough", label: "Rough Vol", icon: Waves },
            { id: "signatures", label: "Path Signatures", icon: Sigma },
            { id: "neural", label: "FNO & Neural SDE", icon: Brain },
            { id: "annealing", label: "Tensor Annealing", icon: Atom },
            { id: "causal", label: "Causal DAG", icon: GitBranch },
          ]}
          active={tab}
          onChange={setTab}
        />
      </div>

      {/* TAB 0: EXPERIMENTAL ALGORITHMS */}
      {tab === "experimental" && (
        <div className="grid grid-cols-2 lg:grid-cols-3 gap-3.5">
          <StatTile
            label="HBPI Heston Call"
            value={`$${experimentalSummary.hbpi.result.price.toFixed(3)}`}
            sublabel={`${experimentalSummary.hbpi.backend.toUpperCase()} · min v_t: ${experimentalSummary.hbpi.result.minVariance.toExponential(2)}`}
            icon={Waves}
            accent="primary"
          />
          <StatTile
            label="GEM-CN American Put"
            value={`$${experimentalSummary.gem.result.price.toFixed(3)}`}
            sublabel={`${experimentalSummary.gem.backend.toUpperCase()} · min gap: ${experimentalSummary.gem.result.minNodeGap.toFixed(4)}`}
            icon={Sigma}
            accent="secondary"
          />
          <StatTile
            label="mSOE-MLMC Rough Call"
            value={`$${experimentalSummary.mlmc.result.price.toFixed(3)}`}
            sublabel={`${experimentalSummary.mlmc.backend.toUpperCase()} · SE: ±${experimentalSummary.mlmc.result.stdError.toFixed(3)}`}
            icon={Sparkles}
            accent="accent"
          />
          <StatTile
            label="Cheb-TT 3D Basket"
            value={`$${experimentalSummary.cheb.result.centerPrice.toFixed(3)}`}
            sublabel={`${experimentalSummary.cheb.backend.toUpperCase()} · L∞ res: ${experimentalSummary.cheb.result.finalResidualLinf.toExponential(2)}`}
            icon={Atom}
            accent="warning"
          />
          <StatTile
            label="AAD–Vibrato Digital"
            value={`$${experimentalSummary.vib.result.price.toFixed(3)}`}
            sublabel={`${experimentalSummary.vib.backend.toUpperCase()} · Delta: ${experimentalSummary.vib.result.delta.toFixed(4)}`}
            icon={Brain}
            accent="primary"
          />
        </div>
      )}

      {/* TAB 1: ROUGH VOLATILITY */}
      {tab === "rough" && (
        <>
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
            <StatTile
              label="ATM Call Price"
              value={`$${roughData.pricing.price.toFixed(3)}`}
              sublabel={`SE: ±${roughData.pricing.standardError.toFixed(3)}`}
              icon={Waves}
              accent="primary"
            />
            <StatTile
              label="ATM Skew Slope"
              value={roughData.pricing.atmSkewSlope.toFixed(3)}
              sublabel={`Power-law τ^(H - 0.5)`}
              icon={Sparkles}
              accent="accent"
            />
            <StatTile
              label="Kernel Lift Factors"
              value={roughData.kernel.weights.length}
              sublabel={`Max rel err: ${(roughData.kernel.maxRelativeError * 100).toFixed(2)}%`}
              icon={Sigma}
              accent="secondary"
            />
            <StatTile
              label="Complexity"
              value="O(M·N)"
              sublabel="Spectral-Markovian lift"
              icon={Atom}
              accent="warning"
            />
          </div>

          <GlassCard title="SM-rBergomi Parameters" icon={Waves}>
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4 items-center">
              <RangeControl
                label="Hurst Exponent (H)"
                value={hurst}
                min={0.05}
                max={0.45}
                step={0.01}
                format={(v) => v.toFixed(2)}
                onChange={setHurst}
              />
              <RangeControl
                label="Vol-of-Vol (η)"
                value={eta}
                min={0.4}
                max={3.0}
                step={0.1}
                format={(v) => v.toFixed(1)}
                onChange={setEta}
              />
              <RangeControl
                label="Spot-Vol Corr (ρ)"
                value={rho}
                min={-0.95}
                max={0.2}
                step={0.05}
                format={(v) => v.toFixed(2)}
                onChange={setRho}
              />
              <GlassCheckbox
                checked={adaptiveHurst}
                onChange={setAdaptiveHurst}
                label="Adaptive Stress Hurst H(v_t)"
              />
            </div>
          </GlassCard>

          <GlassCard
            title="Simulated Rough Bergomi Trajectory: Spot Price & Instantaneous Volatility (%)"
            subtitle="Markovian multi-factor lift of the singular Volterra fractional kernel"
            icon={Waves}
            accent="primary"
          >
            <ChartFrame height={330}>
              <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
                <ComposedChart data={roughData.rows} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                  <defs>
                    <linearGradient id="rvPriceGrad" x1="0" y1="0" x2="0" y2="1">
                      <stop offset="5%" stopColor="var(--q-primary)" stopOpacity={0.35} />
                      <stop offset="95%" stopColor="var(--q-primary)" stopOpacity={0} />
                    </linearGradient>
                  </defs>
                  <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                  <XAxis dataKey="t" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <YAxis yAxisId="p" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} domain={["auto", "auto"]} />
                  <YAxis yAxisId="v" orientation="right" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <Tooltip content={<GlassTooltip labelPrefix="t = " />} />
                  <Area
                    yAxisId="p"
                    type="monotone"
                    dataKey="price"
                    name="Spot Price"
                    stroke={CHART_COLORS.primary}
                    strokeWidth={2.2}
                    fill="url(#rvPriceGrad)"
                  />
                  <Line
                    yAxisId="v"
                    type="monotone"
                    dataKey="vol"
                    name="Inst. Vol (%)"
                    stroke={CHART_COLORS.accent}
                    strokeWidth={1.8}
                    dot={false}
                  />
                </ComposedChart>
              </ResponsiveContainer>
            </ChartFrame>
          </GlassCard>
        </>
      )}

      {/* TAB 2: PATH SIGNATURES */}
      {tab === "signatures" && (
        <>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
            <StatTile
              label="Signature MMD Distance"
              value={sigData.mmd.toFixed(4)}
              sublabel="Two-sample regime separation"
              icon={Sigma}
              accent="primary"
            />
            <StatTile
              label="Truncated Sig Dim (N=3)"
              value={sigData.bullNorm}
              sublabel="Chen's identity tensor terms"
              icon={Sparkles}
              accent="accent"
            />
            <StatTile
              label="Log-Signature Dim"
              value={sigData.logLen}
              sublabel="Lyndon basis compression"
              icon={Atom}
              accent="secondary"
            />
          </div>

          <GlassCard
            title="Path Signature Feature Spectrum (Bull vs Stress Regime)"
            subtitle="Lead-lag transformed iterated path integrals comparing regime geometries"
            icon={Sigma}
            accent="accent"
          >
            <ChartFrame height={320}>
              <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
                <BarChart data={sigData.bars} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                  <XAxis dataKey="term" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <Tooltip content={<GlassTooltip />} />
                  <Bar dataKey="bull" name="Bull Regime Sig" fill={CHART_COLORS.primary} radius={[4, 4, 0, 0]} />
                  <Bar dataKey="stress" name="Stress Regime Sig" fill={CHART_COLORS.danger} radius={[4, 4, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </ChartFrame>
          </GlassCard>
        </>
      )}

      {/* TAB 3: FNO & MARTINGALE NEURAL SDE */}
      {tab === "neural" && (
        <>
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
            <StatTile
              label="FNO Initial Loss"
              value={neuralData.loss.initialLoss.toFixed(5)}
              sublabel="Before spectral training"
              icon={Brain}
              accent="warning"
            />
            <StatTile
              label="FNO Final Loss"
              value={neuralData.loss.finalLoss.toFixed(5)}
              sublabel="18 spectral epochs"
              icon={Sparkles}
              accent="secondary"
            />
            <StatTile
              label="Martingale Drift Error"
              value={neuralData.ensemble.martingaleError.toExponential(2)}
              sublabel="Exact no-arbitrage projection"
              icon={Atom}
              accent="primary"
            />
            <StatTile
              label="Neural SDE Mean S_T"
              value={`$${neuralData.ensemble.discountedMean.toFixed(2)}`}
              sublabel={`Discounted E[e^-rT S_T] ≈ $100`}
              icon={Waves}
              accent="accent"
            />
          </div>

          <GlassCard
            title="Zero-Shot Super-Resolution FNO Pricing Profile (32 → 48 Grid)"
            subtitle="1D Fourier Neural Operator mapping payoff geometry to smooth option value surface"
            icon={Brain}
            accent="primary"
          >
            <ChartFrame height={320}>
              <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
                <ComposedChart data={neuralData.fnoRows} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                  <XAxis dataKey="x" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <Tooltip content={<GlassTooltip labelPrefix="Moneyness " />} />
                  <Line type="monotone" dataKey="payoff" name="Terminal Payoff" stroke={CHART_COLORS.muted} strokeDasharray="4 4" dot={false} />
                  <Line type="monotone" dataKey="fnoOut" name="FNO Super-Res Value" stroke={CHART_COLORS.primary} strokeWidth={2.5} dot={false} />
                </ComposedChart>
              </ResponsiveContainer>
            </ChartFrame>
          </GlassCard>
        </>
      )}

      {/* TAB 4: TENSOR ANNEALING */}
      {tab === "annealing" && (
        <>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
            <StatTile
              label="Best QUBO Energy"
              value={annealingData.sqa.bestEnergy.toFixed(4)}
              sublabel="PIMC-SQA ground state"
              icon={Atom}
              accent="primary"
            />
            <StatTile
              label="Selected Assets"
              value={`${annealingData.sqa.bestBitstring.reduce((a, b) => a + b, 0)} / 8`}
              sublabel="Cardinality target = 4"
              icon={Sparkles}
              accent="secondary"
            />
            <StatTile
              label="Chebyshev QAE Estimate"
              value={annealingData.qae.estimate.toFixed(4)}
              sublabel={`${annealingData.qae.queries} oracle queries`}
              icon={Sigma}
              accent="accent"
            />
          </div>

          <GlassCard title="Path-Integral Simulated Quantum Annealing Controls" icon={Atom}>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <RangeControl
                label="Trotter Replicas (P)"
                value={trotterSlices}
                min={4}
                max={16}
                step={2}
                onChange={setTrotterSlices}
              />
              <RangeControl
                label="Monte Carlo Sweeps"
                value={sweeps}
                min={50}
                max={400}
                step={25}
                onChange={setSweeps}
              />
            </div>
          </GlassCard>

          <GlassCard
            title="Discrete Portfolio QUBO Selection (Highlighted = Selected by SQA)"
            subtitle="Expected return (%) per candidate ticker; glowing bars denote bit z_i = 1"
            icon={Atom}
            accent="secondary"
          >
            <ChartFrame height={290}>
              <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
                <BarChart data={annealingData.assetBars} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                  <XAxis dataKey="ticker" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} tickFormatter={(v) => `${v}%`} />
                  <Tooltip content={<GlassTooltip valueFormatter={(v) => `${v}%`} />} />
                  <Bar dataKey="expectedRet" name="Expected Return" radius={[8, 8, 0, 0]}>
                    {annealingData.assetBars.map((entry, idx) => (
                      <Cell
                        key={idx}
                        fill={entry.selected === 1 ? CHART_COLORS.secondary : "rgba(148,163,184,0.22)"}
                      />
                    ))}
                  </Bar>
                </BarChart>
              </ResponsiveContainer>
            </ChartFrame>
          </GlassCard>
        </>
      )}

      {/* TAB 5: CAUSAL DISCOVERY */}
      {tab === "causal" && (
        <>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
            <StatTile
              label="DML ATE (VIX → Equity)"
              value={causalData.dml.ate.toFixed(3)}
              sublabel={`t-stat: ${causalData.dml.tStat.toFixed(2)} (5-fold cross-fit)`}
              icon={GitBranch}
              accent="danger"
            />
            <StatTile
              label="Discovered DAG Edges"
              value={causalData.dag.edges.length}
              sublabel={`Acyclicity h(W) = ${causalData.dag.acyclicityPenalty.toExponential(2)}`}
              icon={Sparkles}
              accent="primary"
            />
            <StatTile
              label="Intervention"
              value={`do(VIX = ${shockValue.toFixed(1)}σ)`}
              sublabel="Pearl graph mutilation"
              icon={Atom}
              accent="warning"
            />
          </div>

          <GlassCard title="Pearl do-Calculus Counterfactual Stress Intervention" icon={GitBranch}>
            <RangeControl
              label="Intervene on Volatility Regime: do(VIX = x)"
              value={shockValue}
              min={-4}
              max={4}
              step={0.25}
              format={(v) => `${v > 0 ? "+" : ""}${v.toFixed(2)}σ`}
              onChange={setShockValue}
            />
          </GlassCard>

          <GlassCard
            title="Structural Causal Propagation Δ across Macro-Market Nodes"
            subtitle="Propagated counterfactual shift after cutting incoming edges into VIX"
            icon={GitBranch}
            accent="accent"
          >
            <ChartFrame height={290}>
              <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
                <BarChart data={causalData.cfBars} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                  <XAxis dataKey="node" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <Tooltip content={<GlassTooltip valueFormatter={(v) => `${v > 0 ? "+" : ""}${v.toFixed(3)}σ`} />} />
                  <Bar dataKey="delta" name="Counterfactual Shift" radius={[6, 6, 0, 0]}>
                    {causalData.cfBars.map((entry, idx) => (
                      <Cell
                        key={idx}
                        fill={entry.delta >= 0 ? CHART_COLORS.secondary : CHART_COLORS.danger}
                      />
                    ))}
                  </Bar>
                </BarChart>
              </ResponsiveContainer>
            </ChartFrame>
          </GlassCard>
        </>
      )}
    </div>
  );
};
