#![allow(unused_crate_dependencies)]

use std::sync::Arc;
use std::thread;

use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartType};

#[test]
fn test_stress_nan_inf_empty_extreme_and_concurrent() {
    // Empty dataset fails cleanly
    let chart = Chart::new(ChartConfig::new(ChartType::Histogram)).unwrap();
    let empty = ChartData::from_values(vec![]);
    assert!(chart.render(&empty, BackendKind::Svg).is_err());

    // All NaN/Inf fails cleanly
    let all_bad = ChartData::from_values(vec![f64::NAN, f64::INFINITY, f64::NEG_INFINITY]);
    assert!(chart.render(&all_bad, BackendKind::Svg).is_err());

    // Single observation succeeds
    let single = ChartData::from_values(vec![42.0]);
    assert!(chart.render(&single, BackendKind::Svg).is_ok());

    // Extreme values succeed without panic
    let extreme = ChartData::from_values(vec![-1e120, 0.0, 1e120]);
    assert!(chart.render(&extreme, BackendKind::Svg).is_ok());

    // Large dataset downsampling + concurrent rendering
    let n = 200_000;
    let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
    let y: Vec<f64> = (0..n).map(|i| (i as f64 * 0.001).sin()).collect();
    let line_data = Arc::new(ChartData::from_xy("Large", x, y));

    let mut handles = Vec::new();
    for _ in 0..4 {
        let d = Arc::clone(&line_data);
        handles.push(thread::spawn(move || {
            let c = Chart::new(ChartConfig::new(ChartType::Line)).unwrap();
            let out = c.render(&d, BackendKind::Svg).unwrap();
            assert!(out.as_text().unwrap().contains("<svg"));
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
}
