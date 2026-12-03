#![allow(unused_crate_dependencies)]

use std::sync::Arc;

use qalibrate::models::{
    BatesModel, BivariateCopula, ClaytonCopula, Egarch11, Figarch, FrankCopula, GaussianCopula,
    GjrGarch11, GumbelCopula, HarRv, HestonModel, HjmModel, KouJumpDiffusion, MertonJumpDiffusion,
    NelsonSiegelModel, RoughVolatilityModel, SabrModel, SmithWilsonModel, StudentTCopula,
    SvenssonModel, TermStructureModel, ThreeHalvesModel, VineCopula,
};
use qalibrate::{
    CalibrationData, CalibrationModel, CalibrationObjective, CalibrationProblem,
    CharacteristicFunctionModel, MLEEstimator, OptionObservation, PricingModel, SimulationModel,
    SolverKind, YieldObservation,
};

#[test]
fn test_volatility_and_sv_models() {
    let returns = vec![
        0.01, -0.02, 0.015, -0.005, 0.02, -0.012, 0.008, -0.018, 0.01, 0.005,
    ];
    let data = CalibrationData::univariate(returns);
    for m in [
        Arc::new(Egarch11) as Arc<dyn CalibrationModel>,
        Arc::new(GjrGarch11),
        Arc::new(Figarch::default()),
    ] {
        let p = m.parameter_space().initial_values();
        let obj = m
            .objective(&p, &data, CalibrationObjective::NegativeLogLikelihood)
            .unwrap();
        assert!(obj.is_finite());
    }

    let rv: Vec<f64> = (0..40)
        .map(|i| 0.0002 + 0.00005 * (i as f64 * 0.3).sin())
        .collect();
    let har = HarRv;
    let hp = har.parameter_space().initial_values();
    assert!(har
        .objective(
            &hp,
            &CalibrationData::RealizedVolatility {
                rv,
                timestamps_ms: None
            },
            CalibrationObjective::LeastSquares
        )
        .unwrap()
        .is_finite());

    // Heston & Bates CF + Pricing
    let obs = OptionObservation {
        spot: 100.0,
        strike: 100.0,
        maturity: 1.0,
        rate: 0.05,
        dividend_yield: 0.0,
        is_call: true,
        market_price: None,
        implied_vol: None,
        weight: 1.0,
    };
    let heston = HestonModel;
    let h_params = heston.parameter_space().initial_values();
    let (cf_re, cf_im) = heston.characteristic_fn(&h_params, 0.0, 0.0, 1.0).unwrap();
    assert!((cf_re - 1.0).abs() < 1e-8 && cf_im.abs() < 1e-8);
    let h_price = heston.price_option(&h_params, &obs).unwrap();
    assert!(h_price > 0.0 && h_price < 100.0);
    assert!(HestonModel::feller_margin(&h_params) > 0.0);

    let bates = BatesModel;
    let b_price = bates
        .price_option(&bates.parameter_space().initial_values(), &obs)
        .unwrap();
    assert!(b_price > 0.0 && b_price < 100.0);

    // SABR calibration against synthetic smile
    let true_sabr = [0.22, 0.5, -0.35, 0.45];
    let strikes = [85.0, 95.0, 100.0, 105.0, 115.0];
    let obs_list: Vec<OptionObservation> = strikes
        .iter()
        .map(|&k| {
            let mut o = obs.clone();
            o.strike = k;
            o.implied_vol = Some(SabrModel::hagan_iv(
                &true_sabr,
                100.0 * 0.05_f64.exp(),
                k,
                1.0,
            ));
            o
        })
        .collect();
    let sabr_prob =
        CalibrationProblem::new(Arc::new(SabrModel), CalibrationData::options(obs_list)).unwrap();
    let sabr_res = MLEEstimator::new()
        .with_solver(SolverKind::NelderMead)
        .estimate(&sabr_prob)
        .unwrap();
    assert!(sabr_res.objective_value < 1e-4);

    // 3/2 & Rough Volatility simulation
    assert_eq!(
        ThreeHalvesModel
            .simulate(&ThreeHalvesModel.parameter_space().initial_values(), 50, 7)
            .unwrap()
            .len(),
        50
    );
    assert_eq!(
        RoughVolatilityModel
            .simulate(
                &RoughVolatilityModel.parameter_space().initial_values(),
                50,
                7
            )
            .unwrap()
            .len(),
        50
    );

    // Merton & Kou jump diffusion
    let merton = MertonJumpDiffusion;
    assert!(
        merton
            .price_option(&merton.parameter_space().initial_values(), &obs)
            .unwrap()
            > 0.0
    );
    let kou = KouJumpDiffusion;
    assert!(
        kou.price_option(&kou.parameter_space().initial_values(), &obs)
            .unwrap()
            > 0.0
    );
}

#[test]
fn test_term_structure_and_copulas() {
    let ns = NelsonSiegelModel;
    let true_ns = [0.045, -0.015, 0.01, 1.8];
    let mats = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0];
    let yc: Vec<YieldObservation> = mats
        .iter()
        .map(|&m| YieldObservation {
            maturity: m,
            rate: ns.zero_rate(&true_ns, m),
            weight: 1.0,
        })
        .collect();
    let prob = CalibrationProblem::new(Arc::new(ns), CalibrationData::yield_curve(yc)).unwrap();
    let res = MLEEstimator::new().estimate(&prob).unwrap();
    assert!(res.objective_value < 1e-7);

    assert!(
        SvenssonModel.discount_factor(&SvenssonModel.parameter_space().initial_values(), 5.0) < 1.0
    );
    assert!(SmithWilsonModel
        .forward_rate(&SmithWilsonModel.parameter_space().initial_values(), 10.0)
        .is_finite());
    assert!(HjmModel.zero_rate(&HjmModel.parameter_space().initial_values(), 5.0) >= 0.0);

    // Copulas
    let gc = GaussianCopula;
    let samples = gc.sample(0.6, 200, 9);
    let rows: Vec<Vec<f64>> = samples.into_iter().map(|(u, v)| vec![u, v]).collect();
    let cop_data = CalibrationData::multivariate(vec!["u".into(), "v".into()], rows.clone());
    let cop_prob = CalibrationProblem::new(Arc::new(gc), cop_data.clone()).unwrap();
    let cop_res = MLEEstimator::new().estimate(&cop_prob).unwrap();
    assert!((cop_res.get("rho").unwrap() - 0.6).abs() < 0.15);

    assert!(StudentTCopula.tail_dependence(&[0.5, 4.0]).0 > 0.0);
    assert!(ClaytonCopula.tail_dependence(&[2.0]).0 > 0.0);
    assert!(GumbelCopula.tail_dependence(&[2.0]).1 > 0.0);
    assert!(FrankCopula.cdf(&[3.0], 0.5, 0.5) > 0.0);
    let vine = VineCopula { dimension: 2 };
    assert!(vine.pair_copula_log_likelihood(&[0.5], &rows).is_finite());
}
