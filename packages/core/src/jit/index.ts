/**
 * JIT Compilation for Expression Evaluation
 *
 * Tiered compilation strategy:
 * 1. Interpreter (AST evaluation) - cold paths
 * 2. Optimized JS (inline caching, type specialization) - warm paths
 * 3. WASM (via wasm-text-to-binary) - hot paths (future)
 */

export * from "./expressionJIT";
export * from "./jitIntegration";
