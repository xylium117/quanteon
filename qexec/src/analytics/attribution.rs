//! Performance attribution analysis

use crate::types::EquityPoint;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttributionResult {
    pub total_return: f64,
    pub benchmark_return: f64,
    pub active_return: f64,
    pub allocation_effect: f64,
    pub selection_effect: f64,
    pub interaction_effect: f64,
    pub timing_effect: f64,
    pub sector_attribution: Vec<SectorAttribution>,
    pub factor_attribution: FactorAttribution,
    pub period: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectorAttribution {
    pub sector: String,
    pub portfolio_weight: f64,
    pub benchmark_weight: f64,
    pub portfolio_return: f64,
    pub benchmark_return: f64,
    pub allocation_effect: f64,
    pub selection_effect: f64,
    pub interaction_effect: f64,
    pub total_effect: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactorAttribution {
    pub factors: HashMap<String, FactorContribution>,
    pub residual: f64,
    pub r_squared: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactorContribution {
    pub factor_name: String,
    pub portfolio_exposure: f64,
    pub benchmark_exposure: f64,
    pub factor_return: f64,
    pub contribution: f64,
}

pub fn analyze(equity_curve: &[EquityPoint], _benchmark_symbol: &str) -> Option<AttributionResult> {
    // This is a simplified attribution - full implementation would need
    // sector holdings, benchmark composition, factor exposures
    // For now, return a basic framework

    if equity_curve.len() < 2 {
        return None;
    }

    let total_return = (equity_curve.last().unwrap().equity - equity_curve.first().unwrap().equity)
        / equity_curve.first().unwrap().equity;

    // Placeholder - would need actual benchmark data
    let benchmark_return = total_return * 0.8; // Placeholder
    let active_return = total_return - benchmark_return;

    Some(AttributionResult {
        total_return,
        benchmark_return,
        active_return,
        allocation_effect: 0.0,
        selection_effect: active_return,
        interaction_effect: 0.0,
        timing_effect: 0.0,
        sector_attribution: Vec::new(),
        factor_attribution: FactorAttribution {
            factors: HashMap::new(),
            residual: 0.0,
            r_squared: 0.0,
        },
        period: equity_curve.last().unwrap().timestamp - equity_curve.first().unwrap().timestamp,
    })
}

/// Brinson-Fachler attribution (sector-based)
pub fn brinson_attribution(
    portfolio_weights: &HashMap<String, f64>,
    benchmark_weights: &HashMap<String, f64>,
    portfolio_returns: &HashMap<String, f64>,
    benchmark_returns: &HashMap<String, f64>,
) -> Vec<SectorAttribution> {
    let mut result = Vec::new();
    let all_sectors: std::collections::HashSet<_> = portfolio_weights
        .keys()
        .chain(benchmark_weights.keys())
        .collect();

    for sector in all_sectors {
        let pw = *portfolio_weights.get(sector).unwrap_or(&0.0);
        let bw = *benchmark_weights.get(sector).unwrap_or(&0.0);
        let pr = *portfolio_returns.get(sector).unwrap_or(&0.0);
        let br = *benchmark_returns.get(sector).unwrap_or(&0.0);

        // Brinson-Fachler formula
        let allocation_effect =
            (pw - bw) * (br - benchmark_return(benchmark_weights, benchmark_returns));
        let selection_effect = bw * (pr - br);
        let interaction_effect = (pw - bw) * (pr - br);
        let total_effect = allocation_effect + selection_effect + interaction_effect;

        result.push(SectorAttribution {
            sector: sector.clone(),
            portfolio_weight: pw,
            benchmark_weight: bw,
            portfolio_return: pr,
            benchmark_return: br,
            allocation_effect,
            selection_effect,
            interaction_effect,
            total_effect,
        });
    }

    result
}

fn benchmark_return(weights: &HashMap<String, f64>, returns: &HashMap<String, f64>) -> f64 {
    weights
        .iter()
        .filter_map(|(s, w)| returns.get(s).map(|r| w * r))
        .sum()
}

/// Factor model attribution (e.g., Fama-French, Barra)
pub fn factor_attribution(
    portfolio_returns: &[f64],
    factor_returns: &HashMap<String, Vec<f64>>, // factor -> time series
    _risk_free_rate: f64,
) -> FactorAttribution {
    if portfolio_returns.is_empty() || factor_returns.is_empty() {
        return FactorAttribution {
            factors: HashMap::new(),
            residual: 0.0,
            r_squared: 0.0,
        };
    }

    // Simple OLS regression for each factor
    let mut factors = HashMap::new();
    let mean_port = portfolio_returns.iter().sum::<f64>() / portfolio_returns.len() as f64;
    let mut total_ss = 0.0;
    let mut explained_ss = 0.0;

    // Collect betas for computing predicted returns
    let mut betas = HashMap::new();
    let mut alphas = HashMap::new();

    for (name, f_returns) in factor_returns {
        if f_returns.len() != portfolio_returns.len() {
            continue;
        }

        // OLS: port_return = alpha + beta * factor_return
        let mean_factor = f_returns.iter().sum::<f64>() / f_returns.len() as f64;

        let mut numerator = 0.0;
        let mut denominator = 0.0;
        for i in 0..portfolio_returns.len() {
            numerator += (portfolio_returns[i] - mean_port) * (f_returns[i] - mean_factor);
            denominator += (f_returns[i] - mean_factor).powi(2);
        }

        let beta = if denominator > 0.0 {
            numerator / denominator
        } else {
            0.0
        };
        let alpha = mean_port - beta * mean_factor;

        betas.insert(name.clone(), beta);
        alphas.insert(name.clone(), alpha);

        let contribution = beta * mean_factor;

        factors.insert(
            name.clone(),
            FactorContribution {
                factor_name: name.clone(),
                portfolio_exposure: beta,
                benchmark_exposure: 0.0, // Would need benchmark
                factor_return: mean_factor,
                contribution,
            },
        );
    }

    // Calculate R-squared using predicted returns
    // For multiple factors, predicted = sum(alpha_i) + sum(beta_i * factor_i)
    // But since each factor regression is independent, we use the first factor for R-squared
    // or compute combined predicted returns
    if !betas.is_empty() {
        for i in 0..portfolio_returns.len() {
            let mut predicted = 0.0;
            for (name, beta) in &betas {
                if let Some(f_returns) = factor_returns.get(name) {
                    if let Some(alpha) = alphas.get(name) {
                        predicted += alpha + beta * f_returns[i];
                    }
                }
            }
            // Average the predictions if multiple factors
            predicted /= betas.len() as f64;
            explained_ss += (predicted - mean_port).powi(2);
        }
    }

    for r in portfolio_returns {
        total_ss += (r - mean_port).powi(2);
    }

    let r_squared = if total_ss > 0.0 {
        (explained_ss / total_ss).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let residual = mean_port - factors.values().map(|f| f.contribution).sum::<f64>();

    FactorAttribution {
        factors,
        residual,
        r_squared,
    }
}

/// Time-weighted return calculation (TWR)
pub fn time_weighted_return(
    equity_curve: &[EquityPoint],
    cash_flows: &[(DateTime<Utc>, f64)],
) -> f64 {
    if equity_curve.len() < 2 {
        return 0.0;
    }

    // Split periods at cash flows
    let mut periods = Vec::new();
    let mut start_idx = 0;
    let mut start_equity = equity_curve[0].equity;

    for (cf_time, cf_amount) in cash_flows {
        // Find the equity point at or after cash flow
        if let Some(idx) = equity_curve.iter().position(|p| p.timestamp >= *cf_time) {
            if idx > start_idx {
                let end_equity = equity_curve[idx].equity - cf_amount;
                if start_equity > 0.0 {
                    periods.push(end_equity / start_equity - 1.0);
                }
                start_equity = end_equity + cf_amount;
                start_idx = idx;
            }
        }
    }

    // Final period
    if start_idx < equity_curve.len() - 1 {
        let end_equity = equity_curve.last().unwrap().equity;
        if start_equity > 0.0 {
            periods.push(end_equity / start_equity - 1.0);
        }
    }

    // Geometric linking
    let twr = periods.iter().fold(1.0, |acc, &r| acc * (1.0 + r)) - 1.0;
    twr
}

/// Money-weighted return (IRR)
pub fn money_weighted_return(
    initial_value: f64,
    cash_flows: &[(DateTime<Utc>, f64)],
    final_value: f64,
    valuation_date: DateTime<Utc>,
) -> Option<f64> {
    // Newton-Raphson for IRR
    let mut guess: f64 = 0.1; // 10% initial guess

    for _ in 0..100 {
        let mut npv = -initial_value;
        let mut dnpv = 0.0;

        for (cf_time, cf_amount) in cash_flows {
            let years = (valuation_date - *cf_time).num_days() as f64 / 365.25;
            let discount = (1.0 + guess).powf(-years);
            npv += cf_amount * discount;
            dnpv -= cf_amount * years * (1.0 + guess).powf(-years - 1.0);
        }

        // Final value is at valuation_date, so time difference is 0
        let final_years = 0.0_f64;
        let final_discount = (1.0 + guess).powf(-final_years);
        npv += final_value * final_discount;
        dnpv -= final_value * final_years * (1.0 + guess).powf(-final_years - 1.0);

        if dnpv.abs() < 1e-10 {
            break;
        }

        let new_guess = guess - npv / dnpv;
        if (new_guess - guess).abs() < 1e-8 {
            guess = new_guess;
            break;
        }
        guess = new_guess;

        if guess <= -1.0 || guess > 10.0 {
            return None;
        }
    }

    Some(guess)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::EquityPoint;
    use chrono::Utc;
    use std::collections::HashMap;

    #[test]
    fn test_brinson_attribution() {
        let mut port_weights = HashMap::new();
        let mut bench_weights = HashMap::new();
        let mut port_returns = HashMap::new();
        let mut bench_returns = HashMap::new();

        port_weights.insert("Tech".to_string(), 0.6);
        port_weights.insert("Healthcare".to_string(), 0.4);

        bench_weights.insert("Tech".to_string(), 0.4);
        bench_weights.insert("Healthcare".to_string(), 0.6);

        port_returns.insert("Tech".to_string(), 0.20);
        port_returns.insert("Healthcare".to_string(), 0.10);

        bench_returns.insert("Tech".to_string(), 0.15);
        bench_returns.insert("Healthcare".to_string(), 0.08);

        let result =
            brinson_attribution(&port_weights, &bench_weights, &port_returns, &bench_returns);

        assert_eq!(result.len(), 2);
        // Tech overweight, Tech outperformed -> positive allocation
        let tech = result.iter().find(|s| s.sector == "Tech").unwrap();
        assert!(tech.allocation_effect > 0.0);
    }

    #[test]
    fn test_factor_attribution() {
        let port_returns = vec![0.01, 0.02, -0.01, 0.015, 0.005];
        let mut factor_returns = HashMap::new();
        factor_returns.insert(
            "Market".to_string(),
            vec![0.008, 0.015, -0.008, 0.012, 0.004],
        );

        let result = factor_attribution(&port_returns, &factor_returns, 0.02);

        assert!(result.factors.contains_key("Market"));
        assert!(result.r_squared >= 0.0 && result.r_squared <= 1.0);
    }

    #[test]
    fn test_time_weighted_return() {
        let mut equity_curve = Vec::new();
        let mut equity = 1_000_000.0;
        let cf_time = Utc::now() + chrono::Duration::days(5);

        for i in 0..10 {
            equity *= 1.01; // 1% per period
                            // Add cash flow at day 5 (after return for day 5 is applied)
            if i == 5 {
                equity += 100_000.0;
            }
            equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }

        let cash_flows = vec![(cf_time, 100_000.0)];

        let twr = time_weighted_return(&equity_curve, &cash_flows);
        // Should be close to (1.01)^10 - 1 = 0.1046 (TWR removes cash flow effect)
        assert!((twr - 0.1046).abs() < 0.02);
    }
}
