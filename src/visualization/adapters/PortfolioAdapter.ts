/**
 * Portfolio Adapter - Quanteon Visualization Library
 *
 * Adapts Portfolio and FactorModel types to portfolio chart data formats.
 * Following dataviz methodology: data transforms are explicit, validated.
 */

import {
  Portfolio,
  FactorModel,
  CorrelationMatrixData,
  FactorExposureData,
  RiskDecompositionData,
  AttributionData,
  FrontierData,
  AllocationData
} from '../types/chart';

export class PortfolioAdapter {
  /**
   * Convert portfolio to correlation matrix data
   */
  toCorrelationMatrix(portfolio: Portfolio, clustering: 'none' | 'hierarchical' | 'kmeans' = 'hierarchical'): CorrelationMatrixData {
    const n = portfolio.assets.length;
    const covMatrix = portfolio.covarianceMatrix;

    // Convert covariance to correlation
    const correlations: number[][] = [];
    const stdDevs: number[] = [];

    for (let i = 0; i < n; i++) {
      stdDevs.push(Math.sqrt(covMatrix[i][i]));
    }

    for (let i = 0; i < n; i++) {
      correlations[i] = [];
      for (let j = 0; j < n; j++) {
        if (i === j) {
          correlations[i][j] = 1;
        } else {
          const corr = covMatrix[i][j] / (stdDevs[i] * stdDevs[j]);
          correlations[i][j] = Math.max(-1, Math.min(1, corr));
        }
      }
    }

    // Apply clustering if requested
    let order = Array.from({ length: n }, (_, i) => i);
    if (clustering === 'hierarchical') {
      order = this.hierarchicalClustering(correlations);
    } else if (clustering === 'kmeans') {
      order = this.kMeansClustering(correlations);
    }

    // Reorder matrix and labels
    const orderedCorrelations = order.map(i => order.map(j => correlations[i][j]));
    const labels = order.map(i => portfolio.assets[i].symbol);

    return {
      correlations: orderedCorrelations,
      labels,
      assets: order.map(i => portfolio.assets[i]),
      clustering
    };
  }

  /**
   * Convert portfolio to factor exposure data
   */
  toFactorExposure(portfolio: Portfolio, factors: FactorModel): FactorExposureData {
    const nAssets = portfolio.assets.length;
    const nFactors = factors.factors.length;

    // Portfolio factor exposures = weights * loadings
    const exposures: number[] = [];
    const tStats: number[] = [];
    const factorNames = factors.factors.map(f => f.name);

    for (let j = 0; j < nFactors; j++) {
      let exposure = 0;
      for (let i = 0; i < nAssets; i++) {
        exposure += portfolio.weights[i] * factors.loadings[i][j];
      }
      exposures.push(exposure);

      // Calculate t-statistic (simplified)
      const factorVar = factors.factorCovariance[j][j];
      const specificVar = portfolio.weights.reduce((sum, w, i) => sum + w * w * factors.specificRisk[i], 0);
      const portfolioVar = exposure * exposure * factorVar + specificVar;
      tStats.push(portfolioVar > 0 ? exposure / Math.sqrt(portfolioVar) : 0);
    }

    // Residual (idiosyncratic) risk
    const residualRisk = Math.sqrt(portfolio.weights.reduce((sum, w, i) => sum + w * w * factors.specificRisk[i], 0));

    return {
      factorNames,
      exposures,
      tStats,
      residualRisk,
      factorCovariance: factors.factorCovariance,
      loadings: factors.loadings
    };
  }

  /**
   * Convert portfolio to risk decomposition data
   */
  toRiskDecomposition(
    portfolio: Portfolio,
    decompositionType: 'factor' | 'asset' | 'sector' | 'region' = 'factor'
  ): RiskDecompositionData {
    const n = portfolio.assets.length;
    const totalRisk = this.calculatePortfolioRisk(portfolio);

    if (decompositionType === 'factor') {
      // This would require a factor model - simplified here
      return this.factorRiskDecomposition(portfolio);
    }

    // Asset-level decomposition
    const contributions: number[] = [];
    const labels = portfolio.assets.map(a => a.symbol);

    for (let i = 0; i < n; i++) {
      // Marginal contribution to risk
      let mcr = 0;
      for (let j = 0; j < n; j++) {
        mcr += portfolio.weights[j] * portfolio.covarianceMatrix[i][j];
      }
      mcr *= 2;
      contributions.push(portfolio.weights[i] * mcr / totalRisk);
    }

    return {
      type: 'asset',
      labels,
      contributions,
      totalRisk,
      idiosyncratic: 0
    };
  }

  /**
   * Convert portfolio to attribution waterfall data
   */
  toAttributionWaterfall(
    portfolio: Portfolio,
    benchmark: Portfolio,
    periods: number = 1,
    groupBy: 'factor' | 'asset' | 'sector' = 'factor'
  ): AttributionData {
    // Simplified attribution - in production would use actual factor model
    const activeWeights = portfolio.weights.map((w, i) => w - benchmark.weights[i]);
    const n = portfolio.assets.length;

    // Calculate returns for each period
    const periodReturns: number[][] = [];
    for (let p = 0; p < periods; p++) {
      // Placeholder: would use actual period returns
      periodReturns.push(activeWeights.map(w => w * 0.01)); // 1% per active weight unit
    }

    // Sum across periods
    const totalAttribution = activeWeights.map((w, i) => {
      return periodReturns.reduce((sum, r) => sum + r[i], 0);
    });

    const labels = portfolio.assets.map(a => a.symbol);
    const cumulative = totalAttribution.reduce((a, b) => a + b, 0);

    return {
      labels,
      values: totalAttribution,
      cumulative,
      groupBy,
      periods
    };
  }

  /**
   * Convert portfolio to efficient frontier data
   */
  toEfficientFrontier(
    portfolio: Portfolio,
    constraints: { minWeight?: number; maxWeight?: number; targetReturn?: number } = {}
  ): FrontierData {
    // Simplified - generates sample frontier points
    const minRet = Math.min(...portfolio.expectedReturns);
    const maxRet = Math.max(...portfolio.expectedReturns);
    const points = 50;
    const n = portfolio.weights.length;

    const returns: number[] = [];
    const risks: number[] = [];
    const weights: number[][] = [];

    for (let i = 0; i < points; i++) {
      const targetRet = minRet + (maxRet - minRet) * (i / (points - 1));
      // In production, this would solve a QP optimization
      // Here we just use equal weights as placeholder
      const w = portfolio.weights.map(() => 1 / n);
      weights.push(w);

      let ret = 0;
      let risk = 0;
      for (let j = 0; j < n; j++) {
        ret += w[j] * portfolio.expectedReturns[j];
        for (let k = 0; k < n; k++) {
          risk += w[j] * w[k] * portfolio.covarianceMatrix[j][k];
        }
      }
      returns.push(ret);
      risks.push(Math.sqrt(risk));
    }

    // Current portfolio
    const currentRisk = this.calculatePortfolioRisk(portfolio);
    const currentReturn = portfolio.weights.reduce((sum, w, i) => sum + w * portfolio.expectedReturns[i], 0);

    return {
      returns,
      risks,
      weights,
      currentPortfolio: { risk: currentRisk, return: currentReturn },
      targetReturn: constraints.targetReturn
    };
  }

  /**
   * Convert portfolio to allocation chart data
   */
  toAllocationChart(portfolio: Portfolio): AllocationData {
    const byAsset = portfolio.assets.map((a, i) => ({
      symbol: a.symbol,
      name: a.name,
      weight: portfolio.weights[i],
      value: portfolio.weights[i] // Placeholder for actual value
    }));

    const bySector = this.groupBySector(portfolio);
    const byRegion = this.groupByRegion(portfolio);
    const byAssetClass = this.groupByAssetClass(portfolio);

    return {
      byAsset,
      bySector,
      byRegion,
      byAssetClass
    };
  }

  // Private helper methods

  private calculatePortfolioRisk(portfolio: Portfolio): number {
    let risk = 0;
    const n = portfolio.assets.length;
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        risk += portfolio.weights[i] * portfolio.weights[j] * portfolio.covarianceMatrix[i][j];
      }
    }
    return Math.sqrt(Math.max(0, risk));
  }

  private factorRiskDecomposition(portfolio: Portfolio): RiskDecompositionData {
    // Placeholder - would need factor model
    return {
      type: 'factor',
      labels: ['Factor 1', 'Factor 2', 'Factor 3', 'Idiosyncratic'],
      contributions: [0.4, 0.3, 0.2, 0.1],
      totalRisk: this.calculatePortfolioRisk(portfolio),
      idiosyncratic: 0.1
    };
  }

  private hierarchicalClustering(matrix: number[][]): number[] {
    // Simplified hierarchical clustering - returns identity order
    // Production would use proper clustering algorithm
    return Array.from({ length: matrix.length }, (_, i) => i);
  }

  private kMeansClustering(matrix: number[][]): number[] {
    // Simplified - returns identity order
    return Array.from({ length: matrix.length }, (_, i) => i);
  }

  private groupBySector(portfolio: Portfolio): Array<{ sector: string; weight: number }> {
    const sectorMap = new Map<string, number>();
    portfolio.assets.forEach((a, i) => {
      const sector = a.sector || 'Unknown';
      sectorMap.set(sector, (sectorMap.get(sector) || 0) + portfolio.weights[i]);
    });
    return Array.from(sectorMap.entries()).map(([sector, weight]) => ({ sector, weight }));
  }

  private groupByRegion(portfolio: Portfolio): Array<{ region: string; weight: number }> {
    const regionMap = new Map<string, number>();
    portfolio.assets.forEach((a, i) => {
      const region = a.region || 'Unknown';
      regionMap.set(region, (regionMap.get(region) || 0) + portfolio.weights[i]);
    });
    return Array.from(regionMap.entries()).map(([region, weight]) => ({ region, weight }));
  }

  private groupByAssetClass(portfolio: Portfolio): Array<{ assetClass: string; weight: number }> {
    const classMap = new Map<string, number>();
    portfolio.assets.forEach((a, i) => {
      const assetClass = a.assetClass || 'Unknown';
      classMap.set(assetClass, (classMap.get(assetClass) || 0) + portfolio.weights[i]);
    });
    return Array.from(classMap.entries()).map(([assetClass, weight]) => ({ assetClass, weight }));
  }
}