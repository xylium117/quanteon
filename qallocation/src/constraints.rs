//! Portfolio optimization constraints
//!
//! Comprehensive constraint system supporting linear, box, cardinality,
//! turnover, sector, factor exposure, transaction cost, and group constraints.

use crate::types::{
    BoxConstraints, CardinalityConstraint, Constraint, ConstraintSense, ConstraintType, DMatrix,
    DVector, FactorExposureConstraint, GroupConstraint, LinearConstraint, SectorConstraint,
    TransactionCostConstraint, TransactionCostModel, TurnoverConstraint, Weights,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// Constraint builder for fluent construction
pub struct ConstraintBuilder;

impl ConstraintBuilder {
    /// Linear equality: A * w = b
    pub fn linear_eq(a: DMatrix<f64>, b: DVector<f64>) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::LinearEquality,
            name: "linear_equality".to_string(),
            linear: Some(LinearConstraint {
                a,
                b,
                sense: ConstraintSense::Equal,
            }),
            box_constraints: None,
            cardinality: None,
            turnover: None,
            sector: None,
            factor_exposure: None,
            transaction_cost: None,
            group: None,
            custom: None,
        }
    }

    /// Linear inequality: A * w <= b
    pub fn linear_le(a: DMatrix<f64>, b: DVector<f64>) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::LinearInequality,
            name: "linear_inequality_le".to_string(),
            linear: Some(LinearConstraint {
                a,
                b,
                sense: ConstraintSense::LessEqual,
            }),
            box_constraints: None,
            cardinality: None,
            turnover: None,
            sector: None,
            factor_exposure: None,
            transaction_cost: None,
            group: None,
            custom: None,
        }
    }

    /// Linear inequality: A * w >= b
    pub fn linear_ge(a: DMatrix<f64>, b: DVector<f64>) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::LinearInequality,
            name: "linear_inequality_ge".to_string(),
            linear: Some(LinearConstraint {
                a,
                b,
                sense: ConstraintSense::GreaterEqual,
            }),
            box_constraints: None,
            cardinality: None,
            turnover: None,
            sector: None,
            factor_exposure: None,
            transaction_cost: None,
            group: None,
            custom: None,
        }
    }

    /// Box constraints: lower <= w_i <= upper
    pub fn box_constraints(lower: DVector<f64>, upper: DVector<f64>) -> Constraint {
        let n = lower.len();
        assert_eq!(
            upper.len(),
            n,
            "Lower and upper bounds must have same length"
        );
        Constraint {
            constraint_type: ConstraintType::Box,
            name: "box_constraints".to_string(),
            linear: None,
            box_constraints: Some(BoxConstraints { lower, upper }),
            cardinality: None,
            turnover: None,
            sector: None,
            factor_exposure: None,
            transaction_cost: None,
            group: None,
            custom: None,
        }
    }

    /// Long-only: w_i >= 0
    pub fn long_only(n: usize) -> Constraint {
        Self::box_constraints(
            DVector::from_element(n, 0.0),
            DVector::from_element(n, f64::INFINITY),
        )
    }

    /// Budget constraint: sum(w) = budget
    pub fn budget(n: usize, budget: f64) -> Constraint {
        let a = DMatrix::from_element(1, n, 1.0);
        let b = DVector::from_element(1, budget);
        Self::linear_eq(a, b)
    }

    /// Max weight constraint: w_i <= max
    pub fn max_weight(n: usize, max: f64) -> Constraint {
        Self::box_constraints(
            DVector::from_element(n, -f64::INFINITY),
            DVector::from_element(n, max),
        )
    }

    /// Min weight constraint: w_i >= min
    pub fn min_weight(n: usize, min: f64) -> Constraint {
        Self::box_constraints(
            DVector::from_element(n, min),
            DVector::from_element(n, f64::INFINITY),
        )
    }

    /// Weight range: min <= w_i <= max
    pub fn weight_range(n: usize, min: f64, max: f64) -> Constraint {
        Self::box_constraints(DVector::from_element(n, min), DVector::from_element(n, max))
    }

    /// Cardinality constraint
    pub fn cardinality(_n: usize, max_positions: usize, min_weight: f64) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::Cardinality,
            name: "cardinality".to_string(),
            linear: None,
            box_constraints: None,
            cardinality: Some(CardinalityConstraint {
                max_positions,
                min_weight,
                asset_indices: None,
            }),
            turnover: None,
            sector: None,
            factor_exposure: None,
            transaction_cost: None,
            group: None,
            custom: None,
        }
    }

    /// Turnover constraint
    pub fn turnover(max_turnover: f64, previous_weights: Weights) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::Turnover,
            name: "turnover".to_string(),
            linear: None,
            box_constraints: None,
            cardinality: None,
            turnover: Some(TurnoverConstraint {
                max_turnover,
                previous_weights,
                one_way: None,
            }),
            sector: None,
            factor_exposure: None,
            transaction_cost: None,
            group: None,
            custom: None,
        }
    }

    /// One-way turnover constraint
    pub fn one_way_turnover(
        max_turnover: f64,
        previous_weights: Weights,
        buy_only: bool,
    ) -> Constraint {
        let mut c = Self::turnover(max_turnover, previous_weights);
        if let Some(ref mut t) = c.turnover {
            t.one_way = Some(buy_only);
        }
        c
    }

    /// Sector constraints
    pub fn sector(
        sector_map: Vec<String>,
        min_weights: HashMap<String, f64>,
        max_weights: HashMap<String, f64>,
    ) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::Sector,
            name: "sector".to_string(),
            linear: None,
            box_constraints: None,
            cardinality: None,
            turnover: None,
            sector: Some(SectorConstraint {
                sector_map,
                min_weights,
                max_weights,
            }),
            factor_exposure: None,
            transaction_cost: None,
            group: None,
            custom: None,
        }
    }

    /// Factor exposure constraints
    pub fn factor_exposure(
        factor_loadings: DMatrix<f64>,
        target_exposures: DVector<f64>,
        tolerance: f64,
    ) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::FactorExposure,
            name: "factor_exposure".to_string(),
            linear: None,
            box_constraints: None,
            cardinality: None,
            turnover: None,
            sector: None,
            factor_exposure: Some(FactorExposureConstraint {
                factor_loadings,
                target_exposures,
                tolerance,
                exact: false,
            }),
            transaction_cost: None,
            group: None,
            custom: None,
        }
    }

    /// Exact factor exposure constraints
    pub fn exact_factor_exposure(
        factor_loadings: DMatrix<f64>,
        target_exposures: DVector<f64>,
    ) -> Constraint {
        let mut c = Self::factor_exposure(factor_loadings, target_exposures, 0.0);
        if let Some(ref mut f) = c.factor_exposure {
            f.exact = true;
        }
        c
    }

    /// Transaction cost constraints
    pub fn transaction_cost(
        max_cost: f64,
        previous_weights: Weights,
        cost_model: TransactionCostModel,
    ) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::TransactionCost,
            name: "transaction_cost".to_string(),
            linear: None,
            box_constraints: None,
            cardinality: None,
            turnover: None,
            sector: None,
            factor_exposure: None,
            transaction_cost: Some(TransactionCostConstraint {
                max_cost,
                previous_weights,
                cost_model,
            }),
            group: None,
            custom: None,
        }
    }

    /// Group constraints
    pub fn group(
        groups: Vec<String>,
        min_weights: HashMap<String, f64>,
        max_weights: HashMap<String, f64>,
        exclusive: bool,
    ) -> Constraint {
        Constraint {
            constraint_type: ConstraintType::Group,
            name: "group".to_string(),
            linear: None,
            box_constraints: None,
            cardinality: None,
            turnover: None,
            sector: None,
            factor_exposure: None,
            transaction_cost: None,
            group: Some(GroupConstraint {
                groups,
                min_weights,
                max_weights,
                exclusive,
            }),
            custom: None,
        }
    }

    /// Leverage constraint: sum(|w|) <= leverage
    pub fn leverage(n: usize, max_leverage: f64) -> Constraint {
        // Using linear constraints with auxiliary variables for absolute values
        // For each asset i: -t_i <= w_i <= t_i, sum(t) <= leverage
        // This requires 2n+1 variables - we use a simplified linear form here
        let mut a = DMatrix::zeros(2 * n + 1, n);
        let mut b = DVector::zeros(2 * n + 1);

        for i in 0..n {
            a[(i, i)] = 1.0;
            b[i] = max_leverage;
            a[(n + i, i)] = -1.0;
            b[n + i] = max_leverage;
        }
        // Sum of absolute values (simplified - needs reformulation for QP)
        for i in 0..n {
            a[(2 * n, i)] = 1.0;
        }
        b[2 * n] = max_leverage;

        Self::linear_le(a, b)
    }

    /// Net exposure constraint: sum(w) <= max_net
    pub fn net_exposure(n: usize, max_net: f64) -> Constraint {
        let a = DMatrix::from_element(1, n, 1.0);
        let b = DVector::from_element(1, max_net);
        Self::linear_le(a, b)
    }

    /// Custom constraint
    pub fn custom(
        name: String,
        constraint_type: ConstraintType,
        params: HashMap<String, serde_json::Value>,
    ) -> Constraint {
        Constraint {
            constraint_type,
            name,
            linear: None,
            box_constraints: None,
            cardinality: None,
            turnover: None,
            sector: None,
            factor_exposure: None,
            transaction_cost: None,
            group: None,
            custom: Some(params),
        }
    }
}

/// Constraint system for managing multiple constraints
pub struct ConstraintSystem {
    constraints: Vec<Constraint>,
    n_assets: usize,
}

impl ConstraintSystem {
    pub fn new(n_assets: usize) -> Self {
        Self {
            constraints: Vec::new(),
            n_assets,
        }
    }

    pub fn add(&mut self, constraint: Constraint) -> Result<(), ConstraintError> {
        self.validate(&constraint)?;
        self.constraints.push(constraint);
        Ok(())
    }

    pub fn add_all(&mut self, constraints: Vec<Constraint>) -> Result<(), ConstraintError> {
        for c in constraints {
            self.add(c)?;
        }
        Ok(())
    }

    pub fn get(&self) -> &[Constraint] {
        &self.constraints
    }

    pub fn get_by_type(&self, ctype: ConstraintType) -> Vec<&Constraint> {
        self.constraints
            .iter()
            .filter(|c| c.constraint_type == ctype)
            .collect()
    }

    fn validate(&self, constraint: &Constraint) -> Result<(), ConstraintError> {
        match &constraint.linear {
            Some(lc) => {
                if lc.a.ncols() != self.n_assets {
                    return Err(ConstraintError::DimensionMismatch {
                        expected: self.n_assets,
                        got: lc.a.ncols(),
                    });
                }
                if lc.b.len() != lc.a.nrows() {
                    return Err(ConstraintError::DimensionMismatch {
                        expected: lc.a.nrows(),
                        got: lc.b.len(),
                    });
                }
            }
            None => {}
        }

        if let Some(bc) = &constraint.box_constraints {
            if bc.lower.len() != self.n_assets || bc.upper.len() != self.n_assets {
                return Err(ConstraintError::DimensionMismatch {
                    expected: self.n_assets,
                    got: bc.lower.len().max(bc.upper.len()),
                });
            }
        }

        if let Some(cc) = &constraint.cardinality {
            if cc.max_positions > self.n_assets {
                return Err(ConstraintError::InvalidCardinality {
                    max_positions: cc.max_positions,
                    n_assets: self.n_assets,
                });
            }
        }

        if let Some(tc) = &constraint.turnover {
            if tc.previous_weights.len() != self.n_assets {
                return Err(ConstraintError::DimensionMismatch {
                    expected: self.n_assets,
                    got: tc.previous_weights.len(),
                });
            }
        }

        if let Some(sc) = &constraint.sector {
            if sc.sector_map.len() != self.n_assets {
                return Err(ConstraintError::DimensionMismatch {
                    expected: self.n_assets,
                    got: sc.sector_map.len(),
                });
            }
        }

        if let Some(fec) = &constraint.factor_exposure {
            if fec.factor_loadings.ncols() != fec.target_exposures.len() {
                return Err(ConstraintError::DimensionMismatch {
                    expected: fec.target_exposures.len(),
                    got: fec.factor_loadings.ncols(),
                });
            }
            if fec.factor_loadings.nrows() != self.n_assets {
                return Err(ConstraintError::DimensionMismatch {
                    expected: self.n_assets,
                    got: fec.factor_loadings.nrows(),
                });
            }
        }

        if let Some(tcc) = &constraint.transaction_cost {
            if tcc.previous_weights.len() != self.n_assets {
                return Err(ConstraintError::DimensionMismatch {
                    expected: self.n_assets,
                    got: tcc.previous_weights.len(),
                });
            }
        }

        if let Some(gc) = &constraint.group {
            if gc.groups.len() != self.n_assets {
                return Err(ConstraintError::DimensionMismatch {
                    expected: self.n_assets,
                    got: gc.groups.len(),
                });
            }
        }

        Ok(())
    }

    /// Convert constraints to standard QP form: A * w <= b, A_eq * w = b_eq
    pub fn to_qp_form(&self) -> QPConstraints {
        let mut a_ineq = Vec::new();
        let mut b_ineq = Vec::new();
        let mut a_eq = Vec::new();
        let mut b_eq = Vec::new();

        for c in &self.constraints {
            if let Some(lc) = &c.linear {
                match lc.sense {
                    ConstraintSense::Equal => {
                        a_eq.push(lc.a.clone());
                        b_eq.push(lc.b.clone());
                    }
                    ConstraintSense::LessEqual => {
                        a_ineq.push(lc.a.clone());
                        b_ineq.push(lc.b.clone());
                    }
                    ConstraintSense::GreaterEqual => {
                        // Convert >= to <= by multiplying by -1
                        a_ineq.push(-lc.a.clone());
                        b_ineq.push(-lc.b.clone());
                    }
                }
            }

            // Box constraints as linear inequalities
            if let Some(bc) = &c.box_constraints {
                let n = bc.lower.len();
                for i in 0..n {
                    if bc.lower[i] > -f64::INFINITY {
                        let mut row = DMatrix::zeros(1, n);
                        row[(0, i)] = -1.0;
                        a_ineq.push(row);
                        b_ineq.push(DVector::from_element(1, -bc.lower[i]));
                    }
                    if bc.upper[i] < f64::INFINITY {
                        let mut row = DMatrix::zeros(1, n);
                        row[(0, i)] = 1.0;
                        a_ineq.push(row);
                        b_ineq.push(DVector::from_element(1, bc.upper[i]));
                    }
                }
            }
        }

        let a_ineq = if a_ineq.is_empty() {
            DMatrix::zeros(0, self.n_assets)
        } else {
            DMatrix::from_rows(&a_ineq.iter().map(|m| m.row(0)).collect::<Vec<_>>())
        };
        let b_ineq = if b_ineq.is_empty() {
            DVector::zeros(0)
        } else {
            let vals: Vec<f64> = b_ineq.iter().flat_map(|v| v.iter().cloned()).collect();
            DVector::from_iterator(vals.len(), vals)
        };
        let a_eq = if a_eq.is_empty() {
            DMatrix::zeros(0, self.n_assets)
        } else {
            DMatrix::from_rows(&a_eq.iter().map(|m| m.row(0)).collect::<Vec<_>>())
        };
        let b_eq = if b_eq.is_empty() {
            DVector::zeros(0)
        } else {
            let vals: Vec<f64> = b_eq.iter().flat_map(|v| v.iter().cloned()).collect();
            DVector::from_iterator(vals.len(), vals)
        };

        QPConstraints {
            a_ineq,
            b_ineq,
            a_eq,
            b_eq,
        }
    }

    /// Check constraint violations for a given weight vector
    pub fn check_violations(&self, weights: &Weights) -> Vec<ConstraintViolation> {
        let mut violations = Vec::new();

        for c in &self.constraints {
            if let Some(lc) = &c.linear {
                let lhs = &lc.a * weights;
                let violations_vec = match lc.sense {
                    ConstraintSense::Equal => (lhs - &lc.b).abs(),
                    ConstraintSense::LessEqual => (lhs - &lc.b).map(|x| x.max(0.0)),
                    ConstraintSense::GreaterEqual => (&lc.b - lhs).map(|x| x.max(0.0)),
                };
                for (i, &v) in violations_vec.iter().enumerate() {
                    if v > 1e-8 {
                        violations.push(ConstraintViolation {
                            constraint_name: c.name.clone(),
                            constraint_type: c.constraint_type,
                            row: i,
                            violation: v,
                        });
                    }
                }
            }

            if let Some(bc) = &c.box_constraints {
                for i in 0..self.n_assets {
                    if weights[i] < bc.lower[i] - 1e-8 {
                        violations.push(ConstraintViolation {
                            constraint_name: c.name.clone(),
                            constraint_type: c.constraint_type,
                            row: i,
                            violation: bc.lower[i] - weights[i],
                        });
                    }
                    if weights[i] > bc.upper[i] + 1e-8 {
                        violations.push(ConstraintViolation {
                            constraint_name: c.name.clone(),
                            constraint_type: c.constraint_type,
                            row: i,
                            violation: weights[i] - bc.upper[i],
                        });
                    }
                }
            }
        }

        violations
    }
}

/// QP form constraints
#[derive(Debug, Clone)]
pub struct QPConstraints {
    pub a_ineq: DMatrix<f64>,
    pub b_ineq: DVector<f64>,
    pub a_eq: DMatrix<f64>,
    pub b_eq: DVector<f64>,
}

/// Constraint violation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstraintViolation {
    pub constraint_name: String,
    pub constraint_type: ConstraintType,
    pub row: usize,
    pub violation: f64,
}

/// Constraint errors
#[derive(Debug, Error)]
pub enum ConstraintError {
    #[error("Dimension mismatch: expected {expected}, got {got}")]
    DimensionMismatch { expected: usize, got: usize },
    #[error("Invalid cardinality: max_positions={max_positions} > n_assets={n_assets}")]
    InvalidCardinality {
        max_positions: usize,
        n_assets: usize,
    },
    #[error("Incompatible constraints: {0}")]
    Incompatible(String),
    #[error("Invalid constraint configuration: {0}")]
    InvalidConfig(String),
}

/// Linear constraint utilities
pub mod utils {
    use super::*;
    use nalgebra::{DMatrix, DVector};

    /// Create equality constraint for sum of weights
    pub fn sum_to_one(n: usize) -> LinearConstraint {
        LinearConstraint {
            a: DMatrix::from_element(1, n, 1.0),
            b: DVector::from_element(1, 1.0),
            sense: ConstraintSense::Equal,
        }
    }

    /// Create equality constraint for sum of weights = target
    pub fn sum_to(n: usize, target: f64) -> LinearConstraint {
        LinearConstraint {
            a: DMatrix::from_element(1, n, 1.0),
            b: DVector::from_element(1, target),
            sense: ConstraintSense::Equal,
        }
    }

    /// Create inequality for net long exposure
    pub fn max_net_long(n: usize, max: f64) -> LinearConstraint {
        LinearConstraint {
            a: DMatrix::from_element(1, n, 1.0),
            b: DVector::from_element(1, max),
            sense: ConstraintSense::LessEqual,
        }
    }

    /// Create inequality for net short exposure
    pub fn max_net_short(n: usize, max: f64) -> LinearConstraint {
        LinearConstraint {
            a: DMatrix::from_element(1, n, -1.0),
            b: DVector::from_element(1, max),
            sense: ConstraintSense::LessEqual,
        }
    }

    /// Create sector constraint matrix
    pub fn sector_matrix(sector_map: &[String]) -> (DMatrix<f64>, Vec<String>) {
        let mut sectors: Vec<String> = sector_map.iter().cloned().collect();
        sectors.sort();
        sectors.dedup();

        let n_assets = sector_map.len();
        let n_sectors = sectors.len();
        let mut a = DMatrix::zeros(n_sectors, n_assets);

        for (i, sector) in sector_map.iter().enumerate() {
            let s_idx = sectors.iter().position(|s| s == sector).unwrap();
            a[(s_idx, i)] = 1.0;
        }

        (a, sectors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{DMatrix, DVector};
    use std::collections::HashMap;

    #[test]
    fn test_box_constraints() {
        let c = ConstraintBuilder::box_constraints(
            DVector::from_vec(vec![0.0, 0.0]),
            DVector::from_vec(vec![0.5, 0.5]),
        );
        assert_eq!(c.constraint_type, ConstraintType::Box);
        assert!(c.box_constraints.is_some());
    }

    #[test]
    fn test_long_only() {
        let c = ConstraintBuilder::long_only(3);
        assert_eq!(c.constraint_type, ConstraintType::Box);
        let bc = c.box_constraints.unwrap();
        assert_eq!(bc.lower, DVector::from_vec(vec![0.0, 0.0, 0.0]));
        assert!(bc.upper.iter().all(|&x| x == f64::INFINITY));
    }

    #[test]
    fn test_budget() {
        let c = ConstraintBuilder::budget(3, 1.0);
        assert_eq!(c.constraint_type, ConstraintType::LinearEquality);
        let lc = c.linear.unwrap();
        assert_eq!(lc.a.nrows(), 1);
        assert_eq!(lc.a.ncols(), 3);
        assert_eq!(lc.b[0], 1.0);
    }

    #[test]
    fn test_cardinality() {
        let c = ConstraintBuilder::cardinality(10, 5, 0.01);
        assert_eq!(c.constraint_type, ConstraintType::Cardinality);
        let cc = c.cardinality.unwrap();
        assert_eq!(cc.max_positions, 5);
        assert_eq!(cc.min_weight, 0.01);
    }

    #[test]
    fn test_turnover() {
        let prev = DVector::from_vec(vec![0.3, 0.3, 0.4]);
        let c = ConstraintBuilder::turnover(0.2, prev.clone());
        assert_eq!(c.constraint_type, ConstraintType::Turnover);
        let tc = c.turnover.unwrap();
        assert_eq!(tc.max_turnover, 0.2);
        assert_eq!(tc.previous_weights, prev);
    }

    #[test]
    fn test_sector() {
        let sector_map = vec!["Tech".to_string(), "Tech".to_string(), "Health".to_string()];
        let mut min_w = HashMap::new();
        let mut max_w = HashMap::new();
        min_w.insert("Tech".to_string(), 0.2);
        max_w.insert("Tech".to_string(), 0.6);

        let c = ConstraintBuilder::sector(sector_map.clone(), min_w, max_w);
        assert_eq!(c.constraint_type, ConstraintType::Sector);
        let sc = c.sector.unwrap();
        assert_eq!(sc.sector_map, sector_map);
    }

    #[test]
    fn test_factor_exposure() {
        let loadings = DMatrix::from_row_slice(3, 2, &[1.0, 0.5, 0.8, 0.3, 0.2, 0.9]);
        let targets = DVector::from_vec(vec![0.5, 0.3]);
        let c = ConstraintBuilder::factor_exposure(loadings.clone(), targets.clone(), 0.05);
        assert_eq!(c.constraint_type, ConstraintType::FactorExposure);
        let fec = c.factor_exposure.unwrap();
        assert_eq!(fec.factor_loadings, loadings);
        assert_eq!(fec.target_exposures, targets);
        assert_eq!(fec.tolerance, 0.05);
    }

    #[test]
    fn test_constraint_system() {
        let mut sys = ConstraintSystem::new(3);
        sys.add(ConstraintBuilder::long_only(3)).unwrap();
        sys.add(ConstraintBuilder::budget(3, 1.0)).unwrap();

        let qp = sys.to_qp_form();
        assert_eq!(qp.a_eq.nrows(), 1);
        assert_eq!(qp.a_ineq.nrows(), 3); // 3 lower bounds

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let violations = sys.check_violations(&weights);
        assert!(violations.is_empty());
    }

    #[test]
    fn test_violations() {
        let mut sys = ConstraintSystem::new(3);
        sys.add(ConstraintBuilder::long_only(3)).unwrap();

        let weights = DVector::from_vec(vec![-0.1, 0.5, 0.5]);
        let violations = sys.check_violations(&weights);
        assert_eq!(violations.len(), 1);
        assert!(violations[0].violation > 0.0);
    }
}
