/**
 * JIT Integration with Expression Parser
 *
 * Automatically compiles hot expressions during simulation execution
 * using the tiered JIT compilation strategy.
 */

import {
  ExpressionNode,
  EvaluationContext,
  SimulationConfig,
  ExperimentModel,
  ParsedExpression,
} from "../types";
import {
  evaluateNode,
  parseExpression,
  BUILTIN_FUNCTIONS,
} from "../expression/parser";
import {
  ExpressionJIT,
  JITEvaluator,
  getGlobalJIT,
  JITCompilerOptions,
  JITCompiledFunction,
  CompilationStats,
} from "./expressionJIT";
import { getGlobalProfiler, Profiler } from "../profiling";

// ============================================================================
// Types
// ============================================================================

export interface JITIntegrationOptions {
  enableAutoCompile: boolean;
  warmThreshold: number;
  hotThreshold: number;
  profileCompilation: boolean;
}

export interface HotPathInfo {
  expression: ExpressionNode;
  hash: string;
  hitCount: number;
  compileTier: "interpreter" | "optimized-js" | "wasm";
  avgExecutionTime: number;
  totalTime: number;
}

// ============================================================================
// JIT-Integrated Expression Evaluator
// ============================================================================

export class JITIntegratedEvaluator {
  private jit: ExpressionJIT;
  private evaluator: JITEvaluator;
  private profiler?: Profiler;
  private options: JITIntegrationOptions;
  private hotPaths = new Map<string, HotPathInfo>();
  private expressionCache = new Map<string, ExpressionNode>();

  constructor(
    options: Partial<JITIntegrationOptions> = {},
    jitOptions?: Partial<JITCompilerOptions>,
    profiler?: Profiler,
  ) {
    this.options = {
      enableAutoCompile: options.enableAutoCompile ?? true,
      warmThreshold: options.warmThreshold ?? 100,
      hotThreshold: options.hotThreshold ?? 10000,
      profileCompilation: options.profileCompilation ?? true,
    };

    this.jit = getGlobalJIT(jitOptions);
    this.evaluator = new JITEvaluator(this.jit);
    this.profiler = profiler || getGlobalProfiler();
  }

  /**
   * Evaluate an expression with automatic JIT compilation
   */
  async evaluate(
    expression: ExpressionNode | string,
    context: EvaluationContext,
  ): Promise<number> {
    const node =
      typeof expression === "string"
        ? this.getOrParseExpression(expression)
        : expression;

    if (!this.options.enableAutoCompile) {
      // Direct interpretation
      return evaluateNode(node, context);
    }

    // Use JIT-aware evaluator
    return this.evaluator.evaluate(node, context);
  }

  /**
   * Synchronous evaluation (interpreter only)
   */
  evaluateSync(
    expression: ExpressionNode | string,
    context: EvaluationContext,
  ): number {
    const node =
      typeof expression === "string"
        ? this.getOrParseExpression(expression)
        : expression;

    return evaluateNode(node, context);
  }

  /**
   * Precompile an expression (for warmup)
   */
  async precompile(expression: ExpressionNode | string): Promise<void> {
    const node =
      typeof expression === "string"
        ? this.getOrParseExpression(expression)
        : expression;

    await this.jit.precompile(node);
  }

  /**
   * Get or parse expression with caching
   */
  private getOrParseExpression(expr: string): ExpressionNode {
    let node = this.expressionCache.get(expr);
    if (!node) {
      const parsed = parseExpression(expr);
      node = parsed.ast;
      this.expressionCache.set(expr, node);
    }
    return node;
  }

  /**
   * Get hot path information
   */
  getHotPaths(): HotPathInfo[] {
    const cacheInfo = this.jit.getCacheInfo();
    return cacheInfo.map((info) => ({
      expression:
        this.expressionCache.get(info.hash) ||
        ({ type: "number", value: 0 } as ExpressionNode),
      hash: info.hash,
      hitCount: info.hits,
      compileTier: info.tier,
      avgExecutionTime: 0, // Would need instrumentation
      totalTime: 0,
    }));
  }

  /**
   * Get JIT compilation statistics
   */
  getStats(): CompilationStats {
    return this.jit.getStats();
  }

  /**
   * Get the underlying JIT compiler
   */
  getJIT(): ExpressionJIT {
    return this.jit;
  }

  /**
   * Clear caches
   */
  clear(): void {
    this.jit.clearCache();
    this.expressionCache.clear();
    this.hotPaths.clear();
  }
}

// ============================================================================
// Simulation Engine Integration
// ============================================================================

export interface SimulationJITConfig {
  enableForPathGeneration: boolean;
  enableForPayoffEvaluation: boolean;
  enableForGreeks: boolean;
  warmupIterations: number;
}

export class SimulationJITIntegration {
  private evaluator: JITIntegratedEvaluator;
  private config: SimulationJITConfig;
  private payoffExpressions = new Map<string, ExpressionNode>();
  private greekExpressions = new Map<string, ExpressionNode[]>();

  constructor(
    evaluator: JITIntegratedEvaluator,
    config: Partial<SimulationJITConfig> = {},
  ) {
    this.evaluator = evaluator;
    this.config = {
      enableForPathGeneration: config.enableForPathGeneration ?? false, // Path gen is usually not expression-based
      enableForPayoffEvaluation: config.enableForPayoffEvaluation ?? true,
      enableForGreeks: config.enableForGreeks ?? true,
      warmupIterations: config.warmupIterations ?? 100,
    };
  }

  /**
   * Register a payoff expression for JIT compilation
   */
  registerPayoff(name: string, expression: ExpressionNode | string): void {
    const node =
      typeof expression === "string"
        ? parseExpression(expression).ast
        : expression;
    this.payoffExpressions.set(name, node);
  }

  /**
   * Register Greek expressions for JIT compilation
   */
  registerGreeks(name: string, expressions: (ExpressionNode | string)[]): void {
    const nodes = expressions.map((e) =>
      typeof e === "string" ? parseExpression(e).ast : e,
    );
    this.greekExpressions.set(name, nodes);
  }

  /**
   * Warm up JIT for registered expressions
   */
  async warmup(context: EvaluationContext): Promise<void> {
    const allExpressions: ExpressionNode[] = [
      ...this.payoffExpressions.values(),
      ...Array.from(this.greekExpressions.values()).flat(),
    ];

    for (const expr of allExpressions) {
      await this.evaluator.precompile(expr);
    }

    // Run a few iterations to trigger tier promotion
    for (let i = 0; i < this.config.warmupIterations; i++) {
      for (const expr of allExpressions) {
        await this.evaluator.evaluate(expr, context);
      }
    }
  }

  /**
   * Evaluate payoff with JIT
   */
  async evaluatePayoff(
    name: string,
    context: EvaluationContext,
  ): Promise<number> {
    const expr = this.payoffExpressions.get(name);
    if (!expr) throw new Error(`Payoff ${name} not registered`);

    if (!this.config.enableForPayoffEvaluation) {
      return this.evaluator.evaluateSync(expr, context);
    }

    return this.evaluator.evaluate(expr, context);
  }

  /**
   * Evaluate Greeks with JIT
   */
  async evaluateGreeks(
    name: string,
    context: EvaluationContext,
  ): Promise<number[]> {
    const exprs = this.greekExpressions.get(name);
    if (!exprs) throw new Error(`Greeks ${name} not registered`);

    if (!this.config.enableForGreeks) {
      return exprs.map((e) => this.evaluator.evaluateSync(e, context));
    }

    const results: number[] = [];
    for (const expr of exprs) {
      results.push(await this.evaluator.evaluate(expr, context));
    }
    return results;
  }

  /**
   * Get JIT statistics
   */
  getStats() {
    return this.evaluator.getStats();
  }

  /**
   * Get hot paths
   */
  getHotPaths() {
    return this.evaluator.getHotPaths();
  }
}

// ============================================================================
// Factory Functions
// ============================================================================

let globalJITIntegration: JITIntegratedEvaluator | null = null;
let globalSimulationJIT: SimulationJITIntegration | null = null;

export function getJITIntegratedEvaluator(
  options?: Partial<JITIntegrationOptions>,
  jitOptions?: Partial<JITCompilerOptions>,
  profiler?: Profiler,
): JITIntegratedEvaluator {
  if (!globalJITIntegration) {
    globalJITIntegration = new JITIntegratedEvaluator(
      options,
      jitOptions,
      profiler,
    );
  }
  return globalJITIntegration;
}

export function getSimulationJITIntegration(
  evaluator?: JITIntegratedEvaluator,
  config?: Partial<SimulationJITConfig>,
): SimulationJITIntegration {
  if (!globalSimulationJIT) {
    const evalInstance = evaluator || getJITIntegratedEvaluator();
    globalSimulationJIT = new SimulationJITIntegration(evalInstance, config);
  }
  return globalSimulationJIT;
}

export function setJITIntegratedEvaluator(
  evaluator: JITIntegratedEvaluator,
): void {
  globalJITIntegration = evaluator;
}

export function setSimulationJITIntegration(
  integration: SimulationJITIntegration,
): void {
  globalSimulationJIT = integration;
}

// ============================================================================
// Automatic Hot Path Detection (for use in simulation loops)
// ============================================================================

export class HotPathDetector {
  private hitCounts = new Map<string, number>();
  private executionTimes = new Map<string, number[]>();
  private threshold: number;
  private maxSamples: number;

  constructor(threshold: number = 100, maxSamples: number = 1000) {
    this.threshold = threshold;
    this.maxSamples = maxSamples;
  }

  /**
   * Record an expression execution
   */
  record(expressionHash: string, executionTimeMs: number): void {
    const count = (this.hitCounts.get(expressionHash) || 0) + 1;
    this.hitCounts.set(expressionHash, count);

    const times = this.executionTimes.get(expressionHash) || [];
    times.push(executionTimeMs);
    if (times.length > this.maxSamples) times.shift();
    this.executionTimes.set(expressionHash, times);
  }

  /**
   * Check if an expression is a hot path
   */
  isHot(expressionHash: string): boolean {
    return (this.hitCounts.get(expressionHash) || 0) >= this.threshold;
  }

  /**
   * Get all hot paths
   */
  getHotPaths(): Array<{ hash: string; hits: number; avgTime: number }> {
    const hot: Array<{ hash: string; hits: number; avgTime: number }> = [];

    for (const [hash, hits] of this.hitCounts.entries()) {
      if (hits >= this.threshold) {
        const times = this.executionTimes.get(hash) || [];
        const avgTime =
          times.length > 0
            ? times.reduce((a, b) => a + b, 0) / times.length
            : 0;
        hot.push({ hash, hits, avgTime });
      }
    }

    return hot.sort((a, b) => b.hits - a.hits);
  }

  /**
   * Reset detector
   */
  reset(): void {
    this.hitCounts.clear();
    this.executionTimes.clear();
  }
}
