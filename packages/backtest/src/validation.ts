/**
 * @quanteon/backtest - Validation
 *
 * Walk-forward validation, purged K-fold cross-validation, and combinatorial purged CV.
 */

import { BacktestConfig, BacktestResult, Strategy } from "./types";
import {
  BacktestEngine,
  BacktestEngineBuilder,
  runBacktest,
} from "./backtestEngine";

/** Walk-forward window configuration */
export interface WalkForwardConfig {
  /** Training window size (in periods) */
  trainWindow: number;
  /** Test window size (in periods) */
  testWindow: number;
  /** Step size (in periods) */
  stepSize: number;
  /** Number of periods to purge between train and test */
  purgePeriods: number;
  /** Anchor type: 'rolling' or 'expanding' */
  anchor: "rolling" | "expanding";
  /** Minimum training periods required */
  minTrainPeriods: number;
}

/** Default walk-forward config */
export const DEFAULT_WALK_FORWARD_CONFIG: WalkForwardConfig = {
  trainWindow: 252, // ~1 year
  testWindow: 63, // ~1 quarter
  stepSize: 21, // ~1 month
  purgePeriods: 5, // ~1 week
  anchor: "rolling",
  minTrainPeriods: 126, // ~6 months
};

/** Walk-forward result for a single window */
export interface WalkForwardWindowResult {
  windowIndex: number;
  trainStart: Date;
  trainEnd: Date;
  testStart: Date;
  testEnd: Date;
  trainResult: BacktestResult;
  testResult: BacktestResult;
  params: Record<string, unknown>;
}

/** Aggregated walk-forward results */
export interface WalkForwardResult {
  windows: WalkForwardWindowResult[];
  aggregatedMetrics: {
    avgTestReturn: number;
    avgTestSharpe: number;
    avgTestMaxDrawdown: number;
    hitRate: number;
    paramsStability: number;
  };
  bestParams: Record<string, unknown>;
  config: WalkForwardConfig;
}

/** Purged K-fold configuration */
export interface PurgedKFoldConfig {
  /** Number of folds */
  nFolds: number;
  /** Purge gap between train and test (in periods) */
  purgeGap: number;
  /** Embargo period after test (in periods) */
  embargoPeriods: number;
  /** Whether to shuffle folds */
  shuffle: boolean;
  /** Random seed */
  seed?: number;
}

/** Default purged K-fold config */
export const DEFAULT_PURGED_KFOLD_CONFIG: PurgedKFoldConfig = {
  nFolds: 5,
  purgeGap: 10,
  embargoPeriods: 5,
  shuffle: false,
};

/** Single fold result */
export interface FoldResult {
  foldIndex: number;
  trainIndices: number[];
  testIndices: number[];
  trainResult: BacktestResult;
  testResult: BacktestResult;
}

/** Purged K-fold result */
export interface PurgedKFoldResult {
  folds: FoldResult[];
  aggregatedMetrics: {
    avgTestReturn: number;
    avgTestSharpe: number;
    avgTestMaxDrawdown: number;
    returnStd: number;
    sharpeStd: number;
  };
  config: PurgedKFoldConfig;
}

/** Combinatorial purged CV configuration */
export interface CombinatorialPurgedCVConfig {
  /** Number of folds */
  nFolds: number;
  /** Number of test folds per combination */
  nTestFolds: number;
  /** Purge gap */
  purgeGap: number;
  /** Embargo period */
  embargoPeriods: number;
}

/** Default combinatorial purged CV config */
export const DEFAULT_COMBINATORIAL_PURGED_CV_CONFIG: CombinatorialPurgedCVConfig =
  {
    nFolds: 10,
    nTestFolds: 2,
    purgeGap: 5,
    embargoPeriods: 2,
  };

/** Combinatorial purged CV result */
export interface CombinatorialPurgedCVResult {
  combinations: Array<{
    testFolds: number[];
    trainFolds: number[];
    testResult: BacktestResult;
    trainResult: BacktestResult;
  }>;
  aggregatedMetrics: {
    avgTestReturn: number;
    avgTestSharpe: number;
    avgTestMaxDrawdown: number;
    returnStd: number;
    sharpeStd: number;
    probProfit: number;
    probSharpePositive: number;
  };
  config: CombinatorialPurgedCVConfig;
}

/**
 * Walk-Forward Validation Engine
 */
export class WalkForwardValidator {
  private config: WalkForwardConfig;
  private baseConfig: BacktestConfig;
  private strategyFactory: () => Strategy;
  private engineOptions: Parameters<typeof runBacktest>[2];

  constructor(
    baseConfig: BacktestConfig,
    strategyFactory: () => Strategy,
    config: Partial<WalkForwardConfig> = {},
    engineOptions: Parameters<typeof runBacktest>[2] = {},
  ) {
    this.baseConfig = baseConfig;
    this.strategyFactory = strategyFactory;
    this.config = { ...DEFAULT_WALK_FORWARD_CONFIG, ...config };
    this.engineOptions = engineOptions;
  }

  /** Run walk-forward validation */
  async run(): Promise<WalkForwardResult> {
    const windows: WalkForwardWindowResult[] = [];
    const totalPeriods = this.calculateTotalPeriods();
    let windowIndex = 0;

    let trainStart = this.baseConfig.startDate;
    let trainEnd = this.addPeriods(trainStart, this.config.trainWindow);

    while (trainEnd < this.baseConfig.endDate) {
      // Test period starts after purge gap
      const testStart = this.addPeriods(trainEnd, this.config.purgePeriods);
      const testEnd = this.addPeriods(testStart, this.config.testWindow);

      if (testEnd > this.baseConfig.endDate) break;

      // Ensure minimum training periods
      const actualTrainPeriods = this.periodsBetween(trainStart, trainEnd);
      if (actualTrainPeriods < this.config.minTrainPeriods) {
        trainEnd = this.addPeriods(trainEnd, this.config.stepSize);
        continue;
      }

      // Create window configs
      const trainConfig: BacktestConfig = {
        ...this.baseConfig,
        startDate: trainStart,
        endDate: trainEnd,
      };

      const testConfig: BacktestConfig = {
        ...this.baseConfig,
        startDate: testStart,
        endDate: testEnd,
      };

      // Run train backtest (for parameter optimization)
      const trainStrategy = this.strategyFactory();
      const trainResult = await runBacktest(
        trainStrategy,
        trainConfig,
        this.engineOptions,
      );

      // Run test backtest with same strategy
      const testStrategy = this.strategyFactory();
      const testResult = await runBacktest(
        testStrategy,
        testConfig,
        this.engineOptions,
      );

      // Extract parameters (simplified - would use actual param extraction)
      const params = this.extractParams(trainResult);

      windows.push({
        windowIndex,
        trainStart,
        trainEnd,
        testStart,
        testEnd,
        trainResult,
        testResult,
        params,
      });

      windowIndex++;

      // Move window
      if (this.config.anchor === "rolling") {
        trainStart = this.addPeriods(trainStart, this.config.stepSize);
        trainEnd = this.addPeriods(trainEnd, this.config.stepSize);
      } else {
        // Expanding window - only move end
        trainEnd = this.addPeriods(trainEnd, this.config.stepSize);
      }
    }

    // Aggregate results
    const aggregatedMetrics = this.aggregateMetrics(windows);
    const bestParams = this.findBestParams(windows);

    return {
      windows,
      aggregatedMetrics,
      bestParams,
      config: this.config,
    };
  }

  /** Calculate total periods in backtest */
  private calculateTotalPeriods(): number {
    return this.periodsBetween(
      this.baseConfig.startDate,
      this.baseConfig.endDate,
    );
  }

  /** Add periods to date */
  private addPeriods(date: Date, periods: number): Date {
    const freq = this.baseConfig.frequency ?? this.baseConfig.dataFrequency;
    const msPerPeriod = this.getMsPerPeriod(freq);
    return new Date(date.getTime() + periods * msPerPeriod);
  }

  /** Get milliseconds per period */
  private getMsPerPeriod(frequency: string): number {
    switch (frequency.toLowerCase()) {
      case "tick":
        return 1000; // 1 second
      case "second":
        return 1000;
      case "minute":
        return 60 * 1000;
      case "hour":
        return 60 * 60 * 1000;
      case "daily":
        return 24 * 60 * 60 * 1000;
      case "weekly":
        return 7 * 24 * 60 * 60 * 1000;
      case "monthly":
        return 30 * 24 * 60 * 60 * 1000;
      default:
        return 60 * 1000;
    }
  }

  /** Calculate periods between dates */
  private periodsBetween(start: Date, end: Date): number {
    const msPerPeriod = this.getMsPerPeriod(
      this.baseConfig.frequency ?? this.baseConfig.dataFrequency,
    );
    return Math.floor((end.getTime() - start.getTime()) / msPerPeriod);
  }

  /** Aggregate metrics across windows */
  private aggregateMetrics(
    windows: WalkForwardWindowResult[],
  ): WalkForwardResult["aggregatedMetrics"] {
    if (windows.length === 0) {
      return {
        avgTestReturn: 0,
        avgTestSharpe: 0,
        avgTestMaxDrawdown: 0,
        hitRate: 0,
        paramsStability: 0,
      };
    }

    const testReturns = windows.map((w) => w.testResult.metrics.totalReturn);
    const testSharpes = windows.map((w) => w.testResult.metrics.sharpeRatio);
    const testDrawdowns = windows.map((w) => w.testResult.metrics.maxDrawdown);

    const avgTestReturn =
      testReturns.reduce((a, b) => a + b, 0) / testReturns.length;
    const avgTestSharpe =
      testSharpes.reduce((a, b) => a + b, 0) / testSharpes.length;
    const avgTestMaxDrawdown =
      testDrawdowns.reduce((a, b) => a + b, 0) / testDrawdowns.length;
    const hitRate =
      testReturns.filter((r) => r > 0).length / testReturns.length;

    // Parameter stability (simplified)
    const paramsStability = this.calculateParamStability(windows);

    return {
      avgTestReturn,
      avgTestSharpe,
      avgTestMaxDrawdown,
      hitRate,
      paramsStability,
    };
  }

  /** Calculate parameter stability */
  private calculateParamStability(windows: WalkForwardWindowResult[]): number {
    // Simplified: check if best params are consistent
    return windows.length > 0 ? 1 : 0;
  }

  /** Find best parameters */
  private findBestParams(
    windows: WalkForwardWindowResult[],
  ): Record<string, unknown> {
    if (windows.length === 0) return {};

    // Use parameters from window with best test Sharpe
    const bestWindow = windows.reduce((best, current) =>
      current.testResult.metrics.sharpeRatio >
      best.testResult.metrics.sharpeRatio
        ? current
        : best,
    );

    return bestWindow.params;
  }

  /** Extract parameters from result */
  private extractParams(result: BacktestResult): Record<string, unknown> {
    // Would extract actual strategy parameters
    return {};
  }
}

/**
 * Purged K-Fold Cross-Validation
 */
export class PurgedKFoldValidator {
  private config: PurgedKFoldConfig;
  private baseConfig: BacktestConfig;
  private strategyFactory: () => Strategy;
  private engineOptions: Parameters<typeof runBacktest>[2];
  private eventDates: Date[];

  constructor(
    baseConfig: BacktestConfig,
    strategyFactory: () => Strategy,
    eventDates: Date[],
    config: Partial<PurgedKFoldConfig> = {},
    engineOptions: Parameters<typeof runBacktest>[2] = {},
  ) {
    this.baseConfig = baseConfig;
    this.strategyFactory = strategyFactory;
    this.eventDates = eventDates;
    this.config = { ...DEFAULT_PURGED_KFOLD_CONFIG, ...config };
    this.engineOptions = engineOptions;
  }

  /** Run purged K-fold validation */
  async run(): Promise<PurgedKFoldResult> {
    const n = this.eventDates.length;
    const foldSize = Math.floor(n / this.config.nFolds);
    const folds: FoldResult[] = [];

    // Create indices
    const indices = Array.from({ length: n }, (_, i) => i);

    // Shuffle if requested
    if (this.config.shuffle && this.config.seed !== undefined) {
      this.shuffleIndices(indices, this.config.seed);
    }

    for (let fold = 0; fold < this.config.nFolds; fold++) {
      const testStart = fold * foldSize;
      const testEnd =
        fold === this.config.nFolds - 1 ? n : (fold + 1) * foldSize;

      // Apply purge gap
      const purgeStart = Math.max(0, testStart - this.config.purgeGap);
      const purgeEnd = Math.min(n, testEnd + this.config.embargoPeriods);

      // Train indices: all except purged test region
      const trainIndices = indices.filter(
        (i) => i < purgeStart || i >= purgeEnd,
      );
      const testIndices = indices.slice(testStart, testEnd);

      if (trainIndices.length === 0 || testIndices.length === 0) continue;

      // Evaluate ALL non-purged training bars (both before and after the test fold)
      // while strictly excluding the purged/embargoed test interval (D29).
      const before = trainIndices.filter((i) => i < testStart);
      const after = trainIndices.filter((i) => i >= testEnd);
      const sortedTrain = [...trainIndices].sort((a, b) => a - b);
      if (sortedTrain.length === 0) continue;

      const trainStartDate = this.eventDates[sortedTrain[0]!];
      const trainEndDate = this.eventDates[sortedTrain[sortedTrain.length - 1]!];
      const testStartDate = this.eventDates[testIndices[0]!];
      const testEndDate = this.eventDates[testIndices[testIndices.length - 1]!];
      const purgeStartDate = this.eventDates[purgeStart] ?? testStartDate;
      const purgeEndDate =
        this.eventDates[Math.min(n - 1, Math.max(testEnd - 1, purgeEnd - 1))] ??
        testEndDate;

      if (!trainStartDate || !trainEndDate || !testStartDate || !testEndDate) {
        continue;
      }

      const excludedIntervals =
        before.length > 0 && after.length > 0 && purgeStartDate && purgeEndDate
          ? [{ startDate: purgeStartDate, endDate: purgeEndDate }]
          : undefined;

      // Create configs
      const trainConfig: BacktestConfig = {
        ...this.baseConfig,
        startDate: trainStartDate,
        endDate: trainEndDate,
        ...(excludedIntervals ? { excludedIntervals } : {}),
      };

      const testConfig: BacktestConfig = {
        ...this.baseConfig,
        startDate: testStartDate,
        endDate: testEndDate,
      };

      // Run backtests
      const trainStrategy = this.strategyFactory();
      const trainResult = await runBacktest(
        trainStrategy,
        trainConfig,
        this.engineOptions,
      );

      const testStrategy = this.strategyFactory();
      const testResult = await runBacktest(
        testStrategy,
        testConfig,
        this.engineOptions,
      );

      folds.push({
        foldIndex: fold,
        trainIndices,
        testIndices,
        trainResult,
        testResult,
      });
    }

    // Aggregate
    const testReturns = folds.map((f) => f.testResult.metrics.totalReturn);
    const testSharpes = folds.map((f) => f.testResult.metrics.sharpeRatio);
    const testDrawdowns = folds.map((f) => f.testResult.metrics.maxDrawdown);

    return {
      folds,
      aggregatedMetrics: {
        avgTestReturn:
          testReturns.reduce((a, b) => a + b, 0) / testReturns.length,
        avgTestSharpe:
          testSharpes.reduce((a, b) => a + b, 0) / testSharpes.length,
        avgTestMaxDrawdown:
          testDrawdowns.reduce((a, b) => a + b, 0) / testDrawdowns.length,
        returnStd: this.std(testReturns),
        sharpeStd: this.std(testSharpes),
      },
      config: this.config,
    };
  }

  /** Shuffle indices with seed */
  private shuffleIndices(indices: number[], seed: number): void {
    let state = seed;
    for (let i = indices.length - 1; i > 0; i--) {
      state = (state * 1664525 + 1013904223) % 4294967296;
      const j = Math.floor((state / 4294967296) * (i + 1));
      const temp = indices[i]!;
      indices[i] = indices[j]!;
      indices[j] = temp;
    }
  }

  /** Calculate standard deviation */
  private std(values: number[]): number {
    if (values.length < 2) return 0;
    const mean = values.reduce((a, b) => a + b, 0) / values.length;
    const variance =
      values.reduce((a, b) => a + (b - mean) ** 2, 0) / (values.length - 1);
    return Math.sqrt(variance);
  }
}

/**
 * Combinatorial Purged Cross-Validation
 * Based on Marcos López de Prado's "Advances in Financial Machine Learning"
 */
export class CombinatorialPurgedCV {
  private config: CombinatorialPurgedCVConfig;
  private baseConfig: BacktestConfig;
  private strategyFactory: () => Strategy;
  private engineOptions: Parameters<typeof runBacktest>[2];
  private eventDates: Date[];

  constructor(
    baseConfig: BacktestConfig,
    strategyFactory: () => Strategy,
    eventDates: Date[],
    config: Partial<CombinatorialPurgedCVConfig> = {},
    engineOptions: Parameters<typeof runBacktest>[2] = {},
  ) {
    this.baseConfig = baseConfig;
    this.strategyFactory = strategyFactory;
    this.eventDates = eventDates;
    this.config = { ...DEFAULT_COMBINATORIAL_PURGED_CV_CONFIG, ...config };
    this.engineOptions = engineOptions;
  }

  /** Run combinatorial purged CV */
  async run(): Promise<CombinatorialPurgedCVResult> {
    const nFolds = this.config.nFolds;
    const nTestFolds = this.config.nTestFolds;
    const combinations = this.getCombinations(nFolds, nTestFolds);

    const results: CombinatorialPurgedCVResult["combinations"] = [];

    // Split event dates into folds
    const foldSize = Math.floor(this.eventDates.length / nFolds);
    const foldDates: Date[][] = [];

    for (let i = 0; i < nFolds; i++) {
      const start = i * foldSize;
      const end =
        i === nFolds - 1 ? this.eventDates.length : (i + 1) * foldSize;
      foldDates.push(this.eventDates.slice(start, end));
    }

    for (const testFoldIndices of combinations) {
      const trainFoldIndices = Array.from(
        { length: nFolds },
        (_, i) => i,
      ).filter((i) => !testFoldIndices.includes(i));

      // Collect dates
      const testDates = testFoldIndices.flatMap((i) => foldDates[i] ?? []);
      const trainDates = trainFoldIndices.flatMap((i) => foldDates[i] ?? []);

      // Apply purging and embargo
      const { purgedTrainDates, purgedTestDates } = this.applyPurgeEmbargo(
        trainDates,
        testDates,
      );

      if (purgedTrainDates.length === 0 || purgedTestDates.length === 0)
        continue;

      // Evaluate ALL non-purged training dates while strictly excluding testDates (D29).
      const sortedTrainDates = [...purgedTrainDates].sort(
        (a, b) => a.getTime() - b.getTime(),
      );
      const sortedTestDates = [...purgedTestDates].sort(
        (a, b) => a.getTime() - b.getTime(),
      );
      const testStartMs = sortedTestDates[0]!.getTime();
      const testEndMs = sortedTestDates[sortedTestDates.length - 1]!.getTime();
      const hasBefore = sortedTrainDates.some((d) => d.getTime() < testStartMs);
      const hasAfter = sortedTrainDates.some((d) => d.getTime() > testEndMs);

      const trainConfig: BacktestConfig = {
        ...this.baseConfig,
        startDate: sortedTrainDates[0]!,
        endDate: sortedTrainDates[sortedTrainDates.length - 1]!,
        ...(hasBefore && hasAfter
          ? {
              excludedIntervals: [
                {
                  startDate: sortedTestDates[0]!,
                  endDate: sortedTestDates[sortedTestDates.length - 1]!,
                },
              ],
            }
          : {}),
      };

      const testConfig: BacktestConfig = {
        ...this.baseConfig,
        startDate: purgedTestDates[0]!,
        endDate: purgedTestDates[purgedTestDates.length - 1]!,
      };

      // Run backtests
      const trainStrategy = this.strategyFactory();
      const trainResult = await runBacktest(
        trainStrategy,
        trainConfig,
        this.engineOptions,
      );

      const testStrategy = this.strategyFactory();
      const testResult = await runBacktest(
        testStrategy,
        testConfig,
        this.engineOptions,
      );

      results.push({
        testFolds: testFoldIndices,
        trainFolds: trainFoldIndices,
        testResult,
        trainResult,
      });
    }

    // Aggregate
    const testReturns = results.map((r) => r.testResult.metrics.totalReturn);
    const testSharpes = results.map((r) => r.testResult.metrics.sharpeRatio);
    const testDrawdowns = results.map((r) => r.testResult.metrics.maxDrawdown);

    return {
      combinations: results,
      aggregatedMetrics: {
        avgTestReturn:
          testReturns.reduce((a, b) => a + b, 0) / testReturns.length,
        avgTestSharpe:
          testSharpes.reduce((a, b) => a + b, 0) / testSharpes.length,
        avgTestMaxDrawdown:
          testDrawdowns.reduce((a, b) => a + b, 0) / testDrawdowns.length,
        returnStd: this.std(testReturns),
        sharpeStd: this.std(testSharpes),
        probProfit:
          testReturns.filter((r) => r > 0).length / testReturns.length,
        probSharpePositive:
          testSharpes.filter((s) => s > 0).length / testSharpes.length,
      },
      config: this.config,
    };
  }

  /** Get all combinations of test folds */
  private getCombinations(n: number, k: number): number[][] {
    const result: number[][] = [];
    const combination: number[] = [];

    const backtrack = (start: number) => {
      if (combination.length === k) {
        result.push([...combination]);
        return;
      }
      for (let i = start; i < n; i++) {
        combination.push(i);
        backtrack(i + 1);
        combination.pop();
      }
    };

    backtrack(0);
    return result;
  }

  /** Apply purge and embargo */
  private applyPurgeEmbargo(
    trainDates: Date[],
    testDates: Date[],
  ): { purgedTrainDates: Date[]; purgedTestDates: Date[] } {
    if (trainDates.length === 0 || testDates.length === 0) {
      return { purgedTrainDates: [], purgedTestDates: [] };
    }

    const testStart = testDates[0]!;
    const testEnd = testDates[testDates.length - 1]!;

    // Purge train dates near test
    const purgeStart = new Date(
      testStart.getTime() - this.config.purgeGap * 24 * 60 * 60 * 1000,
    );
    const embargoEnd = new Date(
      testEnd.getTime() + this.config.embargoPeriods * 24 * 60 * 60 * 1000,
    );

    const purgedTrainDates = trainDates.filter(
      (d) => d < purgeStart || d > embargoEnd,
    );

    return { purgedTrainDates, purgedTestDates: testDates };
  }

  /** Calculate standard deviation */
  private std(values: number[]): number {
    if (values.length < 2) return 0;
    const mean = values.reduce((a, b) => a + b, 0) / values.length;
    const variance =
      values.reduce((a, b) => a + (b - mean) ** 2, 0) / (values.length - 1);
    return Math.sqrt(variance);
  }
}

/**
 * Validation Factory
 */
export class ValidationFactory {
  /** Create walk-forward validator */
  static createWalkForward(
    baseConfig: BacktestConfig,
    strategyFactory: () => Strategy,
    config?: Partial<WalkForwardConfig>,
    engineOptions?: Parameters<typeof runBacktest>[2],
  ): WalkForwardValidator {
    return new WalkForwardValidator(
      baseConfig,
      strategyFactory,
      config,
      engineOptions,
    );
  }

  /** Create purged K-fold validator */
  static createPurgedKFold(
    baseConfig: BacktestConfig,
    strategyFactory: () => Strategy,
    eventDates: Date[],
    config?: Partial<PurgedKFoldConfig>,
    engineOptions?: Parameters<typeof runBacktest>[2],
  ): PurgedKFoldValidator {
    return new PurgedKFoldValidator(
      baseConfig,
      strategyFactory,
      eventDates,
      config,
      engineOptions,
    );
  }

  /** Create combinatorial purged CV */
  static createCombinatorialPurgedCV(
    baseConfig: BacktestConfig,
    strategyFactory: () => Strategy,
    eventDates: Date[],
    config?: Partial<CombinatorialPurgedCVConfig>,
    engineOptions?: Parameters<typeof runBacktest>[2],
  ): CombinatorialPurgedCV {
    return new CombinatorialPurgedCV(
      baseConfig,
      strategyFactory,
      eventDates,
      config,
      engineOptions,
    );
  }
}
