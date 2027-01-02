# Taxonomy: every way support/resistance can be drawn

Every S/R object has one of three geometries, and always has thickness (a zone, not a hairline):

1. **Point-set -> horizontal zone**
2. **Line with slope -> diagonal band**
3. **Pair of lines -> pattern**

## A. Horizontal zones
1. **Pivot-cluster zones**: swing highs/lows clustered in price (gap clustering or KDE). Width from ATR / cluster spread. *(v1)*
2. **Volume-profile zones**: high-volume nodes (magnets) and low-volume nodes (fast-travel gaps). Needs volume.
3. **Time-at-price (TPO) zones**: close-density.
4. **Prior-period extremes**: previous day/week/month high/low/close, 52-week and all-time high/low.
5. **Gap zones**: unfilled gap edges.
6. **Round / psychological numbers**: only if statistically shown to matter.
7. **Fibonacci** retracement/extension of the dominant swing (derived, lower confidence).
8. **Floor-trader pivot points**: P, R1-R3, S1-S3.
9. **Role reversal**: broken support turning into resistance (and vice versa). A state change on an existing level, not a new source.

## B. Diagonal lines
10. **Trendlines**: through >= 2 swing lows (support) or highs (resistance); >= 3 touches = confirmed. *(v1)*
11. **Robust-fit lines**: Theil-Sen (median of pairwise slopes) or quantile regression so one outlier wick doesn't tilt the line. *(v1, Theil-Sen)*
12. **Convex-hull envelopes**: upper/lower hull of price = tightest enclosing lines.
13. **Log-price mode**: a straight line on a log chart is a curve in linear price; fit in log space for long windows. *(v1, optional flag)*

## C. Two-line patterns (built from pairs of B)
14. **Parallel channel**: same slope (ascending, descending, horizontal range).
15. **Converging**: rising wedge, falling wedge, symmetrical triangle. Ascending/descending triangle = one horizontal + one diagonal (the ">" shape).
16. **Diverging (megaphone / broadening)**: lines meet to the **left**. Mirror of the triangle.
17. **Flags / pennants**: short parallel or converging pair after an impulse move.

## D. Out of scope (kept out on purpose)
- **Dynamic levels**: moving averages, VWAP, Bollinger/Keltner, Donchian. Not pure price geometry; users compute these with existing libraries.
- **Smart-money constructs**: order blocks, fair-value gaps. Definable from candles but deferred (section E).

## E. Price action patterns: catalogue and status
Authors rename and invent patterns, so this is the main named families, not a closed list. Most missing names were recalled from memory: source each rule before coding it. Bulkowski's full index of 75 chart patterns was not retrieved.

| Family | Built | Not built |
|---|---|---|
| Candlesticks | 10 reversals (`patterns.rs`) | 52 of TA-Lib's 61 functions (doji types, harami, three soldiers, ...); needs more than one hit per bar |
| Classical shapes | 16 (`chartpatterns.rs`) | broadening, diamond, channel, cup and handle, rounding, pipe / horn, bump-and-run, three rising valleys / falling peaks |
| Failed breaks | Turtle Soup, failed swing break (2B), failed opening-range / previous-day break, busted chart patterns (`traps.rs`) | failed zone break (zones are chosen relative to the last close, so history would look ahead) |
| Compression | NR4, NR7, inside bar, early hikkake (`traps.rs`) | wide-range bar, double inside, inside-outside-inside |
| Brooks style | none | High 2 / Low 2, three pushes, final flag, micro channel, climax |
| Smart money | BOS, CHoCH, sweeps, AMD | fair value gap, order block, breaker, mitigation, equal highs / lows |
| Harmonic | none | AB=CD, Gartley, Bat, Butterfly, Crab, Shark, Cypher, 5-0, three drives, Wolfe (published ratios conflict) |
| Session and gap | levels (`session.rs`), opening-range break (`traps.rs`) | gap-and-go, gap fill, day types |
| Volume | money flow in ranges | climax, no demand / supply (the Nifty index has no volume) |
