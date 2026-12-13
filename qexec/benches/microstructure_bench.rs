#![allow(unused_crate_dependencies)]

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use qexec::microstructure::{
    almgren_chriss_schedule, calibrate_square_root_impact, purged_kfold_splits, route_buy_order,
    BookSide, OrderBook, RoutingPolicy, VenueQuote,
};

fn bench_qexec_microstructure(c: &mut Criterion) {
    let mut group = c.benchmark_group("qexec_microstructure");

    group.bench_function("l2_orderbook_1000_orders", |b| {
        b.iter(|| {
            let mut book = OrderBook::new();
            for i in 0..500u64 {
                book.submit_limit(i, BookSide::Sell, 100.0 + (i % 10) as f64 * 0.01, 10.0);
            }
            for i in 500..1000u64 {
                book.submit_limit(i, BookSide::Buy, 100.05, 5.0);
            }
            black_box(book.mid_price())
        })
    });

    group.bench_function("almgren_chriss_50_slices", |b| {
        b.iter(|| almgren_chriss_schedule(black_box(100_000.0), 50, 1e-6, 0.02, 0.01, 1.0))
    });

    group.bench_function("calibrate_sqrt_impact_100_obs", |b| {
        let obs: Vec<(f64, f64)> = (1..=100)
            .map(|i| {
                let q = i as f64 * 0.001;
                (q, 0.65 * q.powf(0.5))
            })
            .collect();
        b.iter(|| calibrate_square_root_impact(black_box(&obs)))
    });

    group.bench_function("multi_venue_split_routing_10_venues", |b| {
        let venues: Vec<VenueQuote> = (0..10)
            .map(|i| VenueQuote {
                venue_id: format!("V{i}"),
                ask_price: 100.0 + i as f64 * 0.01,
                ask_size: 50.0,
                fee_bps: 1.5,
                latency_us: 50 + i as u64 * 10,
            })
            .collect();
        b.iter(|| route_buy_order(black_box(&venues), 275.0, RoutingPolicy::SplitLiquidity))
    });

    group.bench_function("purged_kfold_10000_10folds", |b| {
        b.iter(|| purged_kfold_splits(10_000, 10, 20))
    });

    group.finish();
}

criterion_group!(benches, bench_qexec_microstructure);
criterion_main!(benches);
