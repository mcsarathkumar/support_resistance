# Roadmap

## Decisions
- v1 = horizontal zones + trendlines; volume optional; pure price geometry; abi3 Python >= 3.11; simple ATR tolerance; ponytail rule: add nothing until needed.

## v1 (built)
ATR, fractal pivots, zone clustering, trendlines (Theil-Sen refit, optional log), `find_levels`, pandas-friendly output.

## Deferred, with the trigger for adding each
| Item | Add when |
|---|---|
| Multi-scale pivots (zigzag + several k) | levels visibly missing at other swing sizes |
| Volume profile / volume weighting | user supplies volume and wants HVN/LVN |
| Prior-period, gap, fib, floor pivots, round numbers | requested; validate each against the random-level null first |
| Channels, wedges, triangles, megaphones | after trendlines are validated (pairs of existing lines) |
| Arrow input/output | pandas->numpy copy shows up in profiling |
| rayon batch across symbols | scanning many symbols is a real workload |
| Streaming `update(bar)` | live use |
| Lookback cap on line search | pivot count makes O(p^2) slow |
| Workspace split core/py | a second consumer of the core appears |
| proptest, criterion | after correctness tests exist and perf matters |
| Wheels / PyPI (cibuildwheel) | distribution beyond own use |
