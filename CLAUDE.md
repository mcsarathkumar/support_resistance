# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Rust library (with a thin Python wrapper) that finds support/resistance zones, trendlines and price action patterns in OHLC arrays. It is for research: plot candidates with their p-values and describe them. No predictive edge has been found, so never present output as predictive.

## Commands

```sh
CARGO_PROFILE_TEST_OPT_LEVEL=2 cargo test --lib          # all Rust tests; much faster than unoptimised
cargo test --lib traps                                   # one module
cargo test --lib traps::tests::rejects_bad_input         # one test
cargo clippy --all-targets --all-features -- -D warnings  # lint (rules in Cargo.toml)
git config core.hooksPath .githooks                       # once per clone: lint and test before each push

# Python: needs a virtualenv with maturin, numpy, pandas, pytest
maturin develop --release                                # rebuild after any Rust change, or pytest runs the old build
pytest python/tests
pytest python/tests/test_smoke.py::test_traps            # one test

python3 -m http.server -d docs/viz                       # then open /chart.html?spec=examples/nifty50-5m-traps.spec.json
```

- `cargo test` does not compile the Python bindings (they sit behind the `python` feature), so changes to `src/lib.rs` need the maturin build.
- Keep `debug = 1` in the release profile: fully stripped builds fail to load on macOS.
- Do not run `cargo fmt`: the code is not rustfmt-formatted and it would rewrite many files.
- CI (`.github/workflows/wheels.yml`) runs only on `v*` tags or by hand. It builds wheels and runs pytest, including on 32-bit Windows, so pass session ids as explicit `int64`.

## Architecture

Detectors are plain functions over `&[f64]` slices returning `Result<_, String>`. `src/lib.rs` holds all pyo3 code: each wrapper turns numpy arrays into slices, `Err` into `ValueError`, and results into a dict of columns. A new detector needs a module, a wrapper, and registration in the `#[pymodule]` function.

Shared pieces, to reuse rather than rewrite:
- `core::atr`: every price tolerance is in ATRs, which makes results independent of price scale. It is a simple mean, not Wilder's.
- `modes::swings_by`: zigzag swings, each with `confirm`, the first bar at which it was knowable. `structure`, `chartpatterns` and `traps` build on it.
- `core::resample`: random-walk null paths for the permutation p-values. Zones and lines keep the volatility path; ranges deliberately do not (a tight box would be explained away as a quiet spell).
- `modes::Rng`: seeded generator, so results are deterministic.

Layering: `core` (zones, lines) uses `reaction` (sweeps, rejection, role reversal) and `structure`. `chartpatterns` turns swings into shapes with break, retest, stop and target. `traps` runs one break-or-fail rule over levels taken from swings, 20-bar extremes, `session` reference levels, inside/NR bars and `chartpatterns`.

The library has no timestamps. Callers pass period ids (non-decreasing `int64`, such as YYYYMMDD) where sessions matter.

`docs/viz/chart.html` is a generic viewer: a new visual is a new JSON spec (`docs/viz/spec.md`), and a new layer type is one function in its `LAYERS` table.

## Rules

- **No look-ahead.** Output at bar t uses bars <= t. Detectors have a test that compares a prefix of the data with the full run; add one for anything new.
- `find_levels` chooses zones relative to the last close, so its zones describe the last bar only. For history, call it on prefixes.
- No Python scripts in the repo. Studies and spec generators live in a scratch folder; the method and results go in `docs/evaluation-log.md` as a numbered round, including negative results.
- Judge patterns against matched random entries or levels, correct for the number of combinations tried, and allow for stocks moving together on the same day.
- Detection constants are untuned. Say so rather than fitting them to data.

## Docs

- `docs/evaluation-log.md`: what was tested and found. Later rounds overturn earlier ones (round 10 supersedes round 9).
- `docs/taxonomy.md` section E: pattern families, built and not built.
- `docs/roadmap.md`: deferred items and what would trigger each.
- `README.md`: bars to supply per timeframe (`recommended_bars`) and the research-mode settings for `find_levels`.
