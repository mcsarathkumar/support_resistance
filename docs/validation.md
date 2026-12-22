# Validation strategy

Goal: as close to correct as possible, and know whether the levels mean anything.

1. **Synthetic planted-level tests**: build series with known bounces/trendlines plus noise; assert they are recovered. *(v1)*
2. **Invariants**: scale invariance (prices x c => same levels x c) *(v1, one assert)*; time-shift invariance; zone lo <= hi; no line violated beyond tolerance. Property-based via `proptest` later.
3. **Golden charts**: a few hand-labelled real NSE charts.
4. **Predictive check (separate question)**: bounce/hold rate of detected levels vs a null of random levels at the same price density, in Python with vectorbt over NSE data.
5. **Benchmarks**: `criterion`; measure, don't promise (aim: 1M bars well under 1s single-thread).
