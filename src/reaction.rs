//! What price did at a zone: rejection quality, wick/body core, liquidity sweeps, and the
//! break -> retest -> flip sequence (role reversal). Every output at bar t uses bars <= t only.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reversal {
    /// Not broken, or broken and never retested.
    None,
    /// Retested after the break, undecided within the window.
    Retest,
    /// Retest rejected on the new side: resistance became support or support became resistance.
    Flipped,
    /// Price closed back through the zone to the old side.
    Failed,
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// Bars after a touch used to measure follow-through.
    pub follow: usize,
    /// Bars after a retest in which a flip or failure must show.
    pub window: usize,
    /// A sweep pokes through by this many ATRs and closes back.
    pub sweep_atr: f64,
    /// Close-break tolerance in ATRs (same as the zone's break rule).
    pub tol: f64,
}

#[derive(Clone, Debug)]
pub struct Reaction {
    /// Mean wick share of the touch bars' range on the defended side (0..1).
    pub wick: f64,
    /// Mean follow-through in ATRs: how far the close `follow` bars later sits away from the zone (NaN if unscored).
    pub rejection: f64,
    /// Touches with `follow` later bars available.
    pub scored: usize,
    /// Wick-to-body core: median pivot price and median body edge of the touch bars.
    pub core_lo: f64,
    pub core_hi: f64,
    pub sweeps: Vec<usize>,
    pub last_tested: usize,
    pub reversal: Reversal,
    pub reversal_bar: Option<usize>,
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 }
}

/// `touches` are the independent touch bars (oldest first, non-empty); `end` is the first close through the zone if `broken`.
#[allow(clippy::too_many_arguments)]
pub fn react(lo: f64, hi: f64, support: bool, touches: &[usize], end: usize, broken: bool, o: &[f64], h: &[f64], l: &[f64], c: &[f64], a: &[f64], p: &Params) -> Reaction {
    let n = c.len();
    let (mut wick, mut ft, mut pivot, mut body) = (vec![], vec![], vec![], vec![]);
    for &x in touches {
        let rng = (h[x] - l[x]).max(1e-12);
        let (top, bot) = (o[x].max(c[x]), o[x].min(c[x]));
        if support {
            wick.push((bot - l[x]) / rng);
            pivot.push(l[x]);
            body.push(bot);
            if x + p.follow < n { ft.push((c[x + p.follow] - hi) / a[x]) }
        } else {
            wick.push((h[x] - top) / rng);
            pivot.push(h[x]);
            body.push(top);
            if x + p.follow < n { ft.push((lo - c[x + p.follow]) / a[x]) }
        }
    }
    let (mp, mb) = (median(pivot), median(body));
    let (core_lo, core_hi) = if support { (mp, mb) } else { (mb, mp) };
    let scan_end = if broken { end } else { n };
    let mut sweeps = vec![];
    let mut last_tested = *touches.last().expect("a zone has touches");
    for x in touches[0]..scan_end {
        if l[x] <= hi && h[x] >= lo {
            last_tested = x;
        }
        let swept = if support { l[x] < lo - p.sweep_atr * a[x] && c[x] >= lo } else { h[x] > hi + p.sweep_atr * a[x] && c[x] <= hi };
        if swept {
            sweeps.push(x);
        }
    }
    let (mut reversal, mut reversal_bar) = (Reversal::None, None);
    if broken {
        if let Some(r) = (end + 1..n).find(|&x| if support { h[x] >= lo } else { l[x] <= hi }) {
            (reversal, reversal_bar) = (Reversal::Retest, Some(r));
            for x in r..(r + p.window + 1).min(n) {
                let back = if support { c[x] > hi + p.tol * a[x] } else { c[x] < lo - p.tol * a[x] };
                let away = if support { c[x] < lo } else { c[x] > hi };
                if back || away {
                    (reversal, reversal_bar) = (if back { Reversal::Failed } else { Reversal::Flipped }, Some(x));
                    break;
                }
            }
        }
    }
    Reaction {
        wick: wick.iter().sum::<f64>() / wick.len() as f64,
        rejection: if ft.is_empty() { f64::NAN } else { ft.iter().sum::<f64>() / ft.len() as f64 },
        scored: ft.len(),
        core_lo,
        core_hi,
        sweeps,
        last_tested,
        reversal,
        reversal_bar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Params = Params { follow: 3, window: 10, sweep_atr: 0.5, tol: 0.5 };

    /// Flat bars at 100 (range 98..102 style), ATR 2 everywhere; edit bars per test.
    fn base(n: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
        (vec![100.0; n], vec![101.0; n], vec![99.0; n], vec![100.0; n], vec![2.0; n])
    }

    #[test]
    fn long_wick_reversals_score_higher_than_closes_at_the_low() {
        // support zone 98.5..99.5 touched at bar 10; wick case: low 98.6, body at the top; doji case: tiny range
        let (mut o, mut h, mut l, mut c, a) = base(30);
        (o[10], h[10], l[10], c[10]) = (100.0, 100.4, 98.6, 100.2);
        for x in 11..30 { c[x] = 102.0 }
        let wick = react(98.5, 99.5, true, &[10], 29, false, &o, &h, &l, &c, &a, &P);
        let (mut o2, mut h2, mut l2, mut c2) = (vec![100.0; 30], vec![101.0; 30], vec![99.0; 30], vec![100.0; 30]);
        (o2[10], h2[10], l2[10], c2[10]) = (99.5, 99.6, 98.6, 98.7); // closes near its low: no rejection
        for x in 11..30 { c2[x] = 99.0 }
        let doji = react(98.5, 99.5, true, &[10], 29, false, &o2, &h2, &l2, &c2, &a, &P);
        assert!(wick.wick > 0.6 && doji.wick < 0.2, "{} {}", wick.wick, doji.wick);
        assert!(wick.rejection > doji.rejection && wick.scored == 1);
        assert!(wick.core_lo <= wick.core_hi);
        let _ = (&mut h, &mut l);
    }

    #[test]
    fn touch_without_follow_bars_is_unscored() {
        let (o, h, l, c, a) = base(12);
        let r = react(98.5, 99.5, true, &[10], 11, false, &o, &h, &l, &c, &a, &P);
        assert_eq!(r.scored, 0);
        assert!(r.rejection.is_nan());
    }

    #[test]
    fn sweep_is_wick_through_and_close_back() {
        let (o, h, mut l, mut c, a) = base(30);
        (l[15], c[15]) = (97.0, 99.8); // 1.5 below lo=98.5 -> 0.75 ATR through, closes back above lo
        (l[20], c[20]) = (97.0, 97.5); // closes below: not a sweep
        let r = react(98.5, 99.5, true, &[10], 29, false, &o, &h, &l, &c, &a, &P);
        assert_eq!(r.sweeps, vec![15]);
    }

    /// Support zone 98.5..99.5 broken at bar 12 (close 95); then bars from 13 per test.
    fn broken_support() -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
        let (o, mut h, mut l, mut c, a) = base(40);
        for x in 12..40 { (h[x], l[x], c[x]) = (96.0, 94.0, 95.0) }
        (l[12], c[12]) = (93.0, 95.0);
        (o, h, l, c, a)
    }

    #[test]
    fn broken_support_retested_and_rejected_flips() {
        let (o, mut h, l, mut c, a) = broken_support();
        (h[20], c[20]) = (99.0, 97.5); // re-enters the zone, closes back below it
        let r = react(98.5, 99.5, true, &[5], 12, true, &o, &h, &l, &c, &a, &P);
        assert_eq!((r.reversal, r.reversal_bar), (Reversal::Flipped, Some(20)));
        let _ = &mut c;
    }

    #[test]
    fn broken_support_retested_and_reclaimed_fails() {
        let (o, mut h, l, mut c, a) = broken_support();
        (h[20], c[20]) = (101.0, 101.0); // closes back above hi + tol*ATR
        let r = react(98.5, 99.5, true, &[5], 12, true, &o, &h, &l, &c, &a, &P);
        assert_eq!((r.reversal, r.reversal_bar), (Reversal::Failed, Some(20)));
    }

    #[test]
    fn no_retest_means_none_and_reversal_is_causal() {
        let (o, mut h, l, mut c, a) = broken_support();
        let r = react(98.5, 99.5, true, &[5], 12, true, &o, &h, &l, &c, &a, &P);
        assert_eq!(r.reversal, Reversal::None);
        (h[20], c[20]) = (99.0, 97.5);
        let full = react(98.5, 99.5, true, &[5], 12, true, &o, &h, &l, &c, &a, &P);
        // a prefix ending before the retest cannot know it; one ending at/after the decision bar agrees with the full series
        let pre = react(98.5, 99.5, true, &[5], 12, true, &o[..19], &h[..19], &l[..19], &c[..19], &a[..19], &P);
        let post = react(98.5, 99.5, true, &[5], 12, true, &o[..22], &h[..22], &l[..22], &c[..22], &a[..22], &P);
        assert_eq!(pre.reversal, Reversal::None);
        assert_eq!((post.reversal, post.reversal_bar), (full.reversal, full.reversal_bar));
        let _ = &mut c;
    }
}
