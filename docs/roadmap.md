# Roadmap

Built: ATR, pivots, zones, trendlines, permutation p-values with a volatility-aware null, structure (HH/HL/LH/LL, BOS/CHoCH), ranges, modes, reaction measures, reference levels, candle-count contract, viewer with live max-p slider.

## Deferred, with the trigger for adding each
| Item | Add when |
|---|---|
| Multi-scale pivots | levels visibly missing at other swing sizes |
| Volume profile / HVN-LVN | user wants volume levels |
| Channels (wedges and triangles are built: `chartpatterns.rs`) | user asks for them |
| Arrow input/output | pandas->numpy copy shows up in profiling |
| rayon batch across symbols | scanning many symbols is a real workload |
| Streaming `update(bar)` | live use |
| Faster line search | people raise `lookback` far above 500 |
| Workspace split core/py | a second consumer of the core appears |
| proptest, criterion | perf matters |
| Wheels / PyPI | distribution beyond own use |
