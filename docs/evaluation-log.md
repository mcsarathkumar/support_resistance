# Evaluation log (real NSE daily data, 2022-2026)

> The Python scripts used for these experiments (`tools/`) were removed from the repo on request; the method and results below are self-contained. Script names mentioned in the text refer to those removed files.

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

---
# Round 2: untried level types (`tools/experiment2.py`, `validate2.py`, `decisive.py`)

| Level type | Daily train (40 sym) | Held-out | Verdict |
|---|---|---|---|
| Volume-profile HVN | +0.009 [+0.001,+0.018] | daily test +0.007 [-0.004,+0.016]; hourly train +0.003, test +0.004 | about zero |
| Volume-profile LVN | +0.000 | not pursued | zero |
| Weekly / monthly pivot clusters | +0.007 / +0.008, CIs span 0 | not pursued | zero |
| Round numbers, coarse step | +0.021 [+0.007,+0.036] | daily test +0.000 [-0.030,+0.031]; hourly train +0.024, hourly test +0.015 [-0.016,+0.046] | inconsistent, small samples |
| Round numbers, pre-declared decisive test, 300 symbols, daily, all bars | n=20,402 | **+0.0053 [+0.0005,+0.0103]** (fine step: +0.0061 [+0.0027,+0.0095], n=41,019) | positive but about half a percentage point |

Selection caveat: about 25 definitions and 90 parameter sets were screened; some train-split wins are expected by chance, which is why only held-out and pre-declared results count.

## Final conclusion
No level definition tested yields a practically useful edge. The single most credible effect is round numbers at about +0.5 percentage point of bounce probability (statistically detectable only with 300 symbols); a trader cannot use that. Zones from pivot clusters, trendlines, volume nodes, Donchian levels and higher-timeframe pivots are indistinguishable from distance-matched random levels out-of-sample. Trendlines near price break more often than random levels.

Consequences for the package: describe it as a structural level finder (what and where), not a predictor. Remove or rename the "score" (touch count has no predictive value). Do not market trendlines as support/resistance that "hold".

---
# Round 3: RELIANCE + HDFCBANK (hourly, 60minute bars), mathematical models

Tools: `tools/exp_round.py`, `tools/placebo.py`, `tools/exp_modes.py`, `tools/control_modes.py`. With only 2 symbols the bootstrap resamples **time blocks** (`block=` in `evaluate_gen`), not symbols (the symbol bootstrap gave degenerate CIs).

**Evaluator calibration (placebo).** Random "real" levels should score 0. Measured: daily +0.0024, hourly +0.0016. So the metric has a ~+0.002 positive bias; earlier lifts below ~+0.005 are indistinguishable from zero (this includes the 300-symbol round-number result +0.005).

**Decimal round-number classes** (multiples of 1000/500/100/50/10/5/1 INR, exclusive classes): coarse classes have 20-270 observations (noise; x100 flips from +0.001 train to +0.061 test). Integer-rupee class: +0.006 train, +0.009 test, tiny and only marginally above bias after testing 14 class/split combinations.

**Persistence swings + density modes + random-walk null p-value** (zigzag swings at 1.5/3 ATR, Gaussian kernel 0.5 ATR, block-bootstrap null of the strongest-mode statistic, alpha 0.1): **zero significant modes** on either stock at either scale; the non-significant modes have lift +0.001..+0.010 with CIs spanning 0.
Positive/negative control (synthetic reflected walk, walls 3/5/8 points apart vs free walk, sigma 0.6, 500-bar window): detection 10/10, 8/10, 6/10 vs 1/10 false positive. So the test has power for tight barriers and is calibrated on pure noise; it also reports that RELIANCE/HDFCBANK contain no clustering of swing prices beyond what volatility-matched random walks produce.
Caveat: zero hits in several hundred real windows is below the nominal 10% false-positive rate, so the null is probably conservative on real data (fat tails / vol clustering), which lowers power.

## Where this leaves the package
No tuned configuration exists to ship: there is no detectable level effect to tune toward on these two stocks, on the held-out symbols, or in the placebo-corrected round-number test.

---
# Round 4: Rust port, evaluated on the shipped code

`find_modes` (persistence swings + density modes + block-bootstrap null p-value) is in Rust (`src/modes.rs`) with tests: zigzag alternation, determinism, input validation, and a statistical control (reflecting walls 3 points apart detected >= 8/10, free walk false positives <= 3/10). The evaluator now calls the Rust function (`tools/exp_modes_rust.py`).

| Test | Result |
|---|---|
| RELIANCE + HDFCBANK hourly | zero significant modes (matches the Python prototype); non-significant lift +0.021 [-0.000,+0.043] train, +0.001 test |
| 200 symbols daily (100 train, 100 held-out), p <= 0.1 | only 28 / 13 significant modes (about 0.2% of modes: the null is very conservative on real data); non-significant lift -0.000 train, +0.004 test |
| Dose-response by p bucket, 100 symbols | train +0.044 / +0.002 / -0.001 for p<=0.3 / mid / >0.7; test +0.017 / +0.011 / +0.005; monotone but every CI spans 0 |
| **Pre-declared decisive test**, p <= 0.3, 300 symbols, all bars | **+0.0039 [-0.0157,+0.0226]**, n=1,215; no effect |

The train-split dose-response trend did not replicate at scale. Evaluator placebo bias is about +0.002.

## Status
Across detectors (pivot clusters, trendlines, volume nodes, round numbers, Donchian, higher-timeframe pivots, significance-tested modes) and all validation splits, no out-of-sample bounce edge beyond placebo noise was found on NSE equities at daily/hourly resolution. The Rust package is a structural level finder; it should not be presented as predictive.

---
# Round 5: swing structure (HH / LH / EH / HL / LL / EL) and trend state

Implemented in Rust (`src/structure.rs`, Python `find_structure`): ATR-threshold zigzag swings, each labelled against the previous swing of the same kind (equal within `eq_atr` -> EH/EL), plus trend state after each swing: Up (HH+HL), Down (LH+LL), Expanding (HH+LL), Contracting (LH+HL), Range (an equal high/low in play), Unknown. Each swing carries `confirm`, the first bar at which it was knowable. 6 tests: staircases, widening/narrowing, equal highs, input validation, and a no-look-ahead property (structure of a prefix equals the full-series result for every swing confirmed inside it).

Measured on 300 symbols, daily, causally (state known at the confirm bar), theta 2 ATR:
- P(next swing high is HH | Up state) = 0.598, | Down state = 0.455, unconditional 0.535.
- **Null (shuffled-return random walks, same ranges): 0.611 and 0.461.** The persistence is mechanical (after a higher low price already sits near the last high); real markets show slightly *less* of it than a random walk.
- Forward 20-bar return in ATRs by state: Up +0.686, Down +0.486, Contracting +0.596, Expanding +0.456, Range +0.484 (all-state mean +0.567, a strong up-drift sample). No null was run for this, so it is not claimed as an edge.

Conclusion: the labels describe structure correctly and without look-ahead; the label sequence itself is not evidence of trend continuation.

---
# Round 6: statistical screening, causal trend state, accumulation / distribution ranges

Changes (all Rust, all with tests): `structure::dynamics` gives a per-bar trend state with close-based BOS / CHoCH events and the unconfirmed extreme (the HDFCBANK "Down after a 29% rally" bug now reads Transition); trendlines need >= 3 independent touches (>= 10 bars apart, span >= 50, no gap > 60% of the span), a slope cap of 0.1 ATR/bar and a max-statistic p-value; zones need >= 3 independent touches, end at the first close through them, and carry a p-value; `ranges::find_ranges` finds low-drift boxes (both edges touched twice, closed after 2 outside closes) and reads them as Accumulation / Distribution only with a prior trend plus a permutation-significant Chaikin money flow. The `score` field is gone. Null for all three = iid shuffle of the bars' log-returns (a random walk with the same return distribution). A block bootstrap (blocks of 20) was tried first and rejected: it keeps short-range mean reversion, so genuine ranges looked ordinary (planted tests failed).

Calibration on random walks (should be <= ~5% per test; max-statistic makes it conservative): zones 2/60, lines 1/60, ranges 18/300 (6%).

Real data, 444 NSE symbols, last 500 daily bars, vs. a shuffled-return surrogate of the same bars:

| | real | surrogate |
|---|---|---|
| symbols with a significant zone | 4.3% | 2.3% |
| with a significant trendline | 2.0% | 2.0% |
| with a significant range | 5.4% | 7.0% |

So real daily prices carry little more S/R structure than a random walk with the same bars: lines no more, zones marginally (19 vs 10 symbols, Fisher p about 0.1), ranges fewer. This is the same conclusion as rounds 1-5 reached by a different route.

Accumulation vs Distribution: 90 closed boxes over the same symbols (500-bar chunks, boxes accepted at p <= 0.2, kind read 10 bars after opening, outcome = eventual breakout direction). Only 6 boxes were classified at all (2 Accumulation, 4 Distribution; 84 plain Range, 58% broke up). The test has no power; the classification is too rarely significant to evaluate. No predictive claim.

Take-aways: the screened output is sparse and honest (HDFCBANK latest bar: one zone, one range, no lines; RELIANCE: nothing). The accumulation / distribution reading is descriptive. Known limits: single pivot scale; p-values assume exchangeable returns (volatility clustering is ignored); the box start is the first qualifying 30-bar window, not the true start; role reversal (a broken zone becoming the opposite side) is not modelled.

Environment note: on this machine a stripped `--release` build of the extension fails to load ("mis-aligned LINKEDIT string pool", a linker issue); `CARGO_PROFILE_RELEASE_DEBUG=1 maturin develop --release` works. Check `maturin build` wheels before publishing.

---
# Round 7: how many candles are needed (lookback 200 vs 500) and multi-timeframe use

`lookback` is now a parameter of `find_levels` / `find_ranges` (default 500). Planted structure (reflected-walk walls, 60 seeds per cell) and random-walk false positives, significant-zone / line detection rate:

| bars | zone, wall width 3 | zone, width 5 | sloped channel (line) | FP zone | FP line |
|---|---|---|---|---|---|
| 120 | 0.98 | 0.68 | 0.85 | 0.05 | 0.03 |
| 200 | 1.00 | 0.93 | 1.00 | 0.02 | 0.03 |
| 300 | 1.00 | 1.00 | 1.00 | 0.10 | 0.00 |
| 500 | 1.00 | 1.00 | 1.00 | 0.03 | 0.00 |

So 200 bars suffice for well-formed structure at nominal error; wide or weak structure needs ~300. Real data, 80 symbols per timeframe, share with any significant object, real vs shuffled surrogate: daily, 60m and 15m are indistinguishable from the surrogate at both 200 and 500 bars (all within noise of 5%). 5-minute at 500 bars is the one exception (zones 10% vs 0%, ranges 14% vs 3%), at 200 bars it is not (6% vs 3%, 16% vs 11%); small sample, not verified for data artifacts, not claimed.

Decision: each timeframe is analysed on its last 200 bars (5m about 2.7 sessions, 15m about 8, 60m about 7 weeks, daily about 10 months); the coarse timeframes supply the calendar span the fine ones lack. Zero-volume bars (frozen placeholders in the 5-minute data) are dropped before analysis. Multi-timeframe view: significant zones are rare, so the viewer projects every alive zone of a coarser timeframe onto finer charts and marks regions where zones of 2+ timeframes overlap, labelled with each timeframe's p-value. Overlap is a descriptive coincidence; no joint significance is computed (the windows are nested, so p-values are not independent).

# Round 8: does rejection strength predict anything? (scratch `eval8.py`, daily NSE, 67 symbols)

Walk-forward: every 25 bars from bar 300, run `find_levels` on the prefix only (research settings, nothing gated, `lookback=200`), take alive zones that price had not yet reached, and watch the next 20 bars. A zone "reached" when price touched it; **break** = close 0.5 ATR through within 10 bars; **bounce** = no break and the close 5 bars after the touch is >= 0.5 ATR away on the defended side.

611 reach events: break 31%, bounce 36%.

| Split (median) | n | bounce | 95% CI |
|---|---|---|---|
| rejection high / low | 305 / 306 | 38% / 34% | [32,43] / [29,40] |
| wick share high / low | 305 / 306 | 37% / 35% | [31,42] / [30,41] |
| touches high / low | 176 / 435 | 31% / 38% | [25,38] / [34,42] |
| p low / high | 307 / 304 | 34% / 38% | [29,39] / [32,43] |

Permutation test, rejection top half minus bottom half: +3.4 points, p = 0.39. **No predictive value found for rejection, wick share, touch count or p.** More touches did slightly worse, which agrees with the doc's warning that heavy testing is not strength. Events overlap in time and symbol, so the intervals are optimistic. Role-reversal (flip) outcomes were not evaluated: too few events in daily data to say anything; they are descriptive.

# Round 9: window length on the 50 Nifty constituents (scratch `nifty_window.py`) - SUPERSEDED by round 10, did not replicate

Each symbol's last bars per timeframe (daily, 60m, 15m, 5m, 1m); windows of different length ending at 3 points per symbol; default `find_levels` (p <= 0.05 gate, nsim 100). Each real window is compared with 2 shuffled copies (same bar returns and shapes, order destroyed). n = 150 real / 300 shuffled windows per cell, so one standard error of the excess is about 2 points; end points overlap, so independence is optimistic. An independent JavaScript recomputation in Chrome from the raw CSV reproduced every cell.

Share of windows with at least one significant zone (real / shuffled, excess in points, z):

| Timeframe | Window (bars): real / shuffled |
|---|---|
| 1d | 60: 2.7/1.7; 120: 2.7/4.0; 200: 2.0/3.7; 250: 2.0/4.7; 300: 1.3/2.7; 500: 2.7/2.3 (no excess anywhere) |
| 60m | 60: 3.3/2.0; 125: 6.0/2.3; **200: 6.7/2.3 (+4.3, z 2.0)**; 250: 8.0/5.0; 300: 3.3/3.0; 500: 2.7/1.3 |
| 15m | 100: 3.3/3.0; 150: 2.7/3.0; 250: 3.3/2.0; 300: 4.0/2.0; 500: 2.7/4.7 (no excess anywhere) |
| 5m | 100: 1.3/2.3; 200: 6.7/5.7; **375: 11.3/4.7 (+6.7, z 2.3)**; 500: 7.3/3.7; **750: 7.3/1.7 (+5.7, z 2.5)** |
| 1m | **200: 8.7/3.7 (+5.0, z 2.0)**; **375: 11.3/3.3 (+8.0, z 2.9)**; 750: 3.3/1.7; 1125: 2.7/1.0; 1500: 3.3/1.3 |

Trendlines (significant line in a window) show the same picture, weaker: real 5-7% vs shuffled 3% for 60m 125-300 and daily 300, nothing elsewhere.

Findings
- **False positives are calibrated:** shuffled copies gave 1-6% significant zones and 0.3-4.7% lines at every window, so p-values do not inflate with window length.
- **Daily and 15m: no detectable structure beyond chance at any window.** Window length cannot be tuned there; 60 bars is simply too short for power (synthetic test), 250 is the floor, but nothing on real data favours any length.
- **Intraday fine timeframes carry the only signal:** 1m peaks at one session (375), and the excess is gone at 750+ (levels from earlier sessions are stale); 5m is best at 375-750; 60m at 125-250.
- Caveats: 25 cells, so about one |z| > 2 cell is expected by chance; five positive cells above 2, none negative, all intraday, is coherent but not conclusive. This measures whether structure exists, not whether levels pay off (round 8: they do not).

# Round 10: the stricter re-test of round 9 (scratch `nifty_v2.py`, `v2_analyze.py`)

Changes to round 9: (1) control = **volatility-path-preserving shuffle** (each bar scaled by its centred 20-bar RMS, standardised returns and wick shapes shuffled, rescaled by the original vol path: keeps volatility clustering and the time-of-day pattern, removes order); (2) **non-overlapping** windows (up to 8 per symbol and length, 250-350 windows per cell); (3) inference by **sign-flip permutation over symbols** (symbol = cluster), with the **max over window lengths** as the statistic, so picking the best window is paid for; (4) **holdout**: choose the best window on a random half of the symbols, measure on the other half, 500 splits; (5) a usefulness test: candidate zones (no p gate) vs 3 random same-width bands per zone on the same side, real forward bars (reach within 20 bars, then bounce/break as in round 8), cluster bootstrap over symbols.

Results (zone-hit share, real vs vol-preserving shuffle):
- **No window length in any timeframe shows structure beyond the shuffle.** Any-window test p = 0.82 (1d), 0.59 (60m), 0.98 (15m), 0.99 (5m), 0.32 (1m); none survives (Bonferroni x5 all 1.0). Most cells are negative: real prices produce *fewer* significant zones than the vol-preserving shuffle.
- Round 9's peaks (1m 375: +8.0 pts, 5m 375: +6.7 pts) are gone (1m 375: -3.1, 5m 375: -3.3). They came from volatility clustering and intraday seasonality, which the iid shuffle destroyed. **Do not use the round 9 window recommendations.**
- Holdout: chosen-on-half excess on the other half is negative for 1d, 60m, 15m, 5m (-0.9, -0.2, -1.8, -3.0 pts) and +1.7 for 1m (positive in 86% of splits, but the full any-window test is p = 0.32).
- Calibration finding: the p <= 0.05 gate fires on 5.4% of vol-preserving shuffles pooled (up to 9.9% for 1m 375, 8.1% for 60m 300) versus 4.0% of real windows. The detector's internal iid null is therefore roughly calibrated on average but optimistic under volatility clustering at some lengths.
- Usefulness: 1352 candidate zones vs 2364 random bands, pooled. Bounce|reach +2.3 pts [-1.3, +6.0]; break|reach -3.8 pts [-6.6, -1.1] unmatched, **-2.7 [-5.5, +0.2] after matching distance and timeframe**; bounce +2.2 [-1.4, +6.0]. No detectable effect; effects of up to about 6 points cannot be excluded. Per window length cells (15-90 events) are too small to say anything (CIs +-15 pts).

Conclusion: the data does not identify an "ideal" window length. The 200-bar floor comes only from the synthetic power test (below ~120 bars real planted levels are missed); nothing on real Nifty constituents favours any length, and there is no evidence that detected levels outperform random bands. Limitation: the vol-preserving shuffle is itself an unvalidated control (it produces more zone hits than the iid shuffle), so a better surrogate could change the margin; the usefulness test is underpowered for effects under ~6 points.

# Round 11: volatility-aware null inside the detector

`core::resample` now keeps the volatility path (each bar's return and wick shape divided by the centred 20-bar RMS return, bootstrapped, multiplied by the volatility at the target bar). `vol_null=False` restores the iid bootstrap. Ranges keep the iid null on purpose: a volatility-preserving null explains a tight box away as a low-vol spell (the planted-range tests fail otherwise).

- GARCH(1,1) paths (400, alpha .12, beta .85, no levels): any-zone-or-line false positives **6.8% (iid null) -> 4.2% (volatility-aware)**; zones 4.0% -> 1.8%, lines 3.5% -> 3.2%. The old null was not badly broken on this process (standard error about 1 point); the improvement is modest.
- Nifty 50 windows (round 10 design, 50 symbols, all window lengths): the p <= 0.05 gate now fires on **1.6% of real and 2.5% of volatility-shuffled windows** (was 4.0% / 5.4%), with no timeframe above 2.8%. The detector is now conservative rather than optimistic, and real data still does not exceed the shuffle.
- Cost of the stricter null: fewer zones reach p <= 0.05, so the `p` shown is the more honest number and is meant to be read as a continuous score (viewer slider) instead of a pass/fail gate.

## Accumulation / distribution in the simple viewer
`find_ranges(..., alpha=1.0, kind_alpha=0.05)`: `alpha` now only filters boxes (viewer slider); the Accumulation / Distribution label needs a prior 2-ATR trend plus a money-flow permutation p <= `kind_alpha`. Viewer: accumulation = yellow box, distribution = faint red box with a thick red line on its top edge, other boxes = dashed grey "range". Labelled boxes ignore the max-p slider. HDFCBANK / ICICIBANK / RELIANCE, 15 views: 1 labelled box (ICICIBANK 1m Distribution, money-flow -0.02, i.e. almost no flow), 0 Accumulation, the rest plain ranges.

## Accumulation, manipulation, distribution (AMD) in the simple viewer

`Range` now carries `sweep_bar/sweep_dir/sweep_ext`: the last bar inside a box whose wick passed the box's earlier extreme by 0.25 ATR and whose close came back inside (a stop run), against the breakout when there is one. Spring (low swept) then up-break draws a yellow A box, an orange M band and arrow, and a D leg; upthrust then down-break draws a red A box with a thick top line, M, and a D leg. A D leg whose breakout is back inside the box by the end of the window is drawn grey and labelled FAILED. Counts over HDFCBANK/ICICIBANK/RELIANCE x 5 timeframes: 7 boxes with a stop run, 5 followed by the opposite break, 2 still open. HDFCBANK 1d: the "move up" after a spring failed (price fell), which is why the failed state exists. Descriptive only; no edge tested.

## Round 12: five more stocks, and AMD against shuffled data

TCS, INFY, SBIN, ITC, LT plotted on 1m/5m/15m/1h/1d (25 views): 0 zones with p <= 0.05 (closest TCS 5m, p = 0.08); 12 boxes with a stop run.
AMD vs shuffled bars (50 Nifty stocks, 6 non-overlapping 375-bar 5m windows each = 300 windows, shuffle = bar returns and wick shapes permuted): real 905 boxes, 185 complete sweep-then-opposite-break (20.4%), 78% still beyond the box edge 10 bars after the break; shuffled 931 boxes, 169 complete (18.2%), 75% held. The difference is within noise, so the A -> M -> D pattern appears in random data as often as in real data. The drawing is descriptive only.

## Round 13: chart patterns with entry, stop and target (scratch `study.py`)

`find_chart_patterns` on 3m and 5m bars of Nifty 50 and 49 constituents, 2022-2026. Entry at the break close or retest close, exit at target, stop (stop wins a tie) or session close. Control: 60 random entries per trade, same symbol, half, time of day, direction, and stop/target in ATRs. "Beats random" = mean R edge with a symbol-bootstrap 95% interval above 0 and positive in both halves (before / after 2024-07).
- Bull flag (break and retest) and bull pennant (break) beat random on both timeframes: edge +0.03 to +0.09 R. Bull pennant retest passes on 5m only; rising wedge retest on 3m only (borderline).
- No other pattern / entry does. Bear flags and pennants, the mirror images, do not, so this may be long-side momentum rather than the shape.
- Gross R of the winners is 0.01 to 0.07. Median stop distance is 0.4-0.5% of price, so an assumed 0.05% round-trip cost (about 0.1 R) removes all of it.
- 64 combinations were tried; one or two passes are expected by luck. Thresholds were not tuned.

## Round 14: failed breaks and compression bars (scratch `study14.py`, `flip.py`)

`find_traps` on 3m and 5m bars of Nifty 50 and its constituents, 2022-2026, 15-minute opening range. Entry at the close of the signal bar, 2R target, stop wins a tie, out at the session close. Control as in round 13 (same symbol, half, time of day, direction, stop / target in ATRs); 60 random entries per trade, 5 for the very frequent sources. 68 cells (source x event x timeframe), Holm-corrected bootstrap over symbols, then again over dates because the stocks move together.
- **No cell passes both bootstraps, and none covers an assumed 5 bp round trip.** Best gross result: failed previous-day high on 5m, 4.7 bp per trade.
- Two cells pass the symbol bootstrap only: failed previous-day high on 5m (edge +0.041 R) and opening-range high break on 3m (+0.021 R). Corrected over dates their p is 0.10 and 1.0.
- Turtle Soup, swing (2B), inside, NR4 and NR7 rows, breaks and failures alike, are 0.02 to 0.06 R *worse* than random (corrected p < 0.01). Gross results are -0.1 to -0.6 bp.
- Direction flip (same bars and stop size, opposite side): for 20-bar and swing failures both directions lose, so most of that gap is the stop-wins-a-tie rule on volatile bars. For inside / NR bars 0.02 to 0.05 R of direction remains, against the signal, about half a basis point. Short-term reversal would explain it; not tested.
- Failed highs (shorts) do better than failed lows (longs) at previous-day and opening-range levels: looks like a general short-side drift within the session, not the pattern.
- Busted chart patterns: no gain over random. Busted rising wedges on 3m are clearly worse (-0.12 R).
- Not tested: daily bars, other targets or windows, volume or trend filters. Constants were not tuned.
