#![allow(unused_crate_dependencies)]

use qexec::microstructure::{
    almgren_chriss_schedule, calibrate_square_root_impact, purged_kfold_splits, route_buy_order,
    walk_forward_splits, BookSide, OrderBook, RoutingPolicy, VenueQuote,
};

#[test]
fn integration_orderbook_impact_routing_and_cv() {
    let mut book = OrderBook::new();
    book.submit_limit(10, BookSide::Sell, 50.0, 100.0);
    book.submit_limit(11, BookSide::Sell, 50.5, 100.0);
    let fills = book.submit_market(BookSide::Buy, 150.0);
    assert_eq!(fills.len(), 2);
    assert!((fills.iter().map(|f| f.quantity).sum::<f64>() - 150.0).abs() < 1e-12);

    let sched = almgren_chriss_schedule(50_000.0, 20, 1e-6, 0.02, 0.01, 1.0);
    assert!((sched.iter().sum::<f64>() - 50_000.0).abs() < 1e-6);

    let obs: Vec<(f64, f64)> = (1..=20)
        .map(|i| {
            let q = i as f64 * 0.01;
            (q, 0.7 * q.powf(0.5))
        })
        .collect();
    let (y, delta) = calibrate_square_root_impact(&obs);
    assert!((y - 0.7).abs() < 1e-4);
    assert!((delta - 0.5).abs() < 1e-4);

    let venues = vec![
        VenueQuote {
            venue_id: "V1".into(),
            ask_price: 100.0,
            ask_size: 40.0,
            fee_bps: 3.0,
            latency_us: 150,
        },
        VenueQuote {
            venue_id: "V2".into(),
            ask_price: 100.05,
            ask_size: 80.0,
            fee_bps: 0.5,
            latency_us: 40,
        },
    ];
    let fast = route_buy_order(&venues, 50.0, RoutingPolicy::Fastest);
    assert_eq!(fast[0].venue_id, "V2");
    let split = route_buy_order(&venues, 100.0, RoutingPolicy::SplitLiquidity);
    assert!((split.iter().map(|s| s.quantity).sum::<f64>() - 100.0).abs() < 1e-12);

    let wf = walk_forward_splits(100, 60, 20, 10);
    assert_eq!(wf.len(), 3);
    let pkf = purged_kfold_splits(100, 5, 2);
    assert_eq!(pkf.len(), 5);
}
