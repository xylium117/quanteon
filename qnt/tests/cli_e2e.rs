use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

#[test]
fn test_doctor_lists_all_six_crates() {
    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "doctor"])
        .assert()
        .success()
        .stdout(predicate::str::contains("quantcore"))
        .stdout(predicate::str::contains("qdata"))
        .stdout(predicate::str::contains("qallocation"))
        .stdout(predicate::str::contains("qexec"))
        .stdout(predicate::str::contains("qalibrate"))
        .stdout(predicate::str::contains("qvizz"));
}

#[test]
fn test_core_commands_and_qvizz_svg() {
    let dir = tempdir().unwrap();
    let aad_svg = dir.path().join("aad.svg");

    Command::cargo_bin("qnt")
        .unwrap()
        .args([
            "--format",
            "json",
            "core",
            "aad",
            "--plot",
            aad_svg.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"delta\""));
    assert!(std::fs::read_to_string(&aad_svg).unwrap().contains("<svg"));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "core", "gpu-mc", "-n", "4000"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"mean\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "core", "sde", "--steps", "30"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"heston_terminal_spot\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "core", "risk", "-n", "500"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"cvar_historical\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "core", "sensitivity", "-n", "200"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"sobol_first_order\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "core", "advanced", "--steps", "30"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"qubo_best_bits\""))
        .stdout(predicate::str::contains("\"mps_amplitude\""))
        .stdout(predicate::str::contains("\"pearl_do_outcome\""));
}

#[test]
fn test_data_portfolio_backtest_calibrate_viz_and_pipeline() {
    let dir = tempdir().unwrap();

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "data", "synthetic", "--steps", "40"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"gbm_sparkline\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "data", "clean"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"outliers_removed\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "data", "pit"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"pit_feature_as_of_3000\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "portfolio", "hrp"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"weight_sum\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "portfolio", "greeks"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"gamma\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "backtest", "orderbook"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"vwap\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "backtest", "almgren-chriss"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"calibrated_impact_delta\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "backtest", "route"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"split_venues\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "backtest", "validate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"purged_kfold_folds\""));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "calibrate", "mle"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"log_likelihood\""));

    let viz_dir = dir.path().join("viz");
    Command::cargo_bin("qnt")
        .unwrap()
        .args([
            "--format",
            "json",
            "viz",
            "showcase",
            "--dir",
            viz_dir.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("01_aad_delta.svg"));
    assert!(viz_dir.join("01_aad_delta.svg").exists());
    assert!(viz_dir.join("02_rough_bergomi.svg").exists());
    assert!(viz_dir.join("03_almgren_chriss.svg").exists());

    let pipe_dir = dir.path().join("pipe");
    Command::cargo_bin("qnt")
        .unwrap()
        .args([
            "--format",
            "json",
            "pipeline",
            "--steps",
            "60",
            "--plot-dir",
            pipe_dir.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"qallocation_hrp_weights\""));
    assert!(pipe_dir.join("pipeline_prices.svg").exists());
    assert!(pipe_dir.join("pipeline_execution.svg").exists());

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "update", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("cargo install qnt --force"));

    Command::cargo_bin("qnt")
        .unwrap()
        .args(["--format", "json", "uninstall", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("cargo uninstall qnt"));
}
