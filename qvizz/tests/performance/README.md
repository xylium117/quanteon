# QVizz Performance Benchmarks

Run Criterion/throughput benchmarks across 1K, 100K, and 1M observations:

```bash
cargo bench --offline --manifest-path ../../Cargo.toml -p qvizz --all-features
```

See [qvizz_bench.rs](../../crates/qvizz/benches/qvizz_bench.rs).
