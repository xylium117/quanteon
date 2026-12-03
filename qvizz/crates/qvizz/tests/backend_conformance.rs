#![allow(unused_crate_dependencies)]

use qvizz::{
    BackendKind, BackendSelection, Chart, ChartConfig, ChartData, ChartOutput, ChartType,
    FallbackPolicy, Theme,
};

fn sample_data() -> ChartData {
    ChartData::from_xy(
        "Alpha",
        vec![1.0, 2.0, 3.0, 4.0, 5.0],
        vec![10.0, 12.5, f64::NAN, 15.0, 14.0],
    )
}

#[test]
fn test_all_enabled_backends_conform() {
    let mut cfg = ChartConfig::new(ChartType::Line);
    cfg.layout.title = Some("Conformance Line".to_string());
    cfg.layout.width = 800;
    cfg.layout.height = 480;

    let chart = Chart::new(cfg).unwrap();
    let data = sample_data();
    let theme = Theme::light();

    for backend in chart.available_backends() {
        let out1 = chart.render_with_theme(&data, backend, &theme).unwrap();
        let out2 = chart.render_with_theme(&data, backend, &theme).unwrap();
        // Deterministic output
        assert_eq!(out1, out2);

        match (backend, out1) {
            (BackendKind::Svg, ChartOutput::Svg(s)) => {
                assert!(s.contains("width=\"800\""));
                assert!(s.contains("height=\"480\""));
                assert!(s.contains("Conformance Line"));
                assert!(s.contains("Alpha"));
            }
            (BackendKind::Plotly, ChartOutput::PlotlyJson(v)) => {
                assert_eq!(v["layout"]["width"], 800);
                assert_eq!(v["layout"]["height"], 480);
                assert_eq!(v["layout"]["title"], "Conformance Line");
                assert!(!v["data"].as_array().unwrap().is_empty());
            }
            (BackendKind::Canvas, ChartOutput::CanvasCommands(v)) => {
                assert_eq!(v["width"], 800);
                assert_eq!(v["height"], 480);
                assert!(!v["commands"].as_array().unwrap().is_empty());
            }
            (BackendKind::WebGl, ChartOutput::WebGlBuffer(v)) => {
                assert_eq!(v["width"], 800);
                assert_eq!(v["height"], 480);
                assert!(!v["batches"].as_array().unwrap().is_empty());
            }
            _ => panic!("Unexpected output variant for backend {:?}", backend),
        }
    }
}

#[test]
fn test_explicit_fallback_reporting() {
    let cfg = ChartConfig::new(ChartType::Line);
    let chart = Chart::new(cfg).unwrap();
    let data = sample_data();
    let theme = Theme::dark();

    let policy = FallbackPolicy::FallbackChain(vec![BackendKind::Svg]);
    let (out, sel): (ChartOutput, BackendSelection) = chart
        .render_with_fallback(&data, BackendKind::Svg, &theme, &policy)
        .unwrap();
    assert_eq!(sel.selected, BackendKind::Svg);
    assert!(sel.fallback_reason.is_none());
    assert!(matches!(out, ChartOutput::Svg(_)));
}
