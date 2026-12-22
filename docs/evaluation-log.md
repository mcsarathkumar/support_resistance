# Evaluation log (real NSE daily data, 2022-2026)

Loop: `tools/plot_levels.py out.html SYM1,SYM2 1day` -> serve the html locally -> inspect in Chrome -> blunt critique -> fix -> repeat.

| Round | Critique | Fix |
|---|---|---|
| v1 | Zones were one huge band (gap-chaining merged whole ranges). Trendlines projected to absurd prices (TCS to -1500). 20 near-duplicate lines per chart. Stale 2022 levels drawn on 2026 price. | `zone_width` span cap; `max_age`; `max_dist` (ATR from last close); dedupe by value |
| v2 | Bundles of lines sharing pivots survived dedupe. A steep line on 3 touches within 35 bars (noise). Lines 800 below price spanning 3 years. | Dedupe lines sharing >= 2 pivots; `min_span`; `max_dist` 10 -> 5 |
| v3 | Too sparse and lopsided: no support zone on RELIANCE or TCS despite repeated bounces. Suspected `min_touches` for zones. | Split `zone_touches` (2) from line `min_touches` (3) |
| v4 | No change in output: real cause was ranking. Global top-5 by score was filled by old resistance; overlapping zones took slots. | Overlap suppression + cap per side |
| v5 | Balanced zones both sides, no overlaps. |  |

## Open weaknesses (not fixed)
- Zero support trendlines across 4 symbols: "no close below line" may be too strict, or lines too rare to matter. Needs a numeric look.
- Nothing measures whether levels worked; all judgement so far is visual. Needs the bounce-rate vs random-level test.
- Single pivot scale; single timeframe tested (1day).
- Single-touch major extremes (e.g. TCS 4500 top) are never shown because zones need >= 2 touches.

---
# Mathematical evaluation (walk-forward vs matched random levels)

Tools: `tools/evaluate.py` (metric), `tools/experiment.py` (other level definitions), `tools/tune.py`, `tools/tune2.py` (parameter search), `tools/sensitivity.py`.

**Method.** At each cut-off t only data[:t] is visible. Each level is scored over the next 40 bars: after the first touch, symmetric first passage +/-R ATR (R=1, within 20 bars): bounce = leaves in the expected direction first. Null = random level, same side of last close, same width/slope, distance from price matched (+/-0.5 ATR). Lift = bounce rate real - null, averaged per symbol, 95% CI by bootstrap over symbols. Train: 60 symbols (seed 1), bars before ~Nov 2025. Test: 60 different symbols (seed 2), later bars.

**Pitfalls found in the metric itself (fixed):** an asymmetric bounce/break rule gave everything ~0.77; a null uniform over the price range wrongly made near-price levels look bad (momentum), so the null is now distance-matched.

## Results
| Test | Result |
|---|---|
| v5 defaults, daily | zones lift +0.003 (zero); trendlines -0.028 [-0.041,-0.017] (worse than random; price runs through them, worst within 1 ATR: -0.047) |
| Strength features (touches, age, distance, width) inside feature-matched buckets | no zone bucket beats zero; touch count has no predictive value |
| 60 random parameter configs, train -> held-out | best zone +0.0135 [+0.003,+0.023] (about 1 point); best line config +0.033 on train collapsed to +0.005 [-0.016,+0.032] on test (overfit) |
| Other definitions, daily train (prior N-bar high/low, single pivots, hi-only/lo-only clusters) | all within +/-0.016; only mixed clusters +0.016 on the 40-symbol sample |
| Same on hourly (about 70k pivot observations) | all <= +0.007 |
| Clustered pivots, 24 configs train -> held-out test | best train +0.007..+0.012 -> test -0.001, -0.001, +0.004, all CIs span 0 |
| Reaction size / horizon sweep (R 0.25..2 ATR, 5..40 bars) | +0.003..+0.014; no hidden larger effect |

## Conclusion (no sugarcoating)
Under this definition of "the level held", no detector or parameter set tried produces an out-of-sample edge larger than about 1 percentage point over distance-matched random levels on NSE daily or hourly data, and trendlines are worse than random. The package finds structurally sensible levels (see the plots) but their forward bounce rate is not distinguishable from random placement. The touch-count "strength" score has no predictive value and should not be sold as one.

Not tested: volume-profile levels, round numbers, weekly/higher-timeframe levels, breakout (break-through) behaviour as the signal, one-minute data, other markets, risk-adjusted trade P&L rather than bounce rate.
