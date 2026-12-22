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
