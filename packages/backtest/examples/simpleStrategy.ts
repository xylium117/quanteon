/**
 * @quanteon/backtest - Example Strategy
 *
 * Simple moving average crossover strategy demonstrating the backtesting engine.
 */

import {
  Strategy,
  StrategyContext,
  Order,
  Side,
  OrderType,
  TimeInForce,
  MarketEvent,
  BacktestConfig,
} from "../src";
import {
  runBacktest,
  BacktestEngineBuilder,
  TransactionCostModelFactory,
} from "../src";

/**
 * Simple Moving Average Crossover Strategy
 */
export class SMACrossoverStrategy implements Strategy {
  public id = "sma-crossover";
  public name = "SMA Crossover";
  public parameters = {
    fastPeriod: 10,
    slowPeriod: 30,
    positionSize: 1000,
  };

  private prices: Map<string, number[]> = new Map();
  private position: Map<string, number> = new Map();
  private initialized = false;

  async initialize(context: StrategyContext): Promise<void> {
    console.log(`[${this.name}] Initialized with params:`, this.parameters);
    this.initialized = true;
  }

  async onData(event: MarketEvent, context: StrategyContext): Promise<void> {
    if (!this.initialized) return;

    const symbol = event.symbol;
    if (!event.price) return;

    // Track prices
    const priceHistory = this.prices.get(symbol) ?? [];
    priceHistory.push(event.price);
    this.prices.set(symbol, priceHistory);

    // Need enough data for slow MA
    if (priceHistory.length < this.parameters.slowPeriod) return;

    // Calculate MAs
    const fastMA = this.calculateMA(priceHistory, this.parameters.fastPeriod);
    const slowMA = this.calculateMA(priceHistory, this.parameters.slowPeriod);
    const prevFastMA = this.calculateMA(
      priceHistory.slice(0, -1),
      this.parameters.fastPeriod,
    );
    const prevSlowMA = this.calculateMA(
      priceHistory.slice(0, -1),
      this.parameters.slowPeriod,
    );

    // Check for crossover
    const currentPosition = this.position.get(symbol) ?? 0;
    const portfolio = context.getPosition(symbol);
    const currentQty = portfolio?.quantity ?? 0;

    // Golden cross: fast crosses above slow
    if (prevFastMA <= prevSlowMA && fastMA > slowMA && currentQty <= 0) {
      // Buy signal
      const order: Order = {
        id: `${this.id}-${symbol}-${Date.now()}`,
        symbol,
        side: Side.Buy,
        quantity: this.parameters.positionSize,
        orderType: { type: "Market" },
        timeInForce: TimeInForce.Day,
        status: "New",
        createdAt: event.timestamp,
        updatedAt: event.timestamp,
        strategyId: this.id,
      };
      context.placeOrder(order);
      this.position.set(symbol, this.parameters.positionSize);
      context.log(
        `BUY ${symbol} @ ${event.price} (Fast MA: ${fastMA.toFixed(2)}, Slow MA: ${slowMA.toFixed(2)})`,
      );
    }
    // Death cross: fast crosses below slow
    else if (prevFastMA >= prevSlowMA && fastMA < slowMA && currentQty >= 0) {
      // Sell signal
      const order: Order = {
        id: `${this.id}-${symbol}-${Date.now()}`,
        symbol,
        side: Side.Sell,
        quantity: this.parameters.positionSize + Math.abs(currentQty),
        orderType: { type: "Market" },
        timeInForce: TimeInForce.Day,
        status: "New",
        createdAt: event.timestamp,
        updatedAt: event.timestamp,
        strategyId: this.id,
      };
      context.placeOrder(order);
      this.position.set(symbol, -this.parameters.positionSize);
      context.log(
        `SELL ${symbol} @ ${event.price} (Fast MA: ${fastMA.toFixed(2)}, Slow MA: ${slowMA.toFixed(2)})`,
      );
    }
  }

  async onFill(fill: any, context: StrategyContext): Promise<void> {
    context.log(
      `FILL: ${fill.symbol} ${fill.side} ${fill.quantity} @ ${fill.price}`,
    );
  }

  async finalize(context: StrategyContext): Promise<void> {
    console.log(
      `[${this.name}] Finalized. Final equity: $${context.getEquity().toFixed(2)}`,
    );
  }

  private calculateMA(prices: number[], period: number): number {
    if (prices.length < period) return 0;
    const slice = prices.slice(-period);
    return slice.reduce((a, b) => a + b, 0) / period;
  }
}

/**
 * Run example backtest
 */
export async function runExample(): Promise<void> {
  const config: BacktestConfig = {
    id: "example-backtest",
    name: "SMA Crossover Example",
    symbols: ["AAPL", "MSFT", "GOOGL"],
    startDate: new Date("2023-01-01"),
    endDate: new Date("2023-12-31"),
    initialCapital: 100000,
    frequency: "daily",
    maxEvents: 100000,
  };

  const strategy = new SMACrossoverStrategy();

  console.log("Starting backtest...");
  const result = await runBacktest(strategy, config, {
    verbose: true,
    onProgress: (progress, message) => {
      console.log(`Progress: ${progress}% - ${message}`);
    },
  });

  console.log("\n=== BACKTEST RESULTS ===");
  console.log(
    `Total Return: ${(result.metrics.totalReturn * 100).toFixed(2)}%`,
  );
  console.log(
    `Annualized Return: ${(result.metrics.annualizedReturn * 100).toFixed(2)}%`,
  );
  console.log(`Sharpe Ratio: ${result.metrics.sharpeRatio.toFixed(2)}`);
  console.log(`Sortino Ratio: ${result.metrics.sortinoRatio.toFixed(2)}`);
  console.log(
    `Max Drawdown: ${(result.metrics.maxDrawdown * 100).toFixed(2)}%`,
  );
  console.log(`Calmar Ratio: ${result.metrics.calmarRatio.toFixed(2)}`);
  console.log(`Volatility: ${(result.metrics.volatility * 100).toFixed(2)}%`);
  console.log(`Win Rate: ${(result.metrics.winRate * 100).toFixed(2)}%`);
  console.log(`Profit Factor: ${result.metrics.profitFactor.toFixed(2)}`);
  console.log(`Total Trades: ${result.metrics.totalTrades}`);
  console.log(`Winning Trades: ${result.metrics.winningTrades}`);
  console.log(`Losing Trades: ${result.metrics.losingTrades}`);
  console.log(`Avg Win: $${result.metrics.avgWin.toFixed(2)}`);
  console.log(`Avg Loss: $${result.metrics.avgLoss.toFixed(2)}`);
  console.log(`Turnover: ${result.metrics.turnover.toFixed(2)}x`);
  console.log(`Duration: ${result.duration}ms`);

  // Print equity curve summary
  console.log("\n=== EQUITY CURVE (last 10) ===");
  result.equityCurve.slice(-10).forEach((point) => {
    console.log(
      `${point.timestamp.toISOString().split("T")[0]}: $${point.equity.toFixed(2)} (DD: ${(point.drawdown * 100).toFixed(2)}%)`,
    );
  });
}

// Run if executed directly
if (require.main === module) {
  runExample().catch(console.error);
}
