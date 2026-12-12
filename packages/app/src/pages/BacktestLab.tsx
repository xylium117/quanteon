import React, { useMemo, useState } from "react";
import {
  ResponsiveContainer,
  AreaChart,
  Area,
  ComposedChart,
  Bar,
  Line,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
} from "recharts";
import {
  Activity,
  Gauge,
  Layers,
  Play,
  Sliders,
  TrendingUp,
} from "lucide-react";
import {
  AlmgrenChrissModel,
  OrderBook,
  Side,
  BacktestId,
  createLimitOrder,
} from "@quanteon/backtest";
import {
  GlassCard,
  StatTile,
  RangeControl,
  NeonButton,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

export const BacktestLabPage: React.FC = () => {
  // Almgren-Chriss Optimal Execution params
  const [totalShares, setTotalShares] = useState(50000);
  const [riskAversion, setRiskAversion] = useState(0.000004);
  const [volatility, setVolatility] = useState(0.025);
  const [numPeriods, setNumPeriods] = useState(20);

  // Strategy simulation params
  const [fastWindow, setFastWindow] = useState(8);
  const [slowWindow, setSlowWindow] = useState(24);
  const [commissionBps, setCommissionBps] = useState(5);
  const [seed, setSeed] = useState(101);

  // 1. Live Almgren-Chriss trajectory from @quanteon/backtest
  const acSchedule = useMemo(() => {
    const model = new AlmgrenChrissModel({
      permanentImpact: 2.5e-7,
      temporaryImpact: 2.5e-6,
      riskAversion,
      timeHorizon: 1.0,
      numPeriods,
      initialHoldings: totalShares,
      volatility,
      dailyVolume: 1_000_000,
    });
    return model.computeOptimalTrajectory();
  }, [totalShares, riskAversion, volatility, numPeriods]);

  const trajectoryChartData = useMemo(() => {
    let rem = totalShares;
    return acSchedule.tradeSizes.map((qty, idx) => {
      rem = Math.max(0, rem - qty);
      return {
        slice: `T+${idx + 1}`,
        tradeSize: Math.round(qty),
        remaining: Math.round(rem),
      };
    });
  }, [acSchedule, totalShares]);

  // 2. Live L2 OrderBook snapshot from @quanteon/backtest
  const orderBookDepth = useMemo(() => {
    const book = new OrderBook("AAPL");
    const mid = 192.5;
    for (let i = 1; i <= 8; i++) {
      book.addOrder(
        createLimitOrder(
          BacktestId.new(),
          "AAPL",
          Side.Buy,
          120 + i * 45,
          Number((mid - i * 0.05).toFixed(2)),
        ),
      );
      book.addOrder(
        createLimitOrder(
          BacktestId.new(),
          "AAPL",
          Side.Sell,
          110 + i * 40,
          Number((mid + i * 0.05).toFixed(2)),
        ),
      );
    }
    const snap = book.getSnapshot(8);
    const bids = [...snap.bids].reverse().map((lvl) => ({
      price: lvl.price.toFixed(2),
      bidQty: lvl.totalQuantity,
      askQty: 0,
    }));
    const asks = snap.asks.map((lvl) => ({
      price: lvl.price.toFixed(2),
      bidQty: 0,
      askQty: lvl.totalQuantity,
    }));
    const bestBid = snap.bids[0]?.price ?? mid - 0.05;
    const bestAsk = snap.asks[0]?.price ?? mid + 0.05;
    return { rows: [...bids, ...asks], spread: bestAsk - bestBid };
  }, []);

  // 3. Event-driven Momentum / MA Crossover Equity Backtest
  const simResult = useMemo(() => {
    let s = seed >>> 0;
    const rand = () => {
      let t = (s += 0x6d2b79f5);
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    const gauss = () =>
      Math.sqrt(-2 * Math.log(Math.max(1e-9, rand()))) *
      Math.cos(2 * Math.PI * rand());

    const n = 220;
    const prices: number[] = [100];
    for (let i = 1; i < n; i++) {
      const drift = i > 80 && i < 150 ? 0.0012 : 0.0003;
      prices.push(prices[i - 1]! * Math.exp(drift + 0.015 * gauss()));
    }

    let cash = 100_000;
    let pos = 0;
    let trades = 0;
    let peak = 100_000;
    let maxDD = 0;
    const curve: { day: number; equity: number; buyHold: number; drawdown: number }[] = [];

    for (let i = 0; i < n; i++) {
      const p = prices[i]!;
      if (i >= slowWindow) {
        const fast =
          prices.slice(i - fastWindow, i).reduce((a, b) => a + b, 0) / fastWindow;
        const slow =
          prices.slice(i - slowWindow, i).reduce((a, b) => a + b, 0) / slowWindow;

        if (fast > slow && pos === 0) {
          const qty = Math.floor((cash * 0.98) / p);
          const cost = qty * p * (1 + commissionBps / 10_000);
          if (qty > 0 && cost <= cash) {
            cash -= cost;
            pos = qty;
            trades++;
          }
        } else if (fast < slow && pos > 0) {
          cash += pos * p * (1 - commissionBps / 10_000);
          pos = 0;
          trades++;
        }
      }
      const eq = cash + pos * p;
      peak = Math.max(peak, eq);
      const dd = ((eq - peak) / peak) * 100;
      maxDD = Math.min(maxDD, dd);
      curve.push({
        day: i + 1,
        equity: Number(eq.toFixed(2)),
        buyHold: Number(((100_000 / prices[0]!) * p).toFixed(2)),
        drawdown: Number(dd.toFixed(2)),
      });
    }

    const finalEquity = curve[curve.length - 1]?.equity ?? 100_000;
    const totalReturnPct = ((finalEquity - 100_000) / 100_000) * 100;
    return { curve, finalEquity, totalReturnPct, maxDD, trades };
  }, [fastWindow, slowWindow, commissionBps, seed]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Event-Driven Backtest & Execution Lab
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Powered by <code className="text-[var(--q-primary)]">@quanteon/backtest</code> —
            Almgren-Chriss optimal execution, L2 OrderBook depth, and strategy replay.
          </p>
        </div>
        <NeonButton onClick={() => setSeed((s) => s + 13)}>
          <Play className="h-3.5 w-3.5" />
          Replay Market Tape
        </NeonButton>
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile
          label="Final Strategy Equity"
          value={`$${simResult.finalEquity.toLocaleString(undefined, { maximumFractionDigits: 0 })}`}
          sublabel={`Return: ${simResult.totalReturnPct >= 0 ? "+" : ""}${simResult.totalReturnPct.toFixed(2)}%`}
          icon={TrendingUp}
          accent={simResult.totalReturnPct >= 0 ? "secondary" : "danger"}
        />
        <StatTile
          label="Max Drawdown"
          value={`${simResult.maxDD.toFixed(2)}%`}
          sublabel={`${simResult.trades} executed fills`}
          icon={Activity}
          accent="warning"
        />
        <StatTile
          label="AC Expected Cost"
          value={`$${acSchedule.expectedCost.toLocaleString(undefined, { maximumFractionDigits: 0 })}`}
          sublabel={`${acSchedule.tradeSizes.length} optimal slices`}
          icon={Gauge}
          accent="primary"
        />
        <StatTile
          label="L2 Book Spread"
          value={`$${orderBookDepth.spread.toFixed(2)}`}
          sublabel="16 active price levels (8x8)"
          icon={Layers}
          accent="accent"
        />
      </div>

      {/* Strategy + Execution Controls */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <GlassCard
          title="Strategy Replay Parameters"
          subtitle="Dual Moving Average event-driven crossover with transaction cost slippage"
          icon={Sliders}
        >
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
            <RangeControl
              label="Fast MA"
              value={fastWindow}
              min={3}
              max={20}
              step={1}
              format={(v) => `${v}d`}
              onChange={(v) => setFastWindow(Math.min(v, slowWindow - 2))}
            />
            <RangeControl
              label="Slow MA"
              value={slowWindow}
              min={12}
              max={60}
              step={2}
              format={(v) => `${v}d`}
              onChange={(v) => setSlowWindow(Math.max(v, fastWindow + 2))}
            />
            <RangeControl
              label="Commission"
              value={commissionBps}
              min={0}
              max={30}
              step={1}
              format={(v) => `${v} bps`}
              onChange={setCommissionBps}
            />
          </div>
        </GlassCard>

        <GlassCard
          title="Almgren-Chriss Optimal Execution"
          subtitle="Balance temporary/permanent market impact vs volatility timing risk"
          icon={Gauge}
          accent="accent"
        >
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
            <RangeControl
              label="Order Shares"
              value={totalShares}
              min={10000}
              max={200000}
              step={10000}
              format={(v) => `${(v / 1000).toFixed(0)}k`}
              onChange={setTotalShares}
            />
            <RangeControl
              label="Risk Aversion"
              value={riskAversion * 1e6}
              min={0.5}
              max={20}
              step={0.5}
              format={(v) => `${v.toFixed(1)}e-6`}
              onChange={(v) => setRiskAversion(v * 1e-6)}
            />
            <RangeControl
              label="Daily Vol (σ)"
              value={volatility * 100}
              min={0.5}
              max={6}
              step={0.25}
              format={(v) => `${v.toFixed(2)}%`}
              onChange={(v) => setVolatility(v / 100)}
            />
          </div>
        </GlassCard>
      </div>

      {/* Strategy Equity Curve */}
      <GlassCard
        title="Strategy Equity Curve vs Buy & Hold Benchmark"
        subtitle="Capital trajectory across 220 simulated trading sessions"
        icon={TrendingUp}
        accent="secondary"
      >
        <ChartFrame height={300}>
          <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
            <AreaChart data={simResult.curve} margin={{ top: 10, right: 16, left: 10, bottom: 10 }}>
              <defs>
                <linearGradient id="btEqGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="var(--q-primary)" stopOpacity={0.4} />
                  <stop offset="95%" stopColor="var(--q-primary)" stopOpacity={0} />
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
              <XAxis dataKey="day" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
              <YAxis
                tick={{ fill: CHART_COLORS.muted, fontSize: 11 }}
                tickFormatter={(v) => `$${(v / 1000).toFixed(0)}k`}
                domain={["auto", "auto"]}
              />
              <Tooltip
                content={
                  <GlassTooltip
                    labelPrefix="Day "
                    valueFormatter={(v) => `$${v.toLocaleString(undefined, { maximumFractionDigits: 0 })}`}
                  />
                }
              />
              <Area
                type="monotone"
                dataKey="equity"
                name="Strategy Equity"
                stroke={CHART_COLORS.primary}
                strokeWidth={2.3}
                fill="url(#btEqGrad)"
              />
              <Line
                type="monotone"
                dataKey="buyHold"
                name="Buy & Hold"
                stroke={CHART_COLORS.muted}
                strokeDasharray="5 4"
                strokeWidth={1.6}
                dot={false}
              />
            </AreaChart>
          </ResponsiveContainer>
        </ChartFrame>
      </GlassCard>

      {/* Bottom Row: Almgren-Chriss & L2 Book */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-5">
        <GlassCard
          title="Almgren-Chriss Liquidation Trajectory"
          subtitle="Optimal per-slice execution volume (bars) and remaining inventory (line)"
          icon={Gauge}
          accent="primary"
        >
          <ChartFrame height={290}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <ComposedChart data={trajectoryChartData} margin={{ top: 10, right: 16, left: 10, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="slice" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                <YAxis yAxisId="left" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                <YAxis yAxisId="right" orientation="right" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                <Tooltip content={<GlassTooltip valueFormatter={(v) => v.toLocaleString()} />} />
                <Bar yAxisId="left" dataKey="tradeSize" name="Slice Shares" fill={CHART_COLORS.primary} radius={[4, 4, 0, 0]} />
                <Line
                  yAxisId="right"
                  type="monotone"
                  dataKey="remaining"
                  name="Remaining Inventory"
                  stroke={CHART_COLORS.accent}
                  strokeWidth={2.2}
                  dot={false}
                />
              </ComposedChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>

        <GlassCard
          title="L2 Order Book Liquidity Depth (AAPL)"
          subtitle="Live bid/ask resting volume reconstructed via @quanteon/backtest OrderBook"
          icon={Layers}
          accent="secondary"
        >
          <ChartFrame height={290}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <ComposedChart data={orderBookDepth.rows} margin={{ top: 10, right: 16, left: 0, bottom: 18 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="price" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} angle={-30} textAnchor="end" />
                <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                <Tooltip content={<GlassTooltip labelPrefix="$" valueFormatter={(v) => `${v} sh`} />} />
                <Bar dataKey="bidQty" name="Bid Depth" fill={CHART_COLORS.secondary} radius={[4, 4, 0, 0]} />
                <Bar dataKey="askQty" name="Ask Depth" fill={CHART_COLORS.danger} radius={[4, 4, 0, 0]} />
              </ComposedChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      </div>
    </div>
  );
};
