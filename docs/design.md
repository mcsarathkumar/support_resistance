# Design (full target, v1 is a slice)

## Full pipeline
1. Validate OHLC (NaN, high >= low), optional log transform, ATR.
2. Multi-scale pivots: fractal (k bars each side) and ATR-threshold zigzag.
3. Horizontal zones: weight pivots (recency decay, volume, bounce amplitude in ATR), 1-D clustering or KDE peaks, zone = [lo, hi] from weighted spread floored by an ATR fraction.
4. Diagonal lines: enumerate same-kind pivot pairs within a lookback; reject if closes violate the line beyond tolerance; count touches; refit with Theil-Sen; dedupe near-identical lines (angle + intercept, non-max suppression). Prune with slope bounds and minimum spacing.
5. Pattern pairing: for each (support, resistance) line pair compute slope relation and intersection x; classify parallel / converging / diverging; require time overlap and price enclosure.
6. Scoring (0-1, comparable across kinds): touches, mean bounce in ATR, recency, age, violations (wick vs close), role reversal, volume confirmation.
7. Deterministic sorted output (no RNG; stable tie-breaks; Theil-Sen over RANSAC).

## Architecture options (deferred until needed)
- Cargo workspace split: `sr-core` (pure Rust, `&[f64]`) + `sr-py` (pyo3/maturin).
- Zero-copy input via the Arrow C Data Interface (`pyo3-arrow`/`arrow`) from pandas/polars/pyarrow.
- Arrow RecordBatch output.
- `rayon` batch across symbols; streaming `update(bar)` API.
- Candidate crates (approved for use when justified): arrow, pyo3-arrow, ndarray, nalgebra (robust fits, intersections), statrs (KDE bandwidth, null tests), rayon, serde. Polars only through Arrow, never a dependency.

## v1 as built
- One crate, lib + cdylib, maturin. Plain Rust functions over `&[f64]`, thin pyo3 wrapper.
- Dependencies: `pyo3` (abi3-py311) and `numpy` only.
- Input: float64 numpy arrays (`df["high"].to_numpy()`). Output: dict of numpy arrays per kind (`zones`, `lines`).
