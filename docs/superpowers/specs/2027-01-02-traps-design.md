# Batch 1: failed breaks and compression bars (`find_traps`)

## Context
The user asked for a web survey of price action patterns, then which to build here. Chosen first batch: **failed breaks + compression**. Chosen approach: **one shared engine**.
They fit together because nearly all are one mechanism: a level is known, price breaks it, the break holds or fails.
Outcome wanted: these patterns detected causally in Rust, drawn on the chart, and tested against random entries as in round 13.
Standing rules: causal, mathematical, show candidates, no Python scripts in the repo (scratch only), commit as we go, nothing pushed.

## Approaches considered
- **Shared engine (picked by the user):** one rule set to test, comparable results; entries differ slightly from each author's.
- Separate detectors: most faithful, but about six copies of the same logic.
- Extend existing outputs: smallest, but drops Turtle Soup, 2B, hikkake and NR bars.

## Design

New `src/traps.rs`: `find_traps(h, l, c, day: Option<&[i64]>, or_bars) -> Result<Vec<Trap>, String>`.
Python: `find_traps(high, low, close, day=None, or_bars=3)`.

### Levels (each is a high or a low, valid over bars `from..=until`)
| `source` | Level | Valid |
|---|---|---|
| `Extreme20` (Turtle Soup) | high/low of the previous 20 bars, most recent occurrence, set >= 4 bars earlier | that bar only |
| `Swing` (2B) | swing from `modes::swings_by`, 2 ATR | from `confirm + 1`, max 250 bars |
| `PDH` `PDL` `ORH` `ORL` | `session::reference_levels`; only when `day` is given | level's own `start..=end` |
| `Inside` `NR4` `NR7` `Inside+NR4` `Inside+NR7` | that bar's high and low; NR7 replaces NR4 | next 3 bars |
| chart pattern name, e.g. `DoubleTop` (busted) | `Setup.trigger`, from `find_chart_patterns` | its `brk` bar only |

Definitions: inside = lower high and higher low than the previous bar; NR4/NR7 = range strictly smaller than each of the previous 3/6 bars.
`find_levels` zones are excluded: they are selected relative to the last close, so using them on earlier bars is look-ahead.

### Engine (described for a high; lows mirror)
1. First bar `b` in the valid span with `high > level`. The level is then used up.
2. Close at `b` beyond the level: a **Break**. Otherwise (close at or inside): a **Fail** at `b`.
3. After a break, the first close back at or inside the level within 3 bars is a **Fail** at that bar.
4. Break rows are output only for two-sided sources (inside/NR bars, opening range): trade with the break, stop at the opposite side.
5. Fail rows trade against the break; stop = extreme since `b`.
6. Entry = close of the row's bar. Target = 2R. Skip rows with zero risk.
7. If one bar fails on both sides of the same source, drop both: the order inside the bar is unknown.
8. With `day`: break and failure stay in one session; inside/NR bars, their lookback and trigger do too. Older swing and 20-bar levels may carry over.
9. If one bar gives the same row for several levels of a source, keep the most recent level.

Output row, final at its own bar and never revised: `bar, source, event (Break/Fail), bullish, break_bar, level, stop, target`.

### My calls, to check
- Close-based entry, 2R target, 3-bar failure window, 250-bar swing age: fixed constants, untuned.
- `Inside` + `Fail` is an early hikkake; the classical confirmation waits for a close through the opposite side.
- The 2B rule is from memory; no source was found. It is documented as "failed swing break".
- On daily data leave `day` out: one bar per session leaves no intraday sequence.

### Non-goals
No p-values per trap, no tunable thresholds, no viewer code change, no other pattern families. No claim of an edge.

## Files
- `src/traps.rs` (new): engine and tests
- `src/lib.rs`: `pub mod traps`, `find_traps` wrapper beside `find_chart_patterns`
- `python/tests/test_smoke.py`: one test
- `README.md`, `docs/viz/spec.md`: one sentence and one snippet line; `docs/evaluation-log.md`: round 14
- `docs/superpowers/specs/2027-01-02-traps-design.md`: this design
- `docs/taxonomy.md`: section E, the nine-family catalogue below, as built / not built
- `docs/viz/examples/nifty50-{3m,5m}-traps.spec.json` (generated)

Reuse: `core::atr`, `modes::swings_by`, `session::reference_levels`, `chartpatterns::{find_chart_patterns, Trigger}`.
`reference_levels` wants an open; pass `c`, since only its OPEN and GAP rows use it and those are ignored.

