#![allow(unused_crate_dependencies)]

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use qalibrate::models::{Garch11, NelsonSiegelModel, TermStructureModel};
use qalibrate::{
    BayesianEstimator, CalibrationData, CalibrationProblem, MLEEstimator, SimulationModel,
    YieldObservation,
};

fn bench<F: FnMut()>(name: &str, iters: usize, mut f: F) {
    for _ in 0..2 {
        f();
    }
    let t0 = Instant::now();
    for _ in 0..iters {
        f();
    }
    let us = t0.elapsed().as_secs_f64() * 1e6 / iters as f64;
    println!("{name:<30} {iters:>4} iters | {us:>10.2} us/iter");
}

fn main() {
    let garch = Arc::new(Garch11);
    let sim = garch.simulate(&[2e-5, 0.09, 0.86], 500, 42).unwrap();
    let g_prob = CalibrationProblem::new(garch, CalibrationData::univariate(sim)).unwrap();

    bench("garch11_mle_500", 10, || {
        let r = MLEEstimator::new().estimate(black_box(&g_prob)).unwrap();
        black_box(r);
    });

    let ns = Arc::new(NelsonSiegelModel);
    let yc: Vec<YieldObservation> = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0]
        .iter()
        .map(|&m| YieldObservation {
            maturity: m,
            rate: ns.zero_rate(&[0.045, -0.015, 0.01, 1.8], m),
            weight: 1.0,
        })
        .collect();
    let ns_prob = CalibrationProblem::new(ns, CalibrationData::yield_curve(yc)).unwrap();

    bench("nelson_siegel_mle", 20, || {
        let r = MLEEstimator::new().estimate(black_box(&ns_prob)).unwrap();
        black_box(r);
    });

    bench("garch11_nuts_2x100", 3, || {
        let r = BayesianEstimator::new()
            .with_chains(2)
            .with_warmup(50)
            .with_draws(100)
            .estimate(black_box(&g_prob))
            .unwrap();
        black_box(r);
    });
}
