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
  hbpiVarianceStep,
  hestonFullTruncationCallMc,
  gemCnAmericanPut,
  cnAmericanPutUniform,
  cnAmericanPutSinh,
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
import { MathTex } from "../components/MathTex";

type ResearchTab = "experimental" | "rough" | "signatures" | "neural" | "annealing" | "causal";

export const ResearchLabPage: React.FC = () => {
  const [tab, setTab] = useState<ResearchTab>("experimental");
  const [wasmReady, setWasmReady] = useState(false);

  useEffect(() => {
    let active = true;
    ensureWasmReady().then((ok: boolean) => {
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

  // Experimental Algorithm Controls
  const [expSteps, setExpSteps] = useState(32);
  const [gemEtaExp, setGemEtaExp] = useState(-4);
  const [gemRelax, setGemRelax] = useState(0.2);

  // Experimental Algorithms Live Summary (WASM when loaded, TS fallback otherwise)
  const experimentalSummary = useMemo(() => {
    const gemEta = Math.pow(10, gemEtaExp);
    const hestonCfg = { s0: 100, v0: 0.04, kappa: 0.5, theta: 0.04, xi: 1.0, rate: 0.05, rho: -0.7, maturity: 1.0 };
    const hbpi = runHbpiWithFallback(
      { ...hestonCfg, strike: 100, steps: expSteps, paths: 500, seed: 42 },
      () => hbpiHestonCallMc(hestonCfg, 100, expSteps, 500, 42),
    );
    const hestonFt = hestonFullTruncationCallMc(hestonCfg, 100, expSteps, 500, 42);

    // Sample single variance trajectory under severe Feller violation (HBPI vs Euler FT)
    const dtPath = 1.0 / expSteps;
    const sqrtDtPath = Math.sqrt(dtPath);
    let vHbpi = 0.04;
    let vFt = 0.04;
    let rngState = 1337;
    const nextN = () => {
      const u = () => {
        let t = (rngState += 0x6d2b79f5);
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return Math.max(1e-9, ((t ^ (t >>> 14)) >>> 0) / 4294967296);
      };
      return Math.sqrt(-2 * Math.log(u())) * Math.cos(2 * Math.PI * u());
    };
    const variancePath: { step: number; hbpi: number; fullTrunc: number }[] = [
      { step: 0, hbpi: vHbpi, fullTrunc: vFt },
    ];
    for (let i = 1; i <= expSteps; i++) {
      const z = nextN();
      vHbpi = hbpiVarianceStep(vHbpi, 0.5, 0.04, 1.0, 0.25, dtPath, sqrtDtPath, z);
      const vPos = Math.max(vFt, 0);
      vFt = Math.max(0, vFt + 0.5 * (0.04 - vPos) * dtPath + Math.sqrt(vPos * dtPath) * z);
      variancePath.push({
        step: i,
        hbpi: Number(vHbpi.toFixed(5)),
        fullTrunc: Number(vFt.toFixed(5)),
      });
    }

    const gemCfg = {
      s0: 100,
      strike: 100,
      rate: 0.05,
      vol: 0.2,
      maturity: 1.0,
      spaceSteps: 64,
      timeSteps: 64,
      sMax: 400,
      eta: gemEta,
      smoothPasses: 2,
      relax: gemRelax,
    };
    const gemRaw = gemCnAmericanPut(gemCfg);
    const cnUnif = cnAmericanPutUniform(gemCfg);
    const cnSinh = cnAmericanPutSinh({ ...gemCfg, sinhDensity: 25 });
    const gem = runGemCnWithFallback(gemCfg, () => gemRaw);

    // Build adaptive mesh spacing curve ΔS vs spot S (showing clustering near strike K=100)
    const uniformGap = gemCfg.sMax / gemCfg.spaceSteps;
    const meshProfile: { spot: number; adaptiveGap: number; uniformGap: number }[] = [];
    for (let i = 1; i < gemRaw.grid.length; i++) {
      const sMid = 0.5 * (gemRaw.grid[i - 1]! + gemRaw.grid[i]!);
      if (sMid <= 220) {
        meshProfile.push({
          spot: Number(sMid.toFixed(1)),
          adaptiveGap: Number((gemRaw.grid[i]! - gemRaw.grid[i - 1]!).toFixed(3)),
          uniformGap: Number(uniformGap.toFixed(3)),
        });
      }
    }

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

    const priceComparison = [
      { method: "HBPI Call", price: Number(hbpi.result.price.toFixed(3)), fill: CHART_COLORS.primary },
      { method: "Heston FT", price: Number(hestonFt.price.toFixed(3)), fill: CHART_COLORS.muted },
      { method: "GEM-CN Put", price: Number(gem.result.price.toFixed(3)), fill: CHART_COLORS.secondary },
      { method: "CN Sinh", price: Number(cnSinh.price.toFixed(3)), fill: CHART_COLORS.accent },
      { method: "CN Unif", price: Number(cnUnif.price.toFixed(3)), fill: CHART_COLORS.warning },
    ];
    const residualBars = [
      { stage: "Initial TT", residual: Number(cheb.result.initialResidualLinf.toExponential(3)) },
      { stage: "After 4 Sweeps", residual: Number(cheb.result.finalResidualLinf.toExponential(3)) },
    ];

    return {
      hbpi,
      hestonFt,
      gem,
      cnUnif,
      cnSinh,
      mlmc,
      cheb,
      vib,
      wasmReady,
      variancePath,
      meshProfile,
      priceComparison,
      residualBars,
    };
  }, [hurst, eta, rho, wasmReady, expSteps, gemEtaExp, gemRelax]);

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
        <>
          <div className="grid grid-cols-2 lg:grid-cols-3 gap-3.5">
            <StatTile
              label="HBPI Heston Call"
              value={`$${experimentalSummary.hbpi.result.price.toFixed(3)}`}
              sublabel={<>{experimentalSummary.hbpi.backend.toUpperCase()} · min <MathTex tex="v_t" />: {experimentalSummary.hbpi.result.minVariance.toExponential(2)} · FT trunc: {(experimentalSummary.hestonFt.truncationRate * 100).toFixed(1)}%</>}
              icon={Waves}
              accent="primary"
            />
            <StatTile
              label="GEM-CN American Put"
              value={`$${experimentalSummary.gem.result.price.toFixed(3)}`}
              sublabel={`${experimentalSummary.gem.backend.toUpperCase()} · min gap: ${experimentalSummary.gem.result.minNodeGap.toFixed(3)} · ratio: ${experimentalSummary.gem.result.meshRatio.toFixed(1)}x`}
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
              sublabel={<>{experimentalSummary.cheb.backend.toUpperCase()} · <MathTex tex="L_\infty" /> res: {experimentalSummary.cheb.result.finalResidualLinf.toExponential(2)}</>}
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

          <GlassCard title="Interactive Algorithm Controls" icon={Sparkles}>
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
              <RangeControl
                label="HBPI Time Steps"
                value={expSteps}
                min={16}
                max={96}
                step={8}
                onChange={setExpSteps}
              />
              <RangeControl
                label={<>GEM-CN Monitor <MathTex tex="\eta\;(10^x)" /></>}
                value={gemEtaExp}
                min={-6}
                max={-2}
                step={0.5}
                format={(v) => `1e${v.toFixed(1)}`}
                onChange={setGemEtaExp}
              />
              <RangeControl
                label="GEM-CN Mesh Relaxation"
                value={gemRelax}
                min={0.05}
                max={0.6}
                step={0.05}
                format={(v) => v.toFixed(2)}
                onChange={setGemRelax}
              />
            </div>
          </GlassCard>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <GlassCard
              title="HBPI vs. Full-Truncation Variance Path"
              subtitle={<>Severe Feller violation (<MathTex tex="2\kappa\theta = 0.04 \ll \xi^2 = 1.0" />): HBPI stays strictly positive without clamping</>}
              icon={Waves}
              accent="primary"
            >
              <ChartFrame height={260}>
                <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={200}>
                  <ComposedChart data={experimentalSummary.variancePath} margin={{ top: 8, right: 12, left: 0, bottom: 8 }}>
                    <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} />
                    <XAxis dataKey="step" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                    <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                    <Tooltip content={<GlassTooltip labelPrefix="Step " />} />
                    <Area type="monotone" dataKey="hbpi" name="HBPI v_t" stroke={CHART_COLORS.primary} fill={CHART_COLORS.primary} fillOpacity={0.18} />
                    <Line type="monotone" dataKey="fullTrunc" name="Full-Trunc v_t" stroke={CHART_COLORS.warning} dot={false} strokeDasharray="4 4" />
                  </ComposedChart>
                </ResponsiveContainer>
              </ChartFrame>
            </GlassCard>

            <GlassCard
              title={<>GEM-CN Adaptive Mesh Spacing (<MathTex tex="\Delta S" />)</>}
              subtitle={<>Equidistributed nodes cluster tightly near strike <MathTex tex="K = 100" /> where Dollar-Gamma peaks</>}
              icon={Sigma}
              accent="secondary"
            >
              <ChartFrame height={260}>
                <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={200}>
                  <ComposedChart data={experimentalSummary.meshProfile} margin={{ top: 8, right: 12, left: 0, bottom: 8 }}>
                    <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} />
                    <XAxis dataKey="spot" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                    <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                    <Tooltip content={<GlassTooltip labelPrefix="S = " valueFormatter={(v) => `ΔS = ${v}`} />} />
                    <Area type="monotone" dataKey="adaptiveGap" name="GEM-CN ΔS" stroke={CHART_COLORS.secondary} fill={CHART_COLORS.secondary} fillOpacity={0.2} />
                    <Line type="monotone" dataKey="uniformGap" name="Uniform ΔS" stroke={CHART_COLORS.muted} dot={false} strokeDasharray="4 4" />
                  </ComposedChart>
                </ResponsiveContainer>
              </ChartFrame>
            </GlassCard>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <GlassCard
              title="Experimental vs. Baseline Pricing"
              subtitle="Live side-by-side option prices on identical parameters"
              icon={Sparkles}
              accent="accent"
            >
              <ChartFrame height={240}>
                <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={190}>
                  <BarChart data={experimentalSummary.priceComparison} margin={{ top: 8, right: 12, left: 0, bottom: 8 }}>
                    <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                    <XAxis dataKey="method" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                    <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                    <Tooltip content={<GlassTooltip valueFormatter={(v) => `$${v}`} />} />
                    <Bar dataKey="price" name="Price ($)" radius={[4, 4, 0, 0]}>
                      {experimentalSummary.priceComparison.map((entry, idx) => (
                        <Cell key={idx} fill={entry.fill} />
                      ))}
                    </Bar>
                  </BarChart>
                </ResponsiveContainer>
              </ChartFrame>
            </GlassCard>

            <GlassCard
              title="Chebyshev-TT 3D Defect Correction Residual"
              subtitle={<>Deterministic <MathTex tex="L_\infty" /> PDE residual before and after implicit correction sweeps</>}
              icon={Atom}
              accent="warning"
            >
              <ChartFrame height={240}>
                <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={190}>
                  <BarChart data={experimentalSummary.residualBars} margin={{ top: 8, right: 12, left: 0, bottom: 8 }}>
                    <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                    <XAxis dataKey="stage" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                    <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                    <Tooltip content={<GlassTooltip />} />
                    <Bar dataKey="residual" name="L∞ Residual" fill={CHART_COLORS.warning} radius={[4, 4, 0, 0]} />
                  </BarChart>
                </ResponsiveContainer>
              </ChartFrame>
            </GlassCard>
          </div>
        </>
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
              value={<MathTex tex="O(M \cdot N)" />}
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
                label={<>Adaptive Stress Hurst <MathTex tex="H(v_t)" /></>}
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
              label={<>Neural SDE Mean <MathTex tex="S_T" /></>}
              value={`$${neuralData.ensemble.discountedMean.toFixed(2)}`}
              sublabel={<>Discounted <MathTex tex="\mathbb{E}[e^{-rT} S_T] \approx \$100" /></>}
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
