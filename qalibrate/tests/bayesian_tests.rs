#![allow(unused_crate_dependencies)]

use std::sync::Arc;

use qalibrate::{
    BayesianEstimator, BayesianSampler, CalibrationData, CalibrationModel, CalibrationObjective,
    CalibrationProblem, Parameter, ParameterSpace, PriorSpec,
};
use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};

/// Conjugate Normal-Normal model with known sigma = 1.0:
/// Prior: mu ~ N(0, 10), Likelihood: y_i ~ N(mu, 1)
struct ConjugateMeanModel;

impl CalibrationModel for ConjugateMeanModel {
    fn name(&self) -> &'static str {
        "normal_mean"
    }
    fn description(&self) -> &'static str {
        "Known-variance Normal mean model"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![Parameter::free("mu", 0.0).with_prior(
            PriorSpec::Normal {
                mean: 0.0,
                std: 10.0,
            },
        )])
        .unwrap()
    }
    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> qalibrate::Result<f64> {
        let xs = data.as_univariate()?;
        let d = Normal::new(params[0], 1.0).unwrap();
        Ok(-xs.iter().map(|&x| d.log_pdf(x)).sum::<f64>())
    }
}

#[test]
fn test_bayesian_nuts_hmc_and_advi_analytic_posterior() {
    let mut rng = Pcg64::seed_from_u64(77);
    let true_d = Normal::new(3.0, 1.0).unwrap();
    let samples: Vec<f64> = (0..100).map(|_| true_d.sample(&mut rng)).collect();
    let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
    // Analytic posterior mean: (n * sample_mean) / (n + 1/100)
    let analytic_mean = (100.0 * sample_mean) / (100.0 + 0.01);

    let model = Arc::new(ConjugateMeanModel);
    let problem = CalibrationProblem::new(model, CalibrationData::univariate(samples)).unwrap();

    // NUTS
    let nuts_res = BayesianEstimator::new()
        .with_sampler(BayesianSampler::Nuts)
        .with_chains(2)
        .with_warmup(200)
        .with_draws(400)
        .estimate(&problem)
        .unwrap();
    let post = nuts_res.posterior.as_ref().unwrap();
    assert!((post.parameter_summaries[0].mean - analytic_mean).abs() < 0.25);
    assert!(post.parameter_summaries[0].r_hat.unwrap() < 1.1);
    assert!(post.parameter_summaries[0].ess_bulk.unwrap() > 20.0);

    // HMC
    let hmc_res = BayesianEstimator::new()
        .with_sampler(BayesianSampler::Hmc)
        .with_chains(2)
        .with_warmup(200)
        .with_draws(300)
        .estimate(&problem)
        .unwrap();
    assert!((hmc_res.get("mu").unwrap() - analytic_mean).abs() < 0.35);

    // ADVI
    let advi_res = BayesianEstimator::new()
        .with_sampler(BayesianSampler::Advi)
        .with_warmup(150)
        .with_draws(500)
        .estimate(&problem)
        .unwrap();
    assert!((advi_res.get("mu").unwrap() - analytic_mean).abs() < 0.35);
}
