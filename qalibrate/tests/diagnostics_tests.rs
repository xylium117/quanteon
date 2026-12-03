#![allow(unused_crate_dependencies)]

use qalibrate::diagnostics::information::{compute_dic, compute_psis_loo, compute_waic};
use qalibrate::diagnostics::residuals::analyze_residuals;
use qalibrate::diagnostics::DiagnosticReport;
use qalibrate::{
    CalibrationData, CalibrationMethod, CalibrationObjective, CalibrationResult, ConvergenceStatus,
    InformationCriteriaSummary, ParameterEstimate, RESULT_VERSION,
};
use std::collections::HashMap;

#[test]
fn test_diagnostics_suite_and_exports() {
    let res = CalibrationResult {
        version: RESULT_VERSION.to_string(),
        model_name: "garch(1,1)".to_string(),
        method: CalibrationMethod::Mle,
        objective: CalibrationObjective::NegativeLogLikelihood,
        status: ConvergenceStatus::Converged,
        objective_value: -100.0,
        log_likelihood: Some(100.0),
        estimates: vec![ParameterEstimate {
            name: "alpha".to_string(),
            value: 0.1,
            std_error: Some(0.02),
            confidence_interval: None,
            fixed: false,
        }],
        uncertainty: None,
        information_criteria: Some(InformationCriteriaSummary {
            aic: Some(-198.0),
            aicc: Some(-197.9),
            bic: Some(-195.0),
            dic: None,
            waic: None,
            psis_loo: None,
        }),
        posterior: None,
        optimization: None,
        diagnostics: Vec::new(),
        metadata: HashMap::new(),
    };

    let report = DiagnosticReport::from_result(&res);
    assert!(report.to_json().unwrap().contains("garch(1,1)"));
    assert!(report.to_csv().contains("aic"));

    let resid_rep = analyze_residuals(&[0.1, -0.2, 0.15, -0.05, 0.2, -0.1, 0.05, -0.15], 3);
    assert_eq!(resid_rep.count, 8);
    assert!(resid_rep.ljung_box_q >= 0.0);

    let pw = vec![
        vec![-1.0, -1.2, -0.9],
        vec![-1.1, -1.1, -1.0],
        vec![-0.95, -1.25, -0.85],
    ];
    assert!(compute_waic(&pw).unwrap().is_finite());
    assert!(compute_psis_loo(&pw).unwrap().is_finite());
    assert!(compute_dic(&[-3.1, -3.2, -3.05], -3.0).unwrap().is_finite());
    assert_eq!(CalibrationData::univariate(vec![1.0]).len(), 1);
}
