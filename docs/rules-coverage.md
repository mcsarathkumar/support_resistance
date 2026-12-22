# Coverage of `support_and_resistance_rules.md` (Python snippets ignored)

| Doc item | Status | Where |
|---|---|---|
| R1/R2 confirmed pivots, no lookahead | Done | `core::pivots`, `structure::swings_by`; prefix tests |
| R3 independent touches + labels | Done | `touch_gap`; `Zone::class()` (Potential .. Heavily tested) |
| R4 rejection strength | Done | `reaction::react`: wick share, follow-through (ATRs, `follow` bars later; unscored until those bars exist) |
| R5 ATR clustering | Done (zone width 1.0 ATR, not 0.15) | `core::clusters` |
| R6 wick vs body | Done | `core_lo/core_hi` = median pivot price .. median body edge of the touch bars; zone `lo/hi` stay wick-based. Without `open`, bars are assumed to open at the previous close |
| R7-R9 diagonal lines | Done | `core::lines` (>=3 touches, slope cap, break rule, p-value) |
| R10/R11 HH HL LH LL | Done | `structure`; HL/LH also emitted as zones with `structure=True` |
| R12/R13 BOS, CHoCH | Done | `structure::dynamics`; broken level emitted as a zone (source `BOS`) |
| R14/R15 role reversal | Done | `Zone.reversal` = None / Retest / Flipped / Failed after a close-break; `status()` = Active / Broken / Flipped |
| Liquidity sweep | Done | `Zone.sweeps`: wick through by `sweep_atr`, close back |
| Sec 6 reference levels | Done | `session::reference_levels`: PDH PDL PDC, week/month H/L, day open, opening range, gap, round numbers; `session::vwap`. Caller passes period ids; the Nifty index has no volume so VWAP is NaN |
| Sec 7 steps 1-14 | Done | zones extend until a close-break; overlapping structure zones merge into pivot zones (`source` joined with `+`) |
| Sec 7 step 15 per-bar recompute | Not offered | every call analyses the series it is given; replay prefixes to get per-bar history |
| Sec 9 multi-timeframe | Caller-side | zones carry a `timeframe` label you pass in; confluence is built in the viewer generator, with no joint p-value |
| Sec 11 zone record | Mostly | `id`, `source`, `status`, `last_tested`, `timeframe` present; `parent_id` not implemented |
| Sec 8 weighted 0-100 score | Deliberately not done | p-values replace it; the doc calls the weights untested hypotheses |
| Sec 10, 13 entries/exits, options | Out of scope | detection only |

Defaults (`follow` 3 bars, retest `window` 10 bars, `sweep_atr` 0.5) are untuned.
