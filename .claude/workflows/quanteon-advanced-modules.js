export const meta = {
  name: 'quanteon-advanced-modules',
  description: 'Build advanced modules - risk, sensitivity, experiment management, export, examples',
  phases: [
    { title: 'Risk Module', detail: 'VaR, CVaR, scenario analysis, tail risk' },
    { title: 'Sensitivity Module', detail: 'OAT, tornado charts, correlation, Sobol indices' },
    { title: 'Experiment Management', detail: 'Save, load, compare, export, history' },
    { title: 'Example Library', detail: 'Built-in example experiments' },
    { title: 'Export & Reports', detail: 'JSON, CSV, HTML, Markdown export' },
  ],
}

phase('Risk Module')
const risk = await parallel([
  () => agent(`
    Implement risk analysis engine.
    Files: src/risk/var.ts, src/risk/cvar.ts, src/risk/scenarios.ts, src/risk/tail.ts, src/risk/index.ts
    
    var.ts:
    - calculateVaR(samples, confidence): number
    - calculateVaRHistorical(samples, confidence): number
    - calculateVaRParametric(mean, std, confidence): number
    - confidence intervals for VaR estimate (bootstrap)
    
    cvar.ts:
    - calculateCVaR(samples, confidence): number (Expected Shortfall)
    - calculateES(samples, confidence): number
    - tail expectation with confidence intervals
    
    scenarios.ts:
    - ScenarioEngine class
    - runScenarios(baseModel, scenarioConfigs): ScenarioResult[]
    - compareScenarios(results): ComparisonMetrics
    
    tail.ts:
    - TailRiskMetrics class
    - quantile95, quantile99, quantile995
    - maxLoss, expectedShortfall95, expectedShortfall99
    - hillEstimator for tail index
    - generalizedParetoFit for tail modeling
    
    index.ts: export all, RiskAnalyzer class that orchestrates
  `, { label: 'risk-engine' }),
  
  () => agent(`
    Create risk analysis UI components.
    Files: src/components/risk/
    
    1. VaRCard.tsx - VaR value, confidence, CI, interpretation
    2. CVaRCard.tsx - CVaR value, comparison to VaR
    3. ScenarioComparison.tsx - table/chart comparing scenarios
    4. TailRiskChart.tsx - histogram with tail highlighted, quantile markers
    5. ExceedanceChart.tsx - P(X > threshold) with uncertainty band
    6. RiskReport.tsx - complete risk report with all metrics
    
    Export from src/components/risk/index.ts
  `, { label: 'risk-ui' }),
])

log('Risk Module phase complete')

phase('Sensitivity Module')
const sensitivity = await parallel([
  () => agent(`
    Implement sensitivity analysis engine.
    Files: src/sensitivity/oat.ts, src/sensitivity/tornado.ts, src/sensitivity/correlation.ts, src/sensitivity/sobol.ts, src/sensitivity/index.ts
    
    oat.ts:
    - oneAtATime(baseParams, paramRanges, model, nSamples): OATResult[]
    - perturbParameter(params, paramName, factor): params
    
    tornado.ts:
    - calculateTornadoData(oatResults): TornadoPoint[]
    - sort by impact magnitude
    
    correlation.ts:
    - pearsonCorrelation(samples, output): number
    - spearmanCorrelation(samples, output): number
    - correlationMatrix(allSamples): number[][]
    - partialCorrelation controlling for other variables
    
    sobol.ts:
    - sobolIndices(model, paramDistributions, n): SobolResult
    - firstOrder, totalOrder indices
    - Saltelli sampling scheme
    
    index.ts: SensitivityAnalyzer class
  `, { label: 'sensitivity-engine' }),
  
  () => agent(`
    Create sensitivity analysis UI components.
    Files: src/components/sensitivity/
    
    1. TornadoChart.tsx - horizontal bar chart, base value line, low/high bars
    2. CorrelationHeatmap.tsx - matrix with color scale, clustering
    3. ScatterMatrix.tsx - pairwise scatter plots with marginal distributions
    4. SobolChart.tsx - first vs total order bars
    5. SensitivityTable.tsx - ranked parameters with metrics
    6. ParameterPerturbation.tsx - UI to configure perturbation ranges
    
    Export from src/components/sensitivity/index.ts
  `, { label: 'sensitivity-ui' }),
])

log('Sensitivity Module phase complete')

phase('Experiment Management')
const experiments = await parallel([
  () => agent(`
    Implement experiment storage and management.
    Files: src/experiments/store.ts, src/experiments/manager.ts, src/experiments/comparison.ts, src/experiments/index.ts
    
    store.ts (IndexedDB via idb):
    - ExperimentDB class
    - saveExperiment(experiment): Promise<string>
    - loadExperiment(id): Promise<StoredExperiment>
    - listExperiments(filter?): Promise<StoredExperiment[]>
    - deleteExperiment(id): Promise<void>
    - updateExperiment(id, patch): Promise<void>
    - duplicateExperiment(id, newName): Promise<string>
    - searchExperiments(query): Promise<StoredExperiment[]>
    
    manager.ts:
    - ExperimentManager class
    - currentExperiment state
    - auto-save on changes
    - version history
    - export/import
    
    comparison.ts:
    - compareExperiments(ids): ExperimentComparison
    - statisticalComparison(results): ComparisonMetrics
    - distributionOverlay(experiments, variableId): DistributionOverlay[]
    
    index.ts: export all
  `, { label: 'experiment-store' }),
  
  () => agent(`
    Create experiment management UI components.
    Files: src/components/experiments/
    
    1. ExperimentCard.tsx - preview, metadata, actions
    2. ExperimentList.tsx - virtualized, filterable, sortable
    3. ExperimentForm.tsx - create/edit metadata
    4. ExperimentComparison.tsx - side-by-side view
    5. ExportDialog.tsx - format options, download
    6. ImportDialog.tsx - drag-drop, validate, merge
    7. TagManager.tsx - add/remove/filter tags
    
    Export from src/components/experiments/index.ts
  `, { label: 'experiment-ui' }),
])

log('Experiment Management phase complete')

phase('Example Library')
const examples = await agent(`
  Create built-in example experiments.
  File: src/experiments/examples.ts
  
  Each example: ExperimentModel with:
  - name, description
  - variables with distributions
  - parameters
  - expressions
  - output variables
  - default simulation config
  - tags: ['example', 'category']
  
  10 Examples:
  1. Estimating π - Monte Carlo integration (uniform in square, count in circle)
  2. Numerical Integration - ∫f(x)dx using MC
  3. Portfolio Loss - sum of correlated losses (normal copula)
  4. Insurance Claims - frequency (Poisson) + severity (lognormal/gamma)
  5. Queue Waiting Time - M/M/1 queue simulation
  6. Manufacturing Defects - binomial process
  7. Project Completion - PERT/beta distributions for tasks
  8. Reliability - series/parallel system failure
  9. Stock Price - geometric Brownian motion
  10. Epidemic SIR - stochastic compartmental model
  
  Export EXAMPLE_EXPERIMENTS array and getExample(id)
`, { label: 'example-library' })

log('Example Library phase complete')

phase('Export & Reports')
const exportModule = await parallel([
  () => agent(`
    Implement export functionality.
    Files: src/experiments/export.ts, src/experiments/report.ts
    
    export.ts:
    - exportExperiment(experiment, options): string/blob
    - exportResults(results, options): string/blob
    - exportComparison(comparison, options): string/blob
    - Formats: JSON, CSV, HTML, Markdown
    - CSV: flatten results, include metadata header
    - HTML: standalone report with embedded charts (data URIs)
    - Markdown: tables, code blocks for formulas
    
    report.ts:
    - generateReport(experiment, results): string (HTML)
    - Sections: title, description, model, config, results, charts, interpretation
    - Template-based with Handlebars-like syntax
    - Include LaTeX formulas rendered via KaTeX
    - Print-ready CSS
  `, { label: 'export-engine' }),
  
  () => agent(`
    Create export UI components.
    Files: src/components/export/
    
    1. ExportButton.tsx - dropdown with format options
    2. ExportDialog.tsx - configure options, preview, download
    3. ReportPreview.tsx - iframe preview of HTML report
    4. ShareDialog.tsx - generate shareable link (if backend)
    
    Export from src/components/export/index.ts
  `, { label: 'export-ui' }),
])

log('Export & Reports phase complete')
log('All advanced modules phases complete!')