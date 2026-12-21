//! Synthetic parameter-recovery tests for `qalibrate` (GARCH(1,1) MLE).

use qalibrate::models::volatility::Garch11;
use qalibrate::problem::{CalibrationData, LikelihoodModel, SimulationModel};

#[test]
fn test_garch11_simulation_and_loglik_peaks_near_truth() {
    let model = Garch11;
    let truth = [2e-5, 0.10, 0.82];
    let n = 4000;
    let sim = model
        .simulate(&truth, n, 42)
        .expect("GARCH(1,1) simulation should succeed");
    let data = CalibrationData::Univariate {
        values: sim,
        timestamps_ms: None,
        frequency: None,
        unit: None,
    };

    let ll_true = model.log_likelihood(&truth, &data).expect("ll at truth");
    let ll_perturbed_high = model
        .log_likelihood(&[2e-5, 0.25, 0.70], &data)
        .expect("ll at high alpha");
    let ll_perturbed_low = model
        .log_likelihood(&[2e-5, 0.02, 0.60], &data)
        .expect("ll at low alpha/beta");

    assert!(ll_true.is_finite());
    assert!(
        ll_true > ll_perturbed_high,
        "true ll ({ll_true}) should exceed perturbed high alpha ({ll_perturbed_high})"
    );
    assert!(
        ll_true > ll_perturbed_low,
        "true ll ({ll_true}) should exceed perturbed low alpha/beta ({ll_perturbed_low})"
    );
}
