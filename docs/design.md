# Design (as built)

One crate (lib + cdylib), plain Rust over `&[f64]`, thin pyo3 wrapper; deps are `pyo3` (abi3-py311) and `numpy` only. Everything is causal: output at bar t uses bars <= t.

1. **Input checks:** finite, prices > 0 (the null takes log ratios), high >= low, equal lengths, `atr_n`, `nsim`, `k` >= 1.
2. **Pivots:** k-bar fractals; swings for structure come from an ATR zigzag (`structure.rs`).
3. **Zones:** ATR-clustered pivots, span-capped; a zone breaks on the first close `tol` ATR through it; touches must be `touch_gap` bars apart. Optional structure zones (HL/LH/BOS) merge in.
4. **Lines:** same-side pivot pairs, Theil-Sen refit, slope cap, close-break test, dedupe.
5. **Significance:** max-statistic permutation test. Null = bootstrap of the bars' log-returns and wick shapes with the volatility path kept (`vol_null`, default on). `p = (1 + #{null >= observed}) / (nsim + 1)`; there is no 0-1 score.
6. **Extras (reported, not folded into p):** rejection / wick / core / sweeps / role reversal (`reaction.rs`), previous-period, opening-range, gap, round-number levels and session VWAP (`session.rs`), ranges (`ranges.rs`, iid null on purpose), density modes (`modes.rs`).
7. **Output:** dict of numpy arrays per kind, deterministic for a given `seed`.

Not built: weighted strength score, per-bar incremental API, Arrow I/O, rayon batching.
