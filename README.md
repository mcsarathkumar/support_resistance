# support_resistance

Fast, deterministic, purely mathematical support/resistance zones and trendlines for price-action trading. Rust core, Python package (pandas/numpy in, numpy/DataFrame out).

```python
import pandas as pd, support_resistance as sr
res = sr.find_levels(df["high"].to_numpy(), df["low"].to_numpy(), df["close"].to_numpy())
zones, lines = pd.DataFrame(res["zones"]), pd.DataFrame(res["lines"])
```

`find_levels` returns only zones and trendlines that beat a random-walk null (each carries `touches` and `p`; zones also `first`/`end`/`broken`). `find_ranges` returns consolidation boxes read as Accumulation / Distribution / Range from prior trend and volume flow. `find_structure` labels confirmed swings HH / LH / EH / HL / LL / EL and gives a per-bar trend state (Up, Down, Expanding, Contracting, Range, Transition) with BOS / CHoCH events and the unconfirmed extreme. `find_modes` returns density modes of swing prices with a random-walk p-value. Everything is causal; see docs/evaluation-log.md for what it does and does not show (no predictive edge found).

Charts: [docs/viz/chart.html](docs/viz/chart.html) is a reusable viewer (lightweight-charts). It draws any JSON spec (candles plus zone, line, price-line and marker layers); see [docs/viz/spec.md](docs/viz/spec.md) and the HDFCBANK example in `docs/viz/examples/`.

Design notes, taxonomy and roadmap: see [docs/](docs/).

Not investment advice.

**Research mode.** `find_levels(..., alpha=1.0, min_span=20, touch_gap=5, spread=0.8, max_slope=0.3, touch_tol=0.4, tol=0.75)` returns every plausible zone and line with its p-value instead of only the significant ones; plot them and judge by `p`. The defaults are the strict, screened settings.

Coverage of the S&R rules checklist: `docs/rules-coverage.md`. Round 8 of `docs/evaluation-log.md` tests whether rejection strength predicts bounces (it does not).
