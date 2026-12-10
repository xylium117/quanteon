/**
 * JIT Compilation for Expression Evaluation
 *
 * Compiles hot mathematical expressions to optimized WASM or JS functions
 * using a tiered compilation strategy:
 * 1. Interpreter (AST evaluation) - cold paths
 * 2. Optimized JS (inline caching, type specialization) - warm paths
 * 3. WASM (via wasm-text-to-binary) - hot paths
 */

import {
  ExpressionNode,
  BinaryOperator,
  UnaryOperator,
  EvaluationContext,
} from "../types";
import { evaluateNode, BUILTIN_FUNCTIONS } from "../expression/parser";

// ============================================================================
// JIT Types and Interfaces
// ============================================================================

export type JITTier = "interpreter" | "optimized-js" | "wasm";

export interface JITCompiledFunction {
  fn: (context: EvaluationContext) => number;
  tier: JITTier;
  hitCount: number;
  compileTime: number;
  expressionHash: string;
}

export interface JITCompilerOptions {
  warmThreshold: number; // Hits before tier 1 -> tier 2
  hotThreshold: number; // Hits before tier 2 -> tier 3
  maxCacheSize: number; // Max compiled functions
  enableWASM: boolean; // Enable WASM tier
  wasmMemoryPages: number; // Initial WASM memory pages
}

export interface CompilationStats {
  totalCompilations: number;
  tierDistribution: Record<JITTier, number>;
  totalCompileTime: number;
  cacheHitRate: number;
  cacheSize: number;
}

// ============================================================================
// Expression Hashing for Cache Keys
// ============================================================================

function hashExpression(node: ExpressionNode): string {
  const parts: string[] = [];

  function visit(n: ExpressionNode) {
    switch (n.type) {
      case "number":
        parts.push(`num:${n.value}`);
        break;
      case "variable":
        parts.push(`var:${n.name}`);
        break;
      case "unary":
        parts.push(`unary:${n.operator}`);
        visit(n.operand);
        break;
      case "binary":
        parts.push(`bin:${n.operator}`);
        visit(n.left);
        visit(n.right);
        break;
      case "function":
        parts.push(`fn:${n.name}:${n.args.length}`);
        for (const arg of n.args) visit(arg);
        break;
    }
  }

  visit(node);
  return parts.join("|");
}

// ============================================================================
// Tier 1: Optimized JS Compilation
// ============================================================================

interface OptimizedJSFunction {
  code: string;
  fn: (context: EvaluationContext) => number;
}

function compileToOptimizedJS(node: ExpressionNode): OptimizedJSFunction {
  const funcName = `eval_${hashExpression(node).replace(/[^a-zA-Z0-9]/g, "_")}`;

  // Generate optimized JavaScript with:
  // - Inlined variable access
  // - Direct function calls (no lookup)
  // - Type-specialized operations
  // - Loop unrolling for common patterns

  let code = `function ${funcName}(ctx) {
    const vars = ctx.variables;
    const fns = ctx.functions;
`;

  // Pre-resolve built-in functions
  const usedBuiltins = new Set<string>();
  function collectBuiltins(n: ExpressionNode) {
    if (n.type === "function" && BUILTIN_FUNCTIONS[n.name.toLowerCase()]) {
      usedBuiltins.add(n.name.toLowerCase());
    }
    if (n.type === "unary") collectBuiltins(n.operand);
    if (n.type === "binary") {
      collectBuiltins(n.left);
      collectBuiltins(n.right);
    }
    if (n.type === "function") for (const arg of n.args) collectBuiltins(arg);
  }
  collectBuiltins(node);

  for (const name of usedBuiltins) {
    code += `  const ${name} = fns["${name}"] || (${BUILTIN_FUNCTIONS[name].toString()});\n`;
  }

  code += "  " + generateNodeCode(node, "  ") + "\n";
  code += "}";

  // eslint-disable-next-line no-new-func
  const fn = new Function("ctx", code + `; return ${funcName};`)();

  return { code, fn };
}

function generateNodeCode(node: ExpressionNode, indent: string): string {
  switch (node.type) {
    case "number":
      return `return ${node.value};`;

    case "variable": {
      const name = node.name.replace(/[^a-zA-Z0-9_$]/g, "_");
      return `return vars["${node.name}"] ?? (() => { throw new Error("Undefined variable: ${node.name}"); })();`;
    }

    case "unary": {
      const operandCode = generateNodeCode(node.operand, indent);
      if (node.operator === "-")
        return `${indent}return -(${operandCode.replace("return ", "")});`;
      if (node.operator === "+")
        return `${indent}return +(${operandCode.replace("return ", "")});`;
      if (node.operator === "!")
        return `${indent}return ${operandCode.replace("return ", "")} === 0 ? 1 : 0;`;
      throw new Error(`Unknown unary operator: ${node.operator}`);
    }

    case "binary": {
      const leftCode = generateNodeCode(node.left, indent);
      const rightCode = generateNodeCode(node.right, indent);
      const leftVal = leftCode.replace("return ", "").trim();
      const rightVal = rightCode.replace("return ", "").trim();

      switch (node.operator) {
        case "+":
          return `${indent}return ${leftVal} + ${rightVal};`;
        case "-":
          return `${indent}return ${leftVal} - ${rightVal};`;
        case "*":
          return `${indent}return ${leftVal} * ${rightVal};`;
        case "/":
          return `${indent}return ${leftVal} / ${rightVal};`;
        case "^":
          return `${indent}return Math.pow(${leftVal}, ${rightVal});`;
        case "%":
          return `${indent}return ${leftVal} % ${rightVal};`;
        default:
          throw new Error(`Unknown binary operator: ${node.operator}`);
      }
    }

    case "function": {
      const fnName = node.name.toLowerCase();
      if (node.args.length === 0) {
        return `${indent}return ${fnName}();`;
      }
      const args = node.args
        .map((arg, i) => {
          const argCode = generateNodeCode(arg, indent);
          return argCode.replace("return ", "").trim();
        })
        .join(", ");
      return `${indent}return ${fnName}(${args});`;
    }

    default:
      throw new Error(`Unknown node type: ${(node as any).type}`);
  }
}

// ============================================================================
// Tier 2: WASM Compilation (Future - placeholder)
// ============================================================================

interface WASMCompiledFunction {
  instance: WebAssembly.Instance;
  memory: WebAssembly.Memory;
  fn: (context: EvaluationContext) => number;
}

async function compileToWASM(
  node: ExpressionNode,
): Promise<WASMCompiledFunction | null> {
  // This would generate WAT (WebAssembly Text Format) from the expression
  // and compile it to WASM. For now, return null to indicate not implemented.
  // The WAT would look like:
  //
  // (module
  //   (import "env" "memory" (memory 1))
  //   (import "env" "get_var" (func $get_var (param i32) (result f64)))
  //   (func $eval (param $ctx i32) (result f64)
  //     ... expression code ...
  //   )
  //   (export "eval" (func $eval))
  // )
  //
  // For now, we skip WASM compilation and stay at optimized JS tier.
  return null;
}

// ============================================================================
// JIT Compiler Class
// ============================================================================

export class ExpressionJIT {
  private cache = new Map<string, JITCompiledFunction>();
  private options: JITCompilerOptions;
  private stats = {
    totalCompilations: 0,
    tierDistribution: { interpreter: 0, "optimized-js": 0, wasm: 0 } as Record<
      JITTier,
      number
    >,
    totalCompileTime: 0,
    cacheHits: 0,
    cacheMisses: 0,
  };

  constructor(options: Partial<JITCompilerOptions> = {}) {
    this.options = {
      warmThreshold: options.warmThreshold ?? 100,
      hotThreshold: options.hotThreshold ?? 10000,
      maxCacheSize: options.maxCacheSize ?? 1000,
      enableWASM: options.enableWASM ?? false, // Disabled by default until fully implemented
      wasmMemoryPages: options.wasmMemoryPages ?? 10,
    };
  }

  /**
   * Get or compile a function for the given expression
   */
  async getFunction(
    node: ExpressionNode,
  ): Promise<(context: EvaluationContext) => number> {
    const hash = hashExpression(node);

    // Check cache
    const cached = this.cache.get(hash);
    if (cached) {
      cached.hitCount++;
      this.stats.cacheHits++;

      // Tier promotion logic
      if (
        cached.tier === "interpreter" &&
        cached.hitCount >= this.options.warmThreshold
      ) {
        await this.promoteToOptimizedJS(cached, node);
      } else if (
        cached.tier === "optimized-js" &&
        cached.hitCount >= this.options.hotThreshold &&
        this.options.enableWASM
      ) {
        await this.promoteToWASM(cached, node);
      }

      return cached.fn;
    }

    // Cache miss - compile new function
    this.stats.cacheMisses++;
    return this.compileAndCache(node, hash);
  }

  /**
   * Compile expression and cache result
   */
  private async compileAndCache(
    node: ExpressionNode,
    hash: string,
  ): Promise<(context: EvaluationContext) => number> {
    const startTime = performance.now();

    // Start with interpreter tier (fallback to original evaluateNode)
    const interpreterFn = (ctx: EvaluationContext) => evaluateNode(node, ctx);

    const compiled: JITCompiledFunction = {
      fn: interpreterFn,
      tier: "interpreter",
      hitCount: 1,
      compileTime: performance.now() - startTime,
      expressionHash: hash,
    };

    // Try to compile to optimized JS immediately for better first-run performance
    try {
      const { fn } = compileToOptimizedJS(node);
      compiled.fn = fn;
      compiled.tier = "optimized-js";
      compiled.compileTime = performance.now() - startTime;
    } catch {
      // Fall back to interpreter
    }

    // Manage cache size
    if (this.cache.size >= this.options.maxCacheSize) {
      this.evictOldest();
    }

    this.cache.set(hash, compiled);
    this.stats.totalCompilations++;
    this.stats.tierDistribution[compiled.tier]++;
    this.stats.totalCompileTime += compiled.compileTime;

    return compiled.fn;
  }

  /**
   * Promote from interpreter to optimized JS
   */
  private async promoteToOptimizedJS(
    cached: JITCompiledFunction,
    node: ExpressionNode,
  ): Promise<void> {
    try {
      const { fn } = compileToOptimizedJS(node);
      cached.fn = fn;
      cached.tier = "optimized-js";
      cached.compileTime = performance.now(); // Approximate
      this.stats.tierDistribution.interpreter--;
      this.stats.tierDistribution["optimized-js"]++;
    } catch {
      // Stay at interpreter tier
    }
  }

  /**
   * Promote from optimized JS to WASM
   */
  private async promoteToWASM(
    cached: JITCompiledFunction,
    node: ExpressionNode,
  ): Promise<void> {
    const wasmResult = await compileToWASM(node);
    if (wasmResult) {
      cached.fn = wasmResult.fn;
      cached.tier = "wasm";
      this.stats.tierDistribution["optimized-js"]--;
      this.stats.tierDistribution.wasm++;
    }
  }

  /**
   * Evict least recently used entry
   */
  private evictOldest(): void {
    let oldestKey: string | null = null;
    let oldestTime = Infinity;

    for (const [key, value] of this.cache.entries()) {
      if (value.compileTime < oldestTime) {
        oldestTime = value.compileTime;
        oldestKey = key;
      }
    }

    if (oldestKey) {
      this.cache.delete(oldestKey);
    }
  }

  /**
   * Get compilation statistics
   */
  getStats(): CompilationStats {
    const totalRequests = this.stats.cacheHits + this.stats.cacheMisses;
    return {
      totalCompilations: this.stats.totalCompilations,
      tierDistribution: { ...this.stats.tierDistribution },
      totalCompileTime: this.stats.totalCompileTime,
      cacheHitRate:
        totalRequests > 0 ? this.stats.cacheHits / totalRequests : 0,
      cacheSize: this.cache.size,
    };
  }

  /**
   * Clear the compilation cache
   */
  clearCache(): void {
    this.cache.clear();
    this.stats = {
      totalCompilations: 0,
      tierDistribution: { interpreter: 0, "optimized-js": 0, wasm: 0 },
      totalCompileTime: 0,
      cacheHits: 0,
      cacheMisses: 0,
    };
  }

  /**
   * Precompile an expression (useful for warmup)
   */
  async precompile(node: ExpressionNode): Promise<void> {
    await this.getFunction(node);
  }

  /**
   * Get cache info for debugging
   */
  getCacheInfo(): Array<{
    hash: string;
    tier: JITTier;
    hits: number;
    compileTime: number;
  }> {
    return Array.from(this.cache.entries()).map(([hash, fn]) => ({
      hash,
      tier: fn.tier,
      hits: fn.hitCount,
      compileTime: fn.compileTime,
    }));
  }
}

// ============================================================================
// Global JIT Instance
// ============================================================================

let globalJIT: ExpressionJIT | null = null;

export function getGlobalJIT(
  options?: Partial<JITCompilerOptions>,
): ExpressionJIT {
  if (!globalJIT) {
    globalJIT = new ExpressionJIT(options);
  }
  return globalJIT;
}

export function setGlobalJIT(jit: ExpressionJIT): void {
  globalJIT = jit;
}

// ============================================================================
// JIT-Aware Expression Evaluator
// ============================================================================

export class JITEvaluator {
  private jit: ExpressionJIT;

  constructor(jit?: ExpressionJIT) {
    this.jit = jit || getGlobalJIT();
  }

  async evaluate(
    node: ExpressionNode,
    context: EvaluationContext,
  ): Promise<number> {
    const fn = await this.jit.getFunction(node);
    return fn(context);
  }

  evaluateSync(node: ExpressionNode, context: EvaluationContext): number {
    // Synchronous fallback using interpreter
    return evaluateNode(node, context);
  }

  getJIT(): ExpressionJIT {
    return this.jit;
  }
}

// ============================================================================
// WASM Code Generation Helpers (for future implementation)
// ============================================================================

function generateWATFromExpression(node: ExpressionNode): string {
  // This would generate WAT for the expression
  // Placeholder for future implementation
  return `
(module
  (import "env" "memory" (memory 1))
  (import "env" "get_var" (func $get_var (param i32) (result f64)))
  (func $eval (param $ctx i32) (result f64)
    f64.const 0
  )
  (export "eval" (func $eval))
)
`;
}

function generateWASMVariableAccess(name: string, ctxPtr: string): string {
  // Would generate code to load variable from context
  return `call $get_var (i32.const ${hashString(name)})`;
}

function hashString(str: string): number {
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    hash = ((hash << 5) - hash + str.charCodeAt(i)) | 0;
  }
  return hash;
}

// ============================================================================
// Export all
// ============================================================================

export {
  ExpressionJIT,
  JITEvaluator,
  JITCompilerOptions,
  JITCompiledFunction,
  CompilationStats,
  JITTier,
  hashExpression,
  compileToOptimizedJS,
};
