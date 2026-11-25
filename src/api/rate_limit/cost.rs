use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Cost model for rate limiting
#[derive(Debug, Clone, Default)]
pub struct CostModel {
    pub endpoint_costs: HashMap<String, EndpointCost>,
    pub default_cost: u32,
    pub scope_multipliers: HashMap<String, f64>,
    pub dynamic_pricing: Option<DynamicPricing>,
}

/// Endpoint cost configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointCost {
    pub path_pattern: String,
    pub base_cost: u32,
    pub cost_factors: Vec<CostFactor>,
    pub max_cost: Option<u32>,
}

/// Cost factor for dynamic cost calculation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostFactor {
    pub factor_type: CostFactorType,
    pub weight: f64,
}

/// Types of cost factors
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostFactorType {
    RequestSize,
    ResponseSize,
    ComputeComplexity,
    DataVolume,
    Priority,
    UserTier,
}

/// Dynamic pricing configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DynamicPricing {
    pub enabled: bool,
    pub base_price_per_token: f64,
    pub peak_multiplier: f64,
    pub off_peak_multiplier: f64,
    pub peak_hours: Vec<PeakHour>,
    pub currency: String,
}

/// Peak hour definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeakHour {
    pub start_hour: u8, // 0-23
    pub end_hour: u8,   // 0-23
    pub days: Vec<u8>,  // 0=Sunday, 1=Monday, ...
    pub multiplier: f64,
}

impl CostModel {
    pub fn new() -> Self {
        let mut model = Self::default();
        model.initialize_defaults();
        model
    }

    fn initialize_defaults(&mut self) {
        // Default endpoint costs
        self.endpoint_costs.insert("distributions".to_string(), EndpointCost {
            path_pattern: "/distributions".to_string(),
            base_cost: 1,
            cost_factors: vec![],
            max_cost: None,
        });

        self.endpoint_costs.insert("distributions_fit".to_string(), EndpointCost {
            path_pattern: "/distributions/*/fit".to_string(),
            base_cost: 10,
            cost_factors: vec![
                CostFactor { factor_type: CostFactorType::DataVolume, weight: 0.1 },
                CostFactor { factor_type: CostFactorType::ComputeComplexity, weight: 0.5 },
            ],
            max_cost: Some(100),
        });

        self.endpoint_costs.insert("compute_monte_carlo".to_string(), EndpointCost {
            path_pattern: "/compute/monte-carlo".to_string(),
            base_cost: 100,
            cost_factors: vec![
                CostFactor { factor_type: CostFactorType::ComputeComplexity, weight: 1.0 },
                CostFactor { factor_type: CostFactorType::DataVolume, weight: 0.5 },
            ],
            max_cost: Some(1000),
        });

        self.endpoint_costs.insert("portfolio_optimize".to_string(), EndpointCost {
            path_pattern: "/portfolio/optimize".to_string(),
            base_cost: 50,
            cost_factors: vec![
                CostFactor { factor_type: CostFactorType::ComputeComplexity, weight: 0.8 },
            ],
            max_cost: Some(500),
        });

        self.endpoint_costs.insert("portfolio_backtest".to_string(), EndpointCost {
            path_pattern: "/portfolio/backtest".to_string(),
            base_cost: 100,
            cost_factors: vec![
                CostFactor { factor_type: CostFactorType::ComputeComplexity, weight: 1.0 },
                CostFactor { factor_type: CostFactorType::DataVolume, weight: 0.3 },
            ],
            max_cost: Some(2000),
        });

        self.endpoint_costs.insert("calibration".to_string(), EndpointCost {
            path_pattern: "/calibration".to_string(),
            base_cost: 100,
            cost_factors: vec![
                CostFactor { factor_type: CostFactorType::ComputeComplexity, weight: 1.0 },
                CostFactor { factor_type: CostFactorType::DataVolume, weight: 0.5 },
            ],
            max_cost: Some(2000),
        });

        self.endpoint_costs.insert("data_bars".to_string(), EndpointCost {
            path_pattern: "/data/bars".to_string(),
            base_cost: 5,
            cost_factors: vec![
                CostFactor { factor_type: CostFactorType::DataVolume, weight: 0.2 },
            ],
            max_cost: Some(100),
        });

        self.endpoint_costs.insert("data_ticks".to_string(), EndpointCost {
            path_pattern: "/data/ticks".to_string(),
            base_cost: 10,
            cost_factors: vec![
                CostFactor { factor_type: CostFactorType::DataVolume, weight: 0.3 },
            ],
            max_cost: Some(200),
        });

        self.endpoint_costs.insert("viz_render".to_string(), EndpointCost {
            path_pattern: "/viz/render".to_string(),
            base_cost: 10,
            cost_factors: vec![
                CostFactor { factor_type: CostFactorType::ComputeComplexity, weight: 0.5 },
                CostFactor { factor_type: CostFactorType::ResponseSize, weight: 0.3 },
            ],
            max_cost: Some(100),
        });

        // Default scope multipliers
        self.scope_multipliers.insert("read".to_string(), 1.0);
        self.scope_multipliers.insert("write".to_string(), 2.0);
        self.scope_multipliers.insert("admin".to_string(), 0.5); // Admin gets discount
        self.scope_multipliers.insert("premium".to_string(), 0.5); // Premium users get discount

        self.default_cost = 1;
    }

    /// Calculate cost for a request
    pub fn calculate_cost(&self, path: &str, method: &str, context: &CostContext) -> u32 {
        // Find matching endpoint cost
        let endpoint_cost = self.find_endpoint_cost(path, method);
        let base_cost = endpoint_cost.base_cost;

        // Apply cost factors
        let mut total_cost = base_cost as f64;

        for factor in &endpoint_cost.cost_factors {
            let factor_value = self.get_factor_value(&factor.factor_type, context);
            total_cost += factor_value * factor.weight;
        }

        // Apply scope multiplier
        if let Some(scope) = &context.scope {
            if let Some(multiplier) = self.scope_multipliers.get(scope) {
                total_cost *= multiplier;
            }
        }

        // Apply dynamic pricing
        if let Some(pricing) = &self.dynamic_pricing {
            if pricing.enabled {
                total_cost *= self.get_dynamic_multiplier(pricing);
            }
        }

        // Apply max cost cap
        let final_cost = total_cost.ceil() as u32;
        if let Some(max) = endpoint_cost.max_cost {
            final_cost.min(max)
        } else {
            final_cost
        }
    }

    fn find_endpoint_cost(&self, path: &str, method: &str) -> &EndpointCost {
        // Exact match first
        for cost in self.endpoint_costs.values() {
            if self.path_matches(path, &cost.path_pattern) {
                return cost;
            }
        }

        // Return default
        static DEFAULT: EndpointCost = EndpointCost {
            path_pattern: "*".to_string(),
            base_cost: 1,
            cost_factors: vec![],
            max_cost: None,
        };
        &DEFAULT
    }

    fn path_matches(&self, path: &str, pattern: &str) -> bool {
        if pattern == "*" {
            return true;
        }

        if pattern.ends_with('*') {
            let prefix = &pattern[..pattern.len() - 1];
            return path.starts_with(prefix);
        }

        // Simple pattern matching with wildcards
        let pattern_parts: Vec<&str> = pattern.split('*').collect();
        if pattern_parts.len() == 1 {
            return path == pattern;
        }

        let mut path_idx = 0;
        for (i, part) in pattern_parts.iter().enumerate() {
            if part.is_empty() {
                continue;
            }
            if i == 0 {
                if !path.starts_with(part) {
                    return false;
                }
                path_idx = part.len();
            } else if i == pattern_parts.len() - 1 {
                if !path[path_idx..].ends_with(part) {
                    return false;
                }
            } else {
                if let Some(idx) = path[path_idx..].find(part) {
                    path_idx += idx + part.len();
                } else {
                    return false;
                }
            }
        }
        true
    }

    fn get_factor_value(&self, factor_type: &CostFactorType, context: &CostContext) -> f64 {
        match factor_type {
            CostFactorType::RequestSize => context.request_size as f64 / 1024.0, // KB
            CostFactorType::ResponseSize => context.estimated_response_size as f64 / 1024.0,
            CostFactorType::ComputeComplexity => context.compute_complexity,
            CostFactorType::DataVolume => context.data_volume as f64,
            CostFactorType::Priority => match context.priority {
                RequestPriority::Low => 0.5,
                RequestPriority::Normal => 1.0,
                RequestPriority::High => 2.0,
                RequestPriority::Critical => 5.0,
            },
            CostFactorType::UserTier => match context.user_tier {
                UserTier::Free => 1.0,
                UserTier::Basic => 0.8,
                UserTier::Pro => 0.5,
                UserTier::Enterprise => 0.3,
            },
        }
    }

    fn get_dynamic_multiplier(&self, pricing: &DynamicPricing) -> f64 {
        let now = chrono::Utc::now();
        let hour = now.hour() as u8;
        let weekday = now.weekday().num_days_from_sunday() as u8;

        for peak in &pricing.peak_hours {
            if peak.days.contains(&weekday) && hour >= peak.start_hour && hour < peak.end_hour {
                return peak.multiplier;
            }
        }

        // Check if it's peak hours (default: 9am-6pm weekdays)
        if weekday >= 1 && weekday <= 5 && hour >= 9 && hour < 18 {
            pricing.peak_multiplier
        } else {
            pricing.off_peak_multiplier
        }
    }
}

/// Context for cost calculation
#[derive(Debug, Clone, Default)]
pub struct CostContext {
    pub request_size: usize,
    pub estimated_response_size: usize,
    pub compute_complexity: f64,
    pub data_volume: u64,
    pub priority: RequestPriority,
    pub user_tier: UserTier,
    pub scope: Option<String>,
    pub endpoint_params: HashMap<String, String>,
}

/// Request priority
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestPriority {
    Low,
    Normal,
    High,
    Critical,
}

/// User tier
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserTier {
    Free,
    Basic,
    Pro,
    Enterprise,
}

/// Cost calculator for specific operations
pub struct CostCalculator {
    model: Arc<CostModel>,
}

impl CostCalculator {
    pub fn new(model: Arc<CostModel>) -> Self {
        Self { model }
    }

    /// Calculate cost for Monte Carlo simulation
    pub fn monte_carlo_cost(&self, n_paths: usize, n_steps: usize, model_complexity: f64) -> u32 {
        let complexity = (n_paths as f64 * n_steps as f64 * model_complexity).log10().max(1.0);
        let context = CostContext {
            compute_complexity: complexity,
            data_volume: (n_paths * n_steps) as u64,
            ..Default::default()
        };
        self.model.calculate_cost("/compute/monte-carlo", "POST", &context)
    }

    /// Calculate cost for portfolio optimization
    pub fn portfolio_optimization_cost(&self, n_assets: usize, method_complexity: f64) -> u32 {
        let complexity = (n_assets as f64 * method_complexity).log10().max(1.0);
        let context = CostContext {
            compute_complexity: complexity,
            data_volume: n_assets as u64,
            ..Default::default()
        };
        self.model.calculate_cost("/portfolio/optimize", "POST", &context)
    }

    /// Calculate cost for calibration
    pub fn calibration_cost(&self, n_options: usize, method_complexity: f64, n_iterations: usize) -> u32 {
        let complexity = (n_options as f64 * method_complexity * n_iterations as f64).log10().max(1.0);
        let context = CostContext {
            compute_complexity: complexity,
            data_volume: n_options as u64,
            ..Default::default()
        };
        self.model.calculate_cost("/calibration", "POST", &context)
    }

    /// Calculate cost for data retrieval
    pub fn data_retrieval_cost(&self, n_symbols: usize, n_bars: usize, is_ticks: bool) -> u32 {
        let path = if is_ticks { "/data/ticks" } else { "/data/bars" };
        let context = CostContext {
            data_volume: (n_symbols * n_bars) as u64,
            ..Default::default()
        };
        self.model.calculate_cost(path, "GET", &context)
    }

    /// Calculate cost for visualization
    pub fn visualization_cost(&self, data_points: usize, format: &str) -> u32 {
        let complexity = (data_points as f64).log10().max(1.0);
        let response_size = match format {
            "png" | "pdf" => data_points * 10, // Estimate
            "svg" => data_points * 50,
            _ => data_points * 2, // JSON
        };
        let context = CostContext {
            compute_complexity: complexity,
            estimated_response_size: response_size,
            ..Default::default()
        };
        self.model.calculate_cost("/viz/render", "POST", &context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cost_model_defaults() {
        let model = CostModel::new();
        assert_eq!(model.default_cost, 1);
        assert!(model.endpoint_costs.contains_key("distributions"));
        assert!(model.endpoint_costs.contains_key("compute_monte_carlo"));
    }

    #[test]
    fn test_path_matching() {
        let model = CostModel::new();
        assert!(model.path_matches("/api/v1/distributions", "/distributions*"));
        assert!(model.path_matches("/api/v1/distributions/123/fit", "/distributions/*/fit"));
        assert!(!model.path_matches("/api/v1/portfolio", "/distributions*"));
    }

    #[test]
    fn test_cost_calculation() {
        let model = Arc::new(CostModel::new());
        let calculator = CostCalculator::new(model);

        // Monte Carlo with 100k paths, 252 steps
        let cost = calculator.monte_carlo_cost(100_000, 252, 1.0);
        assert!(cost > 100); // Should be expensive

        // Small data request
        let cost = calculator.data_retrieval_cost(1, 100, false);
        assert!(cost <= 10); // Should be cheap
    }
}