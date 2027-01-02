# support_resistance

Fast, deterministic, purely mathematical support/resistance zones and trendlines for price-action trading. Rust core, Python package (pandas/numpy in, numpy/DataFrame out).

```python
import pandas as pd, support_resistance as sr
res = sr.find_levels(df["high"].to_numpy(), df["low"].to_numpy(), df["close"].to_numpy())
zones, lines = pd.DataFrame(res["zones"]), pd.DataFrame(res["lines"])
```

`find_levels` returns only zones and trendlines that beat a random-walk null (each carries `touches` and `p`; zones also `first`/`end`/`broken`). `find_ranges` returns consolidation boxes read as Accumulation / Distribution / Range from prior trend and volume flow. `find_structure` labels confirmed swings HH / LH / EH / HL / LL / EL and gives a per-bar trend state (Up, Down, Expanding, Contracting, Range, Transition) with BOS / CHoCH events and the unconfirmed extreme. `find_patterns` marks ten reversal candlestick patterns at the bar that completes them (shapes only, not tested for predictive value). `find_chart_patterns` returns double / triple tops and bottoms, head and shoulders, wedges, triangles, rectangles, flags and pennants, each with a break entry, retest entry, stop and target; most do not beat random entries (docs/evaluation-log.md, round 13). `find_traps` returns failed breaks (20-bar extremes, swings, previous-day and opening-range levels, chart patterns) and breaks or failures of inside / NR4 / NR7 bars, each with stop and target; none beat random entries after costs (round 14). `find_modes` returns density modes of swing prices with a random-walk p-value. Everything is causal; see docs/evaluation-log.md for what it does and does not show (no predictive edge found).

Charts: [docs/viz/chart.html](docs/viz/chart.html) is a reusable viewer (lightweight-charts). It draws any JSON spec (candles plus zone, line, price-line and marker layers); see [docs/viz/spec.md](docs/viz/spec.md) and the HDFCBANK example in `docs/viz/examples/`.

Design notes, taxonomy and roadmap: see [docs/](docs/).

Not investment advice.

**Research mode.** `find_levels(..., alpha=1.0, min_span=20, touch_gap=5, spread=0.8, max_slope=0.3, touch_tol=0.4, tol=0.75)` returns every plausible zone and line with its p-value instead of only the significant ones; plot them and judge by `p`. The defaults are the strict, screened settings.

Coverage of the S&R rules checklist: `docs/rules-coverage.md`. Round 8 of `docs/evaluation-log.md` tests whether rejection strength predicts bounces (it does not).

## How many candles to pass

`sr.recommended_bars("5m")` returns `{"min", "detect", "context"}`. Pass at least `context` candles, ending at the latest closed candle; `find_levels(..., timeframe="5m")` then analyses the last `detect` of them and raises `ValueError` if you supply fewer than `min` (override with `min_bars=0`, or set `lookback=` yourself).

| Timeframe | min | detect (lookback) | context (supply) | context covers |
|---|---|---|---|---|
| 1m | 200 | 375 | 1,125 | 3 sessions |
| 5m | 200 | 375 | 750 | 10 sessions |
| 15m | 200 | 250 | 500 | 20 sessions |
| 1h | 125 | 250 | 250 | about 35 sessions |
| 1d | 200 | 250 | 250 | about 1 year |

These are a convention, not an optimum: `min` is where the synthetic power test starts missing real levels; `detect` and `context` come from session coverage (previous day/week/month levels need prior sessions). Rounds 9-10 of `docs/evaluation-log.md` found no window length that real Nifty data favours, and no evidence that detected levels beat random bands.

`lookback` is fast at the defaults (<= 500 bars, well under a second) but the trendline search is quadratic in pivots: 5,000 bars with `lookback=5000` took about 6 s.

Viewer: `docs/viz/chart.html?spec=examples/hdfcbank-simple.spec.json` shows only zones, trendlines, HH/HL/LH/LL and CHoCH. Drag the **max p** slider to filter zones and lines live; p is the chance a random walk with the same volatility path gives a level this well touched.
