#![allow(unused_crate_dependencies)]

use std::hint::black_box;
use std::time::Instant;

use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartType};

fn bench<F: FnMut()>(name: &str, iters: usize, mut f: F) {
    // Warmup
    for _ in 0..3 {
        f();
    }
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed = start.elapsed();
    let per_iter_us = elapsed.as_secs_f64() * 1e6 / iters as f64;
    println!("{name:<28} {iters:>4} iters | {per_iter_us:>10.2} us/iter");
}

fn main() {
    for size in [1_000usize, 100_000, 1_000_000] {
        let vals: Vec<f64> = (0..size).map(|i| ((i % 97) as f64 - 48.0) * 0.01).collect();
        let data = ChartData::from_values(vals);
        let chart = Chart::new(ChartConfig::new(ChartType::Histogram)).unwrap();
        let iters = if size >= 1_000_000 { 10 } else { 50 };
        bench(&format!("histogram_{size}_svg"), iters, || {
            let out = chart.render(black_box(&data), BackendKind::Svg).unwrap();
            black_box(out);
        });
    }

    let x: Vec<f64> = (0..100_000).map(|i| i as f64).collect();
    let y: Vec<f64> = (0..100_000).map(|i| (i as f64 * 0.01).sin()).collect();
    let ts_data = ChartData::from_xy("Series", x, y);
    let line_chart = Chart::new(ChartConfig::new(ChartType::Line)).unwrap();

    bench("line_100k_svg", 20, || {
        let out = line_chart
            .render(black_box(&ts_data), BackendKind::Svg)
            .unwrap();
        black_box(out);
    });

    #[cfg(feature = "plotly")]
    bench("line_100k_plotly", 20, || {
        let out = line_chart
            .render(black_box(&ts_data), BackendKind::Plotly)
            .unwrap();
        black_box(out);
    });
}
