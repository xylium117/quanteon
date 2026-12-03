#![allow(unused_crate_dependencies)]

use std::sync::Arc;

use qalibrate::estimators::mle::gradients::check_gradient;
use qalibrate::estimators::mle::profile::compute_profile_likelihood;
use qalibrate::models::Garch11;
use qalibrate::optimization::OptimizationConfig;
use qalibrate::{
    CalibrationData, CalibrationModel, CalibrationObjective, CalibrationProblem, ConvergenceStatus,
    MLEEstimator, Parameter, ParameterSpace, SimulationModel, SolverKind,
};
use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};

struct NormalModel;

impl CalibrationModel for NormalModel {
    fn name(&self) -> &'static str {
        "normal"
    }
    fn description(&self) -> &'static str {
        "Univariate Normal(mu, sigma)"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::free("mu", 0.0),
            Parameter::positive("sigma", 1.0),
        ])
        .unwrap()
    }
    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> qalibrate::Result<f64> {
        let xs = data.as_univariate()?;
        let (mu, sig) = (params[0], params[1]);
        let d = Normal::new(mu, sig).unwrap();
        Ok(-xs.iter().map(|&x| d.log_pdf(x)).sum::<f64>())
    }
}

#[test]
fn test_mle_normal_recovery_gradient_profile_and_multistart() {
    let mut rng = Pcg64::seed_from_u64(123);
    let true_dist = Normal::new(2.5, 1.2).unwrap();
    let samples: Vec<f64> = (0..400).map(|_| true_dist.sample(&mut rng)).collect();

    let model = Arc::new(NormalModel);
    let problem = CalibrationProblem::new(model, CalibrationData::univariate(samples)).unwrap();

    // Gradient check
    let p_test = [1.8, 1.5];
    let num_grad =
        qalibrate::estimators::mle::gradients::central_difference_gradient(&p_test, |x| {
            problem.evaluate(x)
        })
        .unwrap();
    let rel_err = check_gradient(&p_test, &num_grad, |x| problem.evaluate(x)).unwrap();
    assert!(rel_err < 1e-10);

    // Multi-start BFGS MLE
    let res = MLEEstimator::new()
        .with_solver(SolverKind::Bfgs)
        .with_multi_starts(3)
        .estimate(&problem)
        .unwrap();
    assert_eq!(res.status, ConvergenceStatus::Converged);
    let mu_hat = res.get("mu").unwrap();
    let sig_hat = res.get("sigma").unwrap();
    assert!((mu_hat - 2.5).abs() < 0.2, "mu_hat={mu_hat}");
    assert!((sig_hat - 1.2).abs() < 0.2, "sig_hat={sig_hat}");
    assert!(res.uncertainty.is_some());
    assert!(res.information_criteria.as_ref().unwrap().aic.is_some());

    // Profile likelihood for mu
    let grid: Vec<f64> = (0..11).map(|i| mu_hat - 0.3 + 0.06 * i as f64).collect();
    let prof = compute_profile_likelihood(
        &problem,
        "mu",
        &res.parameter_values(),
        &grid,
        &OptimizationConfig::default(),
    )
    .unwrap();
    assert!(prof.ci_95.is_some());

    // JSON round-trip
    let json = res.to_json().unwrap();
    let back = qalibrate::CalibrationResult::from_json(&json).unwrap();
    assert_eq!(back.model_name, "normal");
}

#[test]
fn test_garch11_mle_recovery() {
    let garch = Arc::new(Garch11);
    let true_params = [2e-5, 0.09, 0.86];
    let sim = garch.simulate(&true_params, 800, 42).unwrap();
    let problem = CalibrationProblem::new(garch, CalibrationData::univariate(sim)).unwrap();
    let res = MLEEstimator::new().estimate(&problem).unwrap();
    let alpha = res.get("alpha").unwrap();
    let beta = res.get("beta").unwrap();
    assert!(alpha > 0.0 && beta > 0.0 && alpha + beta < 1.0);
}
