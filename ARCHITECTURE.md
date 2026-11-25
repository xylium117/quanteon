# Quanteon Core Engine Architecture Document

## Overview

Quanteon is a comprehensive quantitative analysis platform built on a modular TypeScript/JavaScript architecture. The core engine provides probabilistic modeling, Monte Carlo simulation, risk analysis, sensitivity analysis, and statistical computation capabilities. This document details the architecture, module structure, key types, and integration points of the core engine.

---

## Module Structure

```
src/
├── distributions/          # Probability Distribution System
│   ├── continuous.ts      # Continuous distributions (12 types)
│   ├── discrete.ts        # Discrete distributions (7 types)
│   ├── index.ts           # Registry & validation
│   └── mathUtils.ts       # Special functions (gamma, beta, erf, etc.)
├── random/                # RNG System
│   ├── rng.ts             # Xoshiro256** implementation
│   └── index.ts
├── statistics/            # Statistics Module
│   ├── accumulator.ts     # Online statistical accumulator
│   └── index.ts
├── sampling/              # Sampling Strategies
│   ├── strategies.ts      # MC, LHS, Stratified, Antithetic, Importance
│   └── index.ts
├── engine/                # Computation Kernel
│   ├── executor.ts        # Monte Carlo simulation executor
│   ├── workerBridge.ts    # Web Worker interface
│   └── index.ts
├── expression/            # Expression Parser & Evaluator
│   ├── parser.ts          # Recursive descent parser
│   └── index.ts
├── sensitivity/           # Sensitivity Analysis
│   ├── analyzer.ts        # Correlation & OAT/Tornado
│   ├── sobol.ts           # Sobol indices (stub)
│   ├── oat.ts             # One-at-a-time (stub)
│   ├── correlation.ts     # Correlation utilities
│   ├── tornado.ts         # Tornado chart data
│   └── index.ts
├── risk/                  # Risk Analysis
│   ├── var.ts             # Value at Risk (historical, parametric, CF)
│   ├── cvar.ts            # Conditional VaR / Expected Shortfall
│   ├── tail.ts            # Tail risk metrics
│   ├── scenarios.ts       # Scenario analysis
│   └── index.ts
├── experiments/           # Experiment Management
│   ├── examples.ts        # Built-in experiment templates
│   └── index.ts
├── types/                 # Core Type Definitions
│   └── index.ts
├── store/                 # State Management
│   ├── SimulationContext.tsx
│   └── index.ts
├── utils/                 # Utilities
│   └── cn.ts
├── workers/               # Web Workers
│   └── simulation.worker.ts
└── components/            # UI Components (not part of core engine)
```

---

## 1. Distribution System

### 1.1 Core Interface

```typescript
interface DistributionDefinition {
  type: DistributionType;
  name: string;
  category: 'continuous' | 'discrete';
  description: string;
  parameters: DistributionParameter[];
  support: { min: number | '-inf'; max: number | '+inf' };
  pdf: (x: number, params: Record<string, number>) => number;
  cdf: (x: number, params: Record<string, number>) => number;
  mean: (params: Record<string, number>) => number;
  variance: (params: Record<string, number>) => number;
  sample: (params: Record<string, number>, rng: () => number) => number;
}
```

### 1.2 Supported Distributions

#### Continuous (12)
| Distribution | Parameters | Use Cases |
|-------------|------------|-----------|
| **Uniform** | min, max | Random seeds, uninformed priors |
| **Normal** | mean, stdDev | Measurement noise, CLT sums, log-returns |
| **Exponential** | rate (λ) | Waiting times, arrivals, decay |
| **Gamma** | shape (k), scale (θ) | Insurance claims, queue times, precipitation |
| **Beta** | alpha (α), beta (β) | Bayesian priors, A/B testing, proportions |
| **Weibull** | shape (k), scale (λ) | Fatigue analysis, reliability, wind speeds |
| **Log-normal** | log-mean (μ), log-stdDev (σ) | Asset prices, income, file sizes |
| **Triangular** | min, mode, max | PERT, expert elicitation, cost estimation |
| **Chi-Square** | df (k) | Goodness-of-fit, variance testing |
| **Student's t** | df (ν) | Small-sample CI, fat-tail returns |
| **F-Distribution** | d1, d2 | ANOVA, variance ratio tests |

#### Discrete (7)
| Distribution | Parameters | Use Cases |
|-------------|------------|-----------|
| **Bernoulli** | p | Single trial, pass/fail |
| **Binomial** | n, p | Quality control, clinical trials |
| **Poisson** | λ | Call arrivals, server requests |
| **Geometric** | p | Trials until first success |
| **Negative Binomial** | r, p | Overdispersed counts, epidemiology |
| **Discrete Uniform** | min, max | Die rolls, lottery, permutation indices |
| **Categorical** | K categories | Classification, multi-state transitions |

#### Missing from Spec (Not Yet Implemented)
- **Pareto** — heavy-tailed, power-law phenomena
- **Mixture** — composable mixture distributions
- **Empirical** — data-driven distributions

### 1.3 Parameter Validation

```typescript
function validateDistributionParameters(
  type: DistributionType,
  params: Record<string, number>
): string | null
```

- Validates each parameter against type, range, and custom validators
- Cross-parameter validation (e.g., uniform min < max, triangular mode in [min, max])
- Returns error message or `null` if valid

### 1.4 Composability (Planned Extensions)

```typescript
// Shift: X + c
// Scale: X * c
// Truncate: X | (a ≤ X ≤ b)
// Mixture: Σ wᵢ · Dᵢ where Σwᵢ = 1
```

---

## 2. RNG System

### 2.1 Core Implementation: Xoshiro256**

```typescript
interface RNGState {
  s: [number, number, number, number];
}
```

**Algorithm**: Xoshiro256** (xoroshiro256starstar)
- 256-bit state, 4 × 64-bit words
- Period: 2²⁵⁶ - 1
- Passes BigCrush, PractRand
- Fast: ~1.5 ns/64-bit on modern CPUs

### 2.2 API

```typescript
// Core generator
createRNG(seed?: number | string): () => number  // Returns Float64 in [0, 1)
createRNGInt32(seed?: number | string): () => number
createSeededRNG(seed: number): () => number
createTestRNG(seed: number): () => number        // LCG for testing

// Stream splitting for parallel workloads
createRNGStream(masterSeed: number, streamId: number): () => number

// Batch generation
generateBatch(rng: () => number, n: number): Float64Array
generateIntBatch(rng: () => number, n: number, min: number, max: number): Int32Array

// Utilities
uniform(rng: () => number): number
uniformRange(rng: () => number, min: number, max: number): number
uniformInt(rng: () => number, min: number, max: number): number
bernoulli(rng: () => number, p: number): number
shuffle<T>(array: T[], rng: () => number): T[]

// Normal variate generation
boxMuller(rng: () => number): [number, number]
marsagliaPolar(rng: () => number): [number, number]
```

### 2.3 Seeding Strategies

| Method | Description |
|--------|-------------|
| `undefined` | Crypto-random (Web Crypto API) |
| `number` | SplitMix64 → 4 × 64-bit state |
| `string` | FNV-like hash → SplitMix64 → state |

### 2.4 Missing from Spec (Not Yet Implemented)
- **PCG64** — alternative with better statistical properties
- **ChaCha8/ChaCha12** — cryptographic RNG
- **Philox** — counter-based, parallelizable
- **SplitMix64** as standalone generator
- Thread-local RNG management (browser: single-threaded; workers: per-worker)

---

## 3. Statistics Module

### 3.1 StatisticalAccumulator (Online/Streaming)

```typescript
class StatisticalAccumulator {
  constructor(maxStoredSamples: number = 50000)
  
  // Welford's algorithm for online moments
  push(x: number): void
  pushBatch(values: ArrayLike<number>): void
  
  // Moments
  getCount(): number
  getMean(): number
  getVariance(): number
  getStandardDeviation(): number
  getStandardError(): number
  getSkewness(): number          // Adjusted Fisher-Pearson
  getKurtosis(): number          // Excess kurtosis
  
  // Quantiles via reservoir sampling
  getStoredSamples(): number[]
  computeDescriptiveStatistics(confidenceLevel?: number): DescriptiveStatistics
  
  // Histogram
  computeHistogram(requestedBins?: number): HistogramData
  
  // Convergence tracking
  recordConvergenceSnapshot(confidenceLevel?: number, theoreticalMean?: number): void
  getConvergenceData(theoreticalMean?: number): ConvergenceData
  
  reset(): void
}
```

### 3.2 Descriptive Statistics Output

```typescript
interface DescriptiveStatistics {
  count: number
  mean: number
  median: number
  variance: number
  standardDeviation: number
  standardError: number
  min: number
  max: number
  q1: number
  q3: number
  iqr: number
  skewness: number
  kurtosis: number
  confidenceInterval: { lower: number; upper: number; level: number }
  percentiles: Record<number, number>  // 1, 5, 10, 25, 50, 75, 90, 95, 99, 99.9
}
```

### 3.3 Histogram (Freedman-Diaconis Rule)

```typescript
interface HistogramData {
  bins: number[]           // Bin centers
  counts: number[]         // Frequency per bin
  density: number[]        // PDF estimate
  binWidth: number
  binEdges: number[]       // Bin boundaries
}
```

### 3.4 Missing from Spec (Not Yet Implemented)
- **Pearson Correlation** — implemented in `sensitivity/analyzer.ts`
- **Spearman Correlation** — implemented in `sensitivity/analyzer.ts`
- **Kendall Correlation** — not implemented
- **Hypothesis Testing** — t-test, KS test, chi-squared, Shapiro-Wilk (not implemented)

---

## 4. Computation Kernel

### 4.1 SimulationExecutor

```typescript
class SimulationExecutor {
  cancel(): void
  pause(): void
  resume(): void
  
  async execute(
    model: ExperimentModel,
    config: SimulationConfig,
    onProgress?: ProgressCallback
  ): Promise<SimulationResults>
}
```

### 4.2 SimulationConfig

```typescript
interface SimulationConfig {
  iterations: number           // Default: 10,000
  seed: number | null          // null = crypto-random
  samplingMethod: SamplingMethod
  confidenceLevel: number      // Default: 0.95
  batchSize: number            // Default: 1,000 (100–5,000)
  executionMode: 'sync' | 'async' | 'worker'
}
```

### 4.3 Sampling Methods

| Method | Strategy | Convergence | Best For |
|--------|----------|-------------|----------|
| `monte-carlo` | IID Uniform | O(1/√N) | Baseline, high-dim |
| `stratified` | Proportional strata | Better than MC | Low-dim, uniform coverage |
| `latin-hypercube` | 1D marginal stratification | Fast for additive | Sensitivity, DoE |
| `antithetic` | (U, 1-U) pairs | Variance reduction | Monotonic responses |
| `importance` | Biased proposal + weights | Rare events | Tail risk, extreme values |

### 4.4 Execution Flow

```
1. Validate expressions (topological sort + cycle detection)
2. Prepare RNG (seeded or crypto)
3. Create StatisticalAccumulator per output variable
4. Loop in batches:
   a. Generate uniform matrix via sampling strategy
   b. For each row:
      i. Transform uniforms → random variables (inverse CDF / sampler)
      ii. Add deterministic parameters
      iii. Evaluate expressions in dependency order
      iv. Accumulate outputs
      v. Record convergence snapshots
   c. Report progress, yield event loop
5. Assemble final results (statistics, histograms, convergence)
```

### 4.5 Web Worker Support

```typescript
// workerBridge.ts
interface WorkerMessage {
  type: 'execute' | 'cancel' | 'progress' | 'result' | 'error'
  payload: any
}

// simulation.worker.ts
self.onmessage = async (e: MessageEvent<WorkerMessage>) => {
  if (e.data.type === 'execute') {
    const executor = new SimulationExecutor()
    const results = await executor.execute(e.data.payload.model, e.data.payload.config, ...)
    self.postMessage({ type: 'result', payload: results })
  }
}
```

### 4.6 Missing from Spec (Not Yet Implemented)
- **Quasi-Monte Carlo** — Sobol, Halton, Faure sequences
- **Analytical Solvers** — closed-form for common payoffs (Black-Scholes, etc.)
- **SIMD/Vectorized Operations** — WebAssembly or WASM SIMD
- **Work-Stealing Parallel Execution** — beyond basic worker pool

---

## 5. API Design

### 5.1 Public API Surface (via `types/index.ts`)

The public API is defined entirely through TypeScript interfaces:

```typescript
// Core domain types
DistributionType, DistributionCategory
DistributionParameter, DistributionDefinition
RandomVariable, DeterministicParameter
SamplingMethod, SimulationConfig
ExperimentModel, Expression, OutputVariable, Constraint
SimulationResults, OutputResults
DescriptiveStatistics, HistogramData, ConvergenceData
SensitivityResult, TornadoPoint
RiskMetrics, TailRiskMetrics, ScenarioResult
VaRResult, VaROptions
ParsedExpression, ExpressionNode, EvaluationContext
```

### 5.2 Builder Patterns

```typescript
// ExperimentModel construction (fluent builder pattern)
class ExperimentBuilder {
  setName(name: string): this
  setDescription(desc: string): this
  addVariable(v: RandomVariable): this
  addParameter(p: DeterministicParameter): this
  addExpression(e: Expression): this
  addOutputVariable(o: OutputVariable): this
  build(): ExperimentModel
}

// SimulationConfig builder
class SimulationConfigBuilder {
  iterations(n: number): this
  seed(s: number): this
  samplingMethod(m: SamplingMethod): this
  confidenceLevel(c: number): this
  batchSize(b: number): this
  executionMode(m: 'sync' | 'async' | 'worker'): this
  build(): SimulationConfig
}
```

### 5.3 Error Handling

```typescript
class ExpressionParseError extends Error {
  position: number
}

class ExpressionEvaluationError extends Error {
  // Division by zero, log of negative, etc.
}

class SimulationExecutionError extends Error {
  phase: 'validation' | 'sampling' | 'evaluation' | 'aggregation'
  iteration?: number
}
```

### 5.4 Serialization (serde)

```typescript
// All core types are plain objects with JSON-serializable fields
// RNG state serialization requires access to closure (not directly supported)
// Workaround: Store seed, reconstruct RNG on deserialization

interface SerializedExperiment {
  model: ExperimentModel
  results?: SimulationResults
  tags: string[]
  isFavorite: boolean
}
```

---

## 6. Integration Points

### 6.1 Module Dependency Graph

```
types/index.ts (leaf - no deps)
    ↑
mathUtils.ts ← distributions/ (continuous, discrete)
    ↑                    ↑
    └───────── rng.ts ←──┘
                ↑
sampling/strategies.ts
    ↑
engine/executor.ts ← statistics/accumulator.ts
    ↑                    ↑
    └───────── expression/parser.ts ← rng.ts (for boxMuller)
                ↑
    ┌───────────┴───────────┐
    ↓                       ↓
sensitivity/analyzer.ts  risk/var.ts
    ↑                       ↑
    └───────────┬───────────┘
                ↓
         experiments/examples.ts
                ↓
         store/SimulationContext.tsx
                ↓
         components/* (UI layer)
```

### 6.2 Data Flow

```
User Input → ExperimentModel
    ↓
SimulationConfig
    ↓
SimulationExecutor.execute()
    ↓
SamplingStrategy.generate() → Float64Array (uniform)
    ↓
Distribution.sample() → Random variable values
    ↓
ExpressionParser → AST → evaluateNode() → Computed values
    ↓
StatisticalAccumulator.push() → Online statistics
    ↓
SimulationResults → UI / Export
```

### 6.3 Expression Evaluation Context

```typescript
interface EvaluationContext {
  variables: Record<string, number>        // Random vars + parameters
  functions: Record<string, (...args: number[]) => number>  // Custom functions
  randomVariables: Record<string, () => number>             // RV samplers
}
```

Built-in functions: `sqrt, abs, log, ln, log10, log2, exp, sin, cos, tan, asin, acos, atan, min, max, pow, ceil, floor, round, sign`

---

## 7. Missing Components (Gap Analysis)

| Spec Requirement | Status | Location / Notes |
|-----------------|--------|------------------|
| **Distribution: Pareto** | ❌ Missing | Add to `continuous.ts` |
| **Distribution: Mixture** | ❌ Missing | New composable type |
| **Distribution: Empirical** | ❌ Missing | From data samples |
| **Composable: Shift/Scale/Truncate** | ❌ Missing | Wrapper distributions |
| **RNG: PCG64** | ❌ Missing | `random/rng.ts` |
| **RNG: XorShift64\*** | ❌ Missing | `random/rng.ts` |
| **RNG: SplitMix64** | ❌ Missing | `random/rng.ts` |
| **RNG: ChaCha8/12** | ❌ Missing | `random/rng.ts` |
| **RNG: Philox** | ❌ Missing | `random/rng.ts` |
| **RNG: Thread-local/Global mgmt** | ⚠️ Partial | Workers have own RNG |
| **Stats: Kendall Correlation** | ❌ Missing | `sensitivity/correlation.ts` |
| **Stats: t-test** | ❌ Missing | New `statistics/tests.ts` |
| **Stats: KS test** | ❌ Missing | New `statistics/tests.ts` |
| **Stats: Chi-squared test** | ❌ Missing | New `statistics/tests.ts` |
| **Stats: Shapiro-Wilk** | ❌ Missing | New `statistics/tests.ts` |
| **MC: Antithetic Variates** | ✅ Implemented | `sampling/strategies.ts` |
| **MC: Control Variates** | ❌ Missing | New `sampling/strategies.ts` |
| **MC: Importance Sampling** | ✅ Implemented | `sampling/strategies.ts` |
| **QMC: Sobol** | ❌ Missing | New `sampling/qmc.ts` |
| **QMC: Halton** | ❌ Missing | New `sampling/qmc.ts` |
| **QMC: Faure** | ❌ Missing | New `sampling/qmc.ts` |
| **Analytical Solvers** | ❌ Missing | New `engine/analytical.ts` |
| **SIMD/Vectorized Ops** | ❌ Missing | WASM or typed arrays |
| **Work-Stealing Parallel** | ❌ Missing | Worker pool enhancement |

---

## 8. Recommended Implementation Priority

### Phase 1: Core Distribution Completeness
1. Add Pareto, Mixture, Empirical distributions
2. Implement composable transforms (shift, scale, truncate)

### Phase 2: RNG Enhancement
3. Add PCG64, SplitMix64 as alternatives
4. Add ChaCha8/12, Philox for cryptographic/QMC needs
5. Thread-local RNG management for workers

### Phase 3: Statistical Testing
6. Implement hypothesis tests (t-test, KS, chi-squared, Shapiro-Wilk)
7. Add Kendall correlation

### Phase 4: Advanced Sampling
8. Implement QMC sequences (Sobol, Halton, Faure)
9. Add Control Variates to sampling strategies

### Phase 5: Computation Kernel
10. Add analytical solvers for common payoffs
11. SIMD/vectorized operations via WASM
12. Work-stealing parallel execution

---

## 9. TypeScript Configuration

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "noImplicitReturns": true,
    "noFallthroughCasesInSwitch": true,
    "forceConsistentCasingInFileNames": true,
    "moduleResolution": "bundler",
    "resolveJsonModule": true,
    "isolatedModules": true,
    "declaration": true,
    "declarationMap": true,
    "sourceMap": true
  }
}
```

---

## 10. Testing Strategy

```typescript
// Distribution tests
describe('Distributions', () => {
  test('PDF integrates to 1', () => { /* numerical integration */ })
  test('CDF is monotonic', () => { /* check CDF(x) <= CDF(x+ε) */ })
  test('Sample moments match theoretical', () => { /* large sample test */ })
  test('Parameter validation rejects invalid', () => { /* edge cases */ })
})

// RNG tests
describe('RNG', () => {
  test('Reproducibility with same seed', () => { /* deterministic output */ })
  test('Statistical quality (BigCrush subset)', () => { /* testu01 / PractRand */ })
  test('Stream independence', () => { /* cross-correlation */ })
})

// Engine tests
describe('SimulationExecutor', () => {
  test('Convergence to theoretical mean', () => { /* LLN verification */ })
  test('Progress callback firing', () => { /* callback timing */ })
  test('Cancellation mid-run', () => { /* abort handling */ })
  test('Worker mode equivalence', () => { /* compare sync vs worker */ })
})
```

---

## Conclusion

The Quanteon core engine provides a solid foundation with well-structured modules for distributions, RNG, statistics, sampling, and Monte Carlo execution. The architecture is modular, type-safe, and extensible. Key gaps remain in distribution completeness (Pareto, Mixture, Empirical), RNG algorithm variety, statistical hypothesis testing, quasi-Monte Carlo sequences, and advanced variance reduction techniques. The recommended phased implementation prioritizes core completeness first, then advanced features.

---

*Document Version: 1.0*  
*Generated: 2026-11-24*  
*Codebase: Quanteon v1.0.0*