# Concepts and corrections

## Mental-model corrections
- **Horizontal zones dominate.** They are the most common and most reliable class. Two-line patterns are a minority.
- **Converging pairs (meeting on the right) are right, but diverging pairs (meeting on the left) also exist.** Parallel pairs never meet.
- **There is no fixed maximum number of levels.** With p pivots there are O(p) candidate zones and O(p^2) candidate lines. The cap comes from scoring + non-maximum suppression (`max_levels`, `min_score`), not from geometry.
- **S/R is scale-dependent.** The same chart yields different levels at different swing sizes. A robust tool runs several pivot scales and merges. (v1 uses one scale, see roadmap.)
- **"Fully mathematical" covers detection and scoring.** Whether a level *predicts* anything must be validated empirically (see validation.md), not assumed.

## Why ATR is the tolerance
Three decisions need a distance: how close two pivots must be to join one zone, how wide a zone is, and how near a bar must come to a line to count as a touch.

- Fixed percent of price: wrong width across symbols and volatility regimes.
- Caller-supplied absolute number: pushes the problem to the user and cannot fit multiple symbols.
- ATR: volatility in price units, so "within 0.3 ATR" means the same on any symbol/timeframe. It makes the package scale-invariant (multiply all prices by c, get the same levels x c).

v1 uses the **simple mean true range** over n bars (no Wilder smoothing), read at each pivot's own bar so old levels use the volatility of their era.

## Decisions (confirmed)
- v1 = horizontal zones + trendlines.
- Volume optional (feature turns on only when present; not in v1).
- Pure price geometry: no moving-average/VWAP module.
- Python wheel: abi3, minimum 3.11.
- Tolerance: simple ATR.
