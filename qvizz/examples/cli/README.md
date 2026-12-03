# QVizz CLI Examples

Run with the standalone `qvizz-cli` binary or via `qnt viz`:

```bash
# Render SVG using standalone qvizz-cli
cargo run --manifest-path ../../Cargo.toml -p qvizz-cli -- render \
  --config histogram.toml \
  --data returns.csv \
  --backend svg \
  --output histogram.svg

# Render interactive Plotly HTML via qnt
qnt viz render \
  --config histogram.toml \
  --data returns.csv \
  --backend html \
  --output histogram.html
```
