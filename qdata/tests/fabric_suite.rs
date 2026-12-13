#![allow(unused_crate_dependencies)]

use qdata::fabric::{
    backward_adjust_splits, brownlees_gallo_filter, forward_fill_bars, generate_hawkes_timestamps,
    generate_merton_jump_diffusion, generate_synthetic_gbm, lee_ready_classify,
    stationary_block_bootstrap, unify_bars_by_priority, AltDataPoint, BitemporalAltStore,
    FabricBar, FeatureStore, TradeSide,
};

fn bar(ts: i64, close: f64, source: &str) -> FabricBar {
    FabricBar {
        symbol: "AAPL".into(),
        timestamp_ms: ts,
        open: close,
        high: close + 1.0,
        low: close - 1.0,
        close,
        volume: 1000.0,
        source: source.into(),
    }
}

#[test]
fn integration_unification_cleaning_and_splits() {
    let merged = unify_bars_by_priority(
        &[
            (
                "yahoo".into(),
                vec![bar(1000, 150.0, "yahoo"), bar(2000, 152.0, "yahoo")],
            ),
            ("polygon".into(), vec![bar(1000, 150.5, "polygon")]),
        ],
        &["polygon", "yahoo"],
    );
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].source, "polygon");
    assert_eq!(merged[1].source, "yahoo");

    let mut filled = forward_fill_bars(&[bar(1000, 100.0, "a"), bar(4000, 104.0, "a")], 1000);
    assert_eq!(filled.len(), 4);
    assert_eq!(filled[1].close, 100.0);

    backward_adjust_splits(&mut filled, &[(3000, 2.0)]);
    assert!((filled[0].close - 50.0).abs() < 1e-12);
    assert!((filled[3].close - 104.0).abs() < 1e-12);

    let mask = brownlees_gallo_filter(&[100.0, 100.1, 100.2, 500.0, 100.1, 100.0], 2, 0.5);
    assert!(!mask[3]);
    assert_eq!(
        lee_ready_classify(100.05, 100.0, 100.02, None),
        TradeSide::Buy
    );
}

#[test]
fn integration_bitemporal_pit_and_synthetic() {
    let mut alt = BitemporalAltStore::new();
    alt.insert(AltDataPoint {
        symbol: "MSFT".into(),
        metric: "sentiment".into(),
        event_time_ms: 1000,
        knowledge_time_ms: 1200,
        value: 0.2,
    });
    alt.insert(AltDataPoint {
        symbol: "MSFT".into(),
        metric: "sentiment".into(),
        event_time_ms: 2000,
        knowledge_time_ms: 4000,
        value: 0.9,
    });
    assert_eq!(alt.query_as_of("MSFT", "sentiment", 2500).len(), 1);
    assert!(alt.latest_zscore_as_of("MSFT", "sentiment", 5000).is_some());

    let mut fs = FeatureStore::new();
    fs.put("MSFT", "vol20", 1000, 0.21);
    fs.put("MSFT", "vol20", 3000, 0.25);
    assert_eq!(fs.get_as_of("MSFT", "vol20", 2999), Some(0.21));
    assert_eq!(fs.get_as_of("MSFT", "vol20", 3000), Some(0.25));

    let gbm = generate_synthetic_gbm(100.0, 0.05, 0.2, 1.0 / 252.0, 50, 42);
    let merton =
        generate_merton_jump_diffusion(100.0, 0.05, 0.2, 1.0, -0.02, 0.05, 1.0 / 252.0, 50, 42);
    let hawkes = generate_hawkes_timestamps(1.0, 0.4, 1.5, 10.0, 42);
    let boot = stationary_block_bootstrap(&gbm, 30, 5.0, 9);
    assert_eq!(gbm.len(), 51);
    assert_eq!(merton.len(), 51);
    assert!(!hawkes.is_empty());
    assert_eq!(boot.len(), 30);
}
