//! Market structure: label each confirmed swing HH / LH / EH (highs) or HL / LL / EL (lows) against the
//! previous swing of the same kind, and classify the running trend from the last high + last low.
//! Swings come from the ATR-threshold zigzag in `modes`; each carries the bar where it became knowable.

use crate::core::atr;
use crate::modes::swings_by;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// First swing of its kind: nothing to compare with.
    First,
    /// Higher high.
    HH,
    /// Lower high.
    LH,
    /// Equal high (within `eq_atr`): double top.
    EH,
    /// Higher low.
    HL,
    /// Lower low.
    LL,
    /// Equal low: double bottom.
    EL,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    Unknown,
    /// HH + HL.
    Up,
    /// LH + LL.
    Down,
    /// HH + LL: swings widening (broadening).
    Expanding,
    /// LH + HL: swings narrowing (triangle / coil).
    Contracting,
    /// An equal high or low is in play (range).
    Range,
    /// Close broke the last confirmed swing against the trend (CHoCH); waiting for the next swing to decide.
    Transition,
}

#[derive(Clone, Debug)]
pub struct Labeled {
    pub bar: usize,
    pub price: f64,
    pub high: bool,
    pub confirm: usize,
    pub label: Label,
    /// Trend after this swing is confirmed.
    pub trend: Trend,
}

pub struct StructCfg {
    /// Reversal needed to confirm a swing, in ATRs of the confirming bar.
    pub theta_atr: f64,
    pub atr_n: usize,
    /// Prices within this many ATRs count as equal.
    pub eq_atr: f64,
}

impl Default for StructCfg {
    fn default() -> Self {
        StructCfg { theta_atr: 2.0, atr_n: 14, eq_atr: 0.25 }
    }
}

fn classify(last_high: Label, last_low: Label) -> Trend {
    use Label::*;
    match (last_high, last_low) {
        (First, _) | (_, First) => Trend::Unknown,
        (EH, _) | (_, EL) => Trend::Range,
        (HH, HL) => Trend::Up,
        (LH, LL) => Trend::Down,
        (HH, LL) => Trend::Expanding,
        (LH, HL) => Trend::Contracting,
        _ => Trend::Range,
    }
}

pub fn structure(h: &[f64], l: &[f64], c: &[f64], cfg: &StructCfg) -> Result<Vec<Labeled>, String> {
    let n = c.len();
    if h.len() != n || l.len() != n || n < 2 {
        return Err("need equal-length high/low/close with >= 2 bars".into());
    }
    if h.iter().chain(l).chain(c).any(|v| !v.is_finite()) || h.iter().zip(l).any(|(a, b)| a < b) {
        return Err("prices must be finite with high >= low".into());
    }
    let a = atr(h, l, c, cfg.atr_n);
    let sw = swings_by(h, l, |i| cfg.theta_atr * a[i]);
    let (mut prev_h, mut prev_l): (Option<f64>, Option<f64>) = (None, None);
    let (mut lab_h, mut lab_l) = (Label::First, Label::First);
    let mut out = Vec::with_capacity(sw.len());
    for s in sw {
        let tol = cfg.eq_atr * a[s.confirm];
        let prev = if s.high { prev_h } else { prev_l };
        let label = match prev {
            None => Label::First,
            Some(p) if (s.price - p).abs() <= tol => if s.high { Label::EH } else { Label::EL },
            Some(p) if s.price > p => if s.high { Label::HH } else { Label::HL },
            Some(_) => if s.high { Label::LH } else { Label::LL },
        };
        if s.high {
            prev_h = Some(s.price);
            lab_h = label;
        } else {
            prev_l = Some(s.price);
            lab_l = label;
        }
        out.push(Labeled { bar: s.bar, price: s.price, high: s.high, confirm: s.confirm, label, trend: classify(lab_h, lab_l) });
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Break {
    /// Break of structure: a close beyond the last swing, in the trend's direction (or in a trendless state).
    Bos,
    /// Change of character: a close beyond the last swing, against the trend.
    Choch,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub bar: usize,
    pub kind: Break,
    /// True: close broke above the last confirmed high.
    pub up: bool,
    /// Price of the broken swing.
    pub level: f64,
}

/// The running extreme after the last confirmed swing: not yet a swing, may still be exceeded.
#[derive(Clone, Copy, Debug)]
pub struct Provisional {
    pub bar: usize,
    pub price: f64,
    pub high: bool,
}

pub struct Dynamics {
    /// Trend state at every bar, using only bars <= that bar.
    pub state: Vec<Trend>,
    pub events: Vec<Event>,
    pub provisional: Option<Provisional>,
}

/// Per-bar causal trend state: the confirmed-swing trend, overridden by `Transition` after a close
/// breaks the last opposing swing (each swing can be broken once). Closes, not wicks, so one spike cannot flip it.
pub fn dynamics(h: &[f64], l: &[f64], c: &[f64], cfg: &StructCfg) -> Result<Dynamics, String> {
    let sw = structure(h, l, c, cfg)?;
    let n = c.len();
    let (mut k, mut base, mut transition) = (0, Trend::Unknown, false);
    let (mut last_h, mut last_l): (Option<f64>, Option<f64>) = (None, None);
    let (mut broke_h, mut broke_l) = (false, false);
    let (mut state, mut events) = (Vec::with_capacity(n), Vec::new());
    for t in 0..n {
        while k < sw.len() && sw[k].confirm <= t {
            let s = &sw[k];
            if s.high { last_h = Some(s.price); broke_h = false } else { last_l = Some(s.price); broke_l = false }
            base = s.trend;
            transition = false;
            k += 1;
        }
        if let Some(lv) = last_h.filter(|&v| !broke_h && c[t] > v) {
            broke_h = true;
            let kind = if base == Trend::Down { transition = true; Break::Choch } else { Break::Bos };
            events.push(Event { bar: t, kind, up: true, level: lv });
        }
        if let Some(lv) = last_l.filter(|&v| !broke_l && c[t] < v) {
            broke_l = true;
            let kind = if base == Trend::Up { transition = true; Break::Choch } else { Break::Bos };
            events.push(Event { bar: t, kind, up: false, level: lv });
        }
        state.push(if transition { Trend::Transition } else { base });
    }
    let provisional = sw.last().and_then(|s| {
        let rest = s.bar + 1..n;
        if s.high {
            rest.min_by(|&a, &b| l[a].total_cmp(&l[b])).map(|i| Provisional { bar: i, price: l[i], high: false })
        } else {
            rest.max_by(|&a, &b| h[a].total_cmp(&h[b])).map(|i| Provisional { bar: i, price: h[i], high: true })
        }
    });
    Ok(Dynamics { state, events, provisional })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Piecewise-linear close through the given turning prices, 10 bars per leg; high/low = close +/- 0.2.
    fn path(turns: &[f64]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut c = vec![turns[0]];
        for w in turns.windows(2) {
            for k in 1..=10 {
                c.push(w[0] + (w[1] - w[0]) * k as f64 / 10.0);
            }
        }
        (c.iter().map(|v| v + 0.2).collect(), c.iter().map(|v| v - 0.2).collect(), c)
    }

    fn run(turns: &[f64]) -> Vec<Labeled> {
        let (h, l, c) = path(turns);
        structure(&h, &l, &c, &StructCfg { theta_atr: 2.0, atr_n: 14, eq_atr: 0.25 }).unwrap()
    }

    #[test]
    fn staircase_up_is_hh_hl_and_up() {
        let s = run(&[100.0, 120.0, 110.0, 130.0, 120.0, 140.0, 130.0, 150.0, 140.0, 160.0, 150.0]);
        let highs: Vec<_> = s.iter().filter(|x| x.high).map(|x| x.label).collect();
        let lows: Vec<_> = s.iter().filter(|x| !x.high).map(|x| x.label).collect();
        assert!(highs.len() >= 3 && highs[1..].iter().all(|&l| l == Label::HH), "{highs:?}");
        assert!(lows.len() >= 3 && lows[1..].iter().all(|&l| l == Label::HL), "{lows:?}");
        assert_eq!(s.last().unwrap().trend, Trend::Up);
    }

    #[test]
    fn staircase_down_is_lh_ll_and_down() {
        let s = run(&[160.0, 140.0, 150.0, 130.0, 140.0, 120.0, 130.0, 110.0, 120.0, 100.0, 110.0]);
        assert!(s.iter().filter(|x| x.high).skip(1).all(|x| x.label == Label::LH));
        assert!(s.iter().filter(|x| !x.high).skip(1).all(|x| x.label == Label::LL));
        assert_eq!(s.last().unwrap().trend, Trend::Down);
    }

    #[test]
    fn widening_and_narrowing_swings() {
        let exp = run(&[100.0, 110.0, 95.0, 120.0, 85.0, 130.0, 75.0, 140.0, 65.0]);
        assert_eq!(exp.last().unwrap().trend, Trend::Expanding);
        let con = run(&[100.0, 140.0, 80.0, 130.0, 90.0, 120.0, 100.0, 112.0, 104.0]);
        assert_eq!(con.last().unwrap().trend, Trend::Contracting);
    }

    #[test]
    fn equal_highs_make_a_range() {
        let s = run(&[100.0, 120.0, 105.0, 120.0, 105.0, 120.0, 105.0]);
        assert!(s.iter().any(|x| x.label == Label::EH));
        assert_eq!(s.last().unwrap().trend, Trend::Range);
    }

    #[test]
    fn no_lookahead_prefix_matches_full() {
        let (h, l, c) = path(&[100.0, 120.0, 105.0, 130.0, 110.0, 140.0, 118.0, 150.0, 120.0, 135.0, 100.0]);
        let cfg = StructCfg::default();
        let full = structure(&h, &l, &c, &cfg).unwrap();
        for t in 20..c.len() {
            let pre = structure(&h[..t], &l[..t], &c[..t], &cfg).unwrap();
            let want: Vec<_> = full.iter().filter(|s| s.confirm < t).collect();
            assert_eq!(pre.len(), want.len(), "t={t}");
            assert!(pre.iter().zip(want).all(|(a, b)| a.bar == b.bar && a.label == b.label && a.trend == b.trend), "t={t}");
        }
        assert!(full.iter().all(|s| s.confirm > s.bar));
    }

    #[test]
    fn rally_after_down_flips_to_transition_not_down() {
        // Down staircase, then a rally through the last confirmed lower high with no 2-ATR pullback yet.
        let (h, l, c) = path(&[160.0, 140.0, 150.0, 130.0, 140.0, 120.0, 130.0, 110.0, 120.0, 100.0, 125.0]);
        let cfg = StructCfg::default();
        let d = dynamics(&h, &l, &c, &cfg).unwrap();
        let sw = structure(&h, &l, &c, &cfg).unwrap();
        assert_eq!(sw.last().unwrap().trend, Trend::Down, "confirmed swings alone still say Down");
        assert_eq!(*d.state.last().unwrap(), Trend::Transition);
        assert!(d.events.iter().any(|e| e.kind == Break::Choch && e.up));
        assert!(d.events.iter().any(|e| e.kind == Break::Bos && !e.up), "new lows in a downtrend are BOS");
        assert!(d.provisional.is_some_and(|p| p.high));
    }

    #[test]
    fn dynamics_has_no_lookahead() {
        let (h, l, c) = path(&[100.0, 120.0, 105.0, 130.0, 110.0, 140.0, 118.0, 150.0, 120.0, 135.0, 100.0, 125.0]);
        let cfg = StructCfg::default();
        let full = dynamics(&h, &l, &c, &cfg).unwrap();
        for t in 20..c.len() {
            let pre = dynamics(&h[..t], &l[..t], &c[..t], &cfg).unwrap();
            assert_eq!(pre.state[..], full.state[..t], "state t={t}");
            let want: Vec<_> = full.events.iter().filter(|e| e.bar < t).map(|e| (e.bar, e.kind, e.up)).collect();
            let got: Vec<_> = pre.events.iter().map(|e| (e.bar, e.kind, e.up)).collect();
            assert_eq!(got, want, "events t={t}");
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert!(structure(&[1.0, 2.0], &[1.0], &[1.0, 2.0], &StructCfg::default()).is_err());
        assert!(structure(&[1.0, f64::NAN], &[1.0, 1.0], &[1.0, 1.0], &StructCfg::default()).is_err());
    }
}
