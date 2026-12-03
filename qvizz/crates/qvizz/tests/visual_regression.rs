#![allow(unused_crate_dependencies)]

use std::collections::HashMap;

use qvizz::{
    BackendKind, Chart, ChartConfig, ChartData, ChartType, FinancialData, MatrixData, OhlcvBar,
    SeriesData, Theme, TimeSeriesData,
};

#[test]
fn test_visual_regression_structural_snapshots() {
    let fixtures: Vec<(ChartType, ChartData, &str)> = vec![
        (
            ChartType::Histogram,
            ChartData::from_values(vec![-2.0, -1.0, -0.5, 0.0, 0.5, 1.0, 2.0]),
            "<rect",
        ),
        (
            ChartType::PayoffDiagram,
            ChartData::Financial(FinancialData {
                spot_grid: vec![90.0, 100.0, 110.0],
                payoffs: vec![SeriesData {
                    name: "Long Call".to_string(),
                    x: vec![90.0, 100.0, 110.0],
                    y: vec![-5.0, -5.0, 5.0],
                    group: None,
                    lower: None,
                    upper: None,
                }],
                ..Default::default()
            }),
            "<path",
        ),
        (
            ChartType::CorrelationHeatmap,
            ChartData::Matrix(MatrixData {
                row_labels: vec!["SPY".into(), "TLT".into()],
                col_labels: vec!["SPY".into(), "TLT".into()],
                values: vec![1.0, -0.35, -0.35, 1.0],
                x_coords: None,
                y_coords: None,
                value_meta: Default::default(),
            }),
            "<rect",
        ),
        (
            ChartType::Ohlcv,
            ChartData::TimeSeries(TimeSeriesData {
                ohlcv: vec![
                    OhlcvBar {
                        timestamp_ms: 1000,
                        open: 100.0,
                        high: 105.0,
                        low: 98.0,
                        close: 103.0,
                        volume: 1000.0,
                    },
                    OhlcvBar {
                        timestamp_ms: 2000,
                        open: 103.0,
                        high: 106.0,
                        low: 101.0,
                        close: 102.0,
                        volume: 900.0,
                    },
                ],
                metadata: HashMap::from([("symbol".into(), "SPY".into())]),
                ..Default::default()
            }),
            "<line",
        ),
    ];

    for (ct, data, expected_tag) in fixtures {
        for theme in [Theme::light(), Theme::dark()] {
            let mut cfg = ChartConfig::new(ct);
            cfg.layout.title = Some(format!("{} ({})", ct.as_str(), theme.name));
            let chart = Chart::new(cfg).unwrap();
            let svg = chart
                .render_with_theme(&data, BackendKind::Svg, &theme)
                .unwrap()
                .as_text()
                .unwrap();
            assert!(svg.contains("<svg"), "missing <svg for {:?}", ct);
            assert!(
                svg.contains(expected_tag),
                "missing {} for {:?}",
                expected_tag,
                ct
            );
            assert!(svg.contains(&theme.surface.background));
        }
    }
}
