//! Trading ranges (consolidation boxes) and an accumulation / distribution reading of each box.
//! Everything is causal: a box opens when a window of bars qualifies, grows with the bars inside it,
//! and closes `brk_bars` closes after price leaves it. The reading uses only the bars inside the box so far.

// shortcut: ranges keep the iid null; a volatility-preserving null explains a tight box away as a low-vol spell. Revisit if ranges are used for inference.
use crate::core::{atr, resample};
use crate::modes::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Prior decline, and volume flows to closes near the highs (CMF > 0, permutation-significant).
    Accumulation,
    /// Prior advance, and volume flows to closes near the lows (CMF < 0, permutation-significant).
    Distribution,
    /// A box without a significant, trend-consistent volume reading.
    Range,
}

#[derive(Clone, Debug)]
pub struct Range {
    pub start: usize,
    /// Last bar inside the box (the last bar of the data while still open).
    pub end: usize,
    /// Bar on which the breakout was confirmed; `None` while the box is open.
    pub confirm: Option<usize>,
    pub lo: f64,
    pub hi: f64,
    /// 1 broke up, -1 broke down, 0 still open.
    pub breakout: i8,
    pub kind: Kind,
    /// Chaikin money flow over the box so far: sum(CLV * volume) / sum(volume), in [-1, 1].
    pub cmf: f64,
    /// Permutation p-value of the CMF in the direction of `kind` (shuffling volume across the box's bars).
    pub cmf_p: f64,
    /// Move over the `drift_bars` before the box, in ATRs (NaN when there is not enough history).
    pub drift: f64,
    /// Tightest qualifying `min_len`-bar window inside the box: its close range in ATRs.
    pub width_atr: f64,
    /// Chance the tightest qualifying window of a random walk with the same returns is at least this tight
    /// (min-statistic over all its windows, so the search itself is accounted for).
    pub p: f64,
    /// Manipulation: the last bar inside the box whose wick pushed past the box's earlier extreme and whose close came
    /// back inside (a stop run). With a breakout it is the one against the breakout direction; `None` if there is none.
    pub sweep_bar: Option<usize>,
    /// +1 the high was swept (upthrust), -1 the low was swept (spring), 0 none.
    pub sweep_dir: i8,
    /// Wick extreme of the sweep bar (its high for +1, its low for -1); NaN if none.
    pub sweep_ext: f64,
}

pub struct RangeCfg {
    pub atr_n: usize,
    /// Bars in the opening window.
    pub min_len: usize,
    /// Max close range of the opening window, in ATRs.
    pub max_width: f64,
    /// Max efficiency ratio |net move| / path length of the opening window (low = no drift).
    pub er_max: f64,
    /// A bar touches an edge when its high/low is within this many ATRs of the window's extreme.
    pub edge_tol: f64,
    /// Edge touches closer than this many bars count once; each edge needs two.
    pub touch_gap: usize,
    /// A close this many ATRs beyond the box is outside.
    pub brk_atr: f64,
    /// Consecutive outside closes that end the box.
    pub brk_bars: usize,
    /// Bars before the box over which prior drift is measured.
    pub drift_bars: usize,
    /// Prior drift (ATRs) needed to call it a decline or an advance.
    pub drift_atr: f64,
    /// Boxes with a box p-value above this are dropped (1.0 keeps all, e.g. for a viewer slider).
    pub alpha: f64,
    /// Money-flow p-value needed to label a box Accumulation / Distribution instead of Range; independent of `alpha`.
    pub kind_alpha: f64,
    /// A wick must pass the box's earlier extreme by this many ATRs to count as a sweep.
    pub sweep_atr: f64,
    pub nsim: usize,
    pub seed: u64,
    pub lookback: usize,
}

impl Default for RangeCfg {
    fn default() -> Self {
        RangeCfg { atr_n: 14, min_len: 30, max_width: 4.0, er_max: 0.3, edge_tol: 0.5, touch_gap: 5, brk_atr: 0.5, brk_bars: 2, drift_bars: 30, drift_atr: 2.0, alpha: 0.05, kind_alpha: 0.05, sweep_atr: 0.25, nsim: 200, seed: 0, lookback: 500 }
    }
}

pub(crate) struct Raw {
    pub start: usize,
    pub end: usize,
    pub confirm: Option<usize>,
    pub lo: f64,
    pub hi: f64,
    pub breakout: i8,
    pub width_atr: f64,
}

fn edge_touches(vals: impl Iterator<Item = (usize, bool)>, gap: usize) -> usize {
    let (mut n, mut last) = (0, None::<usize>);
    for (i, hit) in vals {
        if hit && last.map_or(true, |l| i - l >= gap) {
            n += 1;
            last = Some(i);
        }
    }
    n
}

/// Does the window ending at `t` qualify as a box opening? Returns its close range in ATRs.
fn opens(h: &[f64], l: &[f64], c: &[f64], a: &[f64], t: usize, cfg: &RangeCfg) -> Option<f64> {
    let s = t + 1 - cfg.min_len;
    let (cmax, cmin) = c[s..=t].iter().fold((f64::MIN, f64::MAX), |(x, y), &v| (x.max(v), y.min(v)));
    let width = (cmax - cmin) / a[t];
    let path: f64 = (s + 1..=t).map(|i| (c[i] - c[i - 1]).abs()).sum();
    if width > cfg.max_width || path == 0.0 || (c[t] - c[s]).abs() / path > cfg.er_max {
        return None;
    }
    let top = h[s..=t].iter().cloned().fold(f64::MIN, f64::max);
    let bot = l[s..=t].iter().cloned().fold(f64::MAX, f64::min);
    let tol = cfg.edge_tol * a[t];
    let up = edge_touches((s..=t).map(|i| (i, h[i] >= top - tol)), cfg.touch_gap);
    let dn = edge_touches((s..=t).map(|i| (i, l[i] <= bot + tol)), cfg.touch_gap);
    (up >= 2 && dn >= 2).then_some(width)
}

pub(crate) fn detect(h: &[f64], l: &[f64], c: &[f64], cfg: &RangeCfg) -> Vec<Raw> {
    let n = c.len();
    let a = atr(h, l, c, cfg.atr_n);
    let (mut out, mut t) = (vec![], cfg.min_len.saturating_sub(1));
    while t < n {
        let Some(width_atr) = (t + 1 >= cfg.min_len).then(|| opens(h, l, c, &a, t, cfg)).flatten() else {
            t += 1;
            continue;
        };
        let s = t + 1 - cfg.min_len;
        let hi0 = h[s..=t].iter().cloned().fold(f64::MIN, f64::max);
        let lo0 = l[s..=t].iter().cloned().fold(f64::MAX, f64::min);
        let (mut lo, mut hi, mut run, mut dir) = (lo0, hi0, 0usize, 0i8);
        let (mut closed, mut tight) = (None, width_atr);
        for u in t + 1..n {
            if let Some(w) = opens(h, l, c, &a, u, cfg) {
                tight = tight.min(w);
            }
            let d = if c[u] > hi + cfg.brk_atr * a[u] { 1 } else if c[u] < lo - cfg.brk_atr * a[u] { -1 } else { 0 };
            if d == 0 {
                run = 0;
                // only a close inside the band stretches it; letting the 0.5 ATR grace zone stretch it would
                // ratchet the box down (or up) with a steady drift
                if c[u] >= lo && c[u] <= hi {
                    hi = hi.max(h[u]);
                    lo = lo.min(l[u]);
                }
            } else {
                run = if d == dir { run + 1 } else { 1 };
                dir = d;
                if run == cfg.brk_bars {
                    closed = Some((u, d));
                    break;
                }
            }
        }
        match closed {
            Some((u, d)) => {
                out.push(Raw { start: s, end: u + 1 - cfg.brk_bars, confirm: Some(u), lo, hi, breakout: d, width_atr: tight });
                t = u + cfg.min_len; // next window starts after the confirm bar
            }
            None => {
                out.push(Raw { start: s, end: n - 1, confirm: None, lo, hi, breakout: 0, width_atr: tight });
                break;
            }
        }
    }
    out
}

/// Tightest qualifying window anywhere in the path (infinity if none): the null statistic.
fn tightest(h: &[f64], l: &[f64], c: &[f64], cfg: &RangeCfg) -> f64 {
    let a = atr(h, l, c, cfg.atr_n);
    (cfg.min_len.saturating_sub(1)..c.len()).filter(|&t| t + 1 >= cfg.min_len).filter_map(|t| opens(h, l, c, &a, t, cfg)).fold(f64::INFINITY, f64::min)
}

/// Last stop run inside the box (bars `start + min_len ..= end`, so the box is already known): the wick passes the
/// highest high / lowest low of the box so far by `sweep_atr` ATRs and the close comes back inside it.
/// With a breakout only sweeps against it count (a spring before an up-break, an upthrust before a down-break).
fn sweep(h: &[f64], l: &[f64], c: &[f64], a: &[f64], r: &Raw, cfg: &RangeCfg) -> (Option<usize>, i8, f64) {
    let (mut hi, mut lo, mut out) = (f64::MIN, f64::MAX, (None, 0i8, f64::NAN));
    for u in r.start..=r.end {
        if u >= r.start + cfg.min_len {
            let m = cfg.sweep_atr * a[u];
            if h[u] > hi + m && c[u] <= hi && r.breakout <= 0 {
                out = (Some(u), 1, h[u]);
            } else if l[u] < lo - m && c[u] >= lo && r.breakout >= 0 {
                out = (Some(u), -1, l[u]);
            }
        }
        hi = hi.max(h[u]);
        lo = lo.min(l[u]);
    }
    out
}

/// Chaikin money flow: close location value (-1 close at the low, +1 at the high) weighted by volume.
fn cmf(clv: &[f64], v: &[f64]) -> f64 {
    let tot: f64 = v.iter().sum();
    if tot > 0.0 { clv.iter().zip(v).map(|(x, y)| x * y).sum::<f64>() / tot } else { 0.0 }
}

pub fn find_ranges(h: &[f64], l: &[f64], c: &[f64], v: &[f64], cfg: &RangeCfg) -> Result<Vec<Range>, String> {
    let n = c.len();
    if h.len() != n || l.len() != n || v.len() != n {
        return Err("high, low, close, volume must have the same length".into());
    }
    if h.iter().chain(l).chain(c).chain(v).any(|x| !x.is_finite() || *x < 0.0) || h.iter().zip(l).any(|(a, b)| a < b) {
        return Err("prices must be finite with high >= low; volume finite and >= 0".into());
    }
    let w = n.saturating_sub(cfg.lookback);
    let (h, l, c, v) = (&h[w..], &l[w..], &c[w..], &v[w..]);
    let n = c.len();
    if n < cfg.min_len || h.iter().chain(l).chain(c).any(|x| *x <= 0.0) {
        return Ok(vec![]);
    }
    let a = atr(h, l, c, cfg.atr_n);
    let raw = detect(h, l, c, cfg);
    // min-statistic over every window of each null path: also accounts for how many windows were searched
    let mut rng = Rng(cfg.seed);
    let mut null: Vec<f64> = (0..cfg.nsim)
        .map(|_| {
            let (hh, ll, cc) = resample(h, l, c, &mut rng, false);
            tightest(&hh, &ll, &cc, cfg)
        })
        .collect();
    null.sort_by(f64::total_cmp);
    let clv: Vec<f64> = (0..n).map(|i| if h[i] > l[i] { ((c[i] - l[i]) - (h[i] - c[i])) / (h[i] - l[i]) } else { 0.0 }).collect();
    let mut out = vec![];
    for r in raw {
        let p = (1 + null.iter().filter(|&&x| x <= r.width_atr).count()) as f64 / (cfg.nsim + 1) as f64;
        if p > cfg.alpha {
            continue;
        }
        let (cl, vo) = (&clv[r.start..=r.end], &v[r.start..=r.end]);
        let m = cmf(cl, vo);
        let mut rng = Rng(cfg.seed ^ (r.start as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut vs = vo.to_vec();
        let (mut ge, mut le) = (1usize, 1usize);
        for _ in 0..cfg.nsim {
            for i in (1..vs.len()).rev() {
                vs.swap(i, rng.below(i + 1));
            }
            let x = cmf(cl, &vs);
            ge += (x >= m) as usize;
            le += (x <= m) as usize;
        }
        let (p_up, p_dn) = (ge as f64 / (cfg.nsim + 1) as f64, le as f64 / (cfg.nsim + 1) as f64);
        let drift = if r.start >= cfg.drift_bars { (c[r.start] - c[r.start - cfg.drift_bars]) / a[r.start] } else { f64::NAN };
        let (kind, cmf_p) = if drift <= -cfg.drift_atr && m > 0.0 && p_up <= cfg.kind_alpha {
            (Kind::Accumulation, p_up)
        } else if drift >= cfg.drift_atr && m < 0.0 && p_dn <= cfg.kind_alpha {
            (Kind::Distribution, p_dn)
        } else {
            (Kind::Range, if m >= 0.0 { p_up } else { p_dn })
        };
        let (sweep_bar, sweep_dir, sweep_ext) = sweep(h, l, c, &a, &r, cfg);
        out.push(Range { sweep_bar: sweep_bar.map(|x| x + w), sweep_dir, sweep_ext, start: r.start + w, end: r.end + w, confirm: r.confirm.map(|x| x + w), lo: r.lo, hi: r.hi, breakout: r.breakout, kind, cmf: m, cmf_p, drift, width_atr: r.width_atr, p });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform(rng: &mut Rng) -> f64 {
        (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// `down` bars falling from 130 to 100, then `flat` bars of noise around 100 (+/- 1.5), then a 3-bar break up.
    /// Volume goes with the close's position in the bar when `flow` is true, else is constant.
    fn series(down: usize, flat: usize, flow: bool, seed: u64) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut rng = Rng(seed);
        let mut c: Vec<f64> = (0..down).map(|i| 130.0 - 30.0 * i as f64 / down as f64 + 1.5 * (uniform(&mut rng) - 0.5)).collect();
        for i in 0..flat {
            c.push(100.0 + 3.0 * (uniform(&mut rng) - 0.5) + 0.0 * i as f64);
        }
        for k in 1..=4 {
            c.push(100.0 + 6.0 * k as f64);
        }
        // inside the range the close sits near the high when it is high in the range (close location value),
        // and with `flow` the volume is larger on those bars too
        let clv: Vec<f64> = (0..c.len()).map(|i| if i >= down { ((c[i] - 100.0) / 1.5).clamp(-1.0, 1.0) } else { 0.0 }).collect();
        let h: Vec<f64> = (0..c.len()).map(|i| c[i] + 1.0 - 0.8 * clv[i]).collect();
        let l: Vec<f64> = (0..c.len()).map(|i| c[i] - 1.0 - 0.8 * clv[i]).collect();
        let v = (0..c.len()).map(|i| if flow && i >= down { 1000.0 + 600.0 * clv[i] + 100.0 * uniform(&mut rng) } else { 1000.0 }).collect();
        (h, l, c, v)
    }

    #[test]
    fn planted_accumulation_after_a_decline() {
        let (h, l, c, v) = series(80, 90, true, 3);
        let r = find_ranges(&h, &l, &c, &v, &RangeCfg::default()).unwrap();
        let b = r.iter().find(|b| b.start >= 70 && b.start < 120).unwrap_or_else(|| panic!("{r:?}"));
        assert_eq!(b.kind, Kind::Accumulation, "{b:?}");
        assert_eq!(b.breakout, 1);
        assert!(b.drift <= -2.0 && b.cmf > 0.0 && b.cmf_p <= 0.05, "{b:?}");
    }

    #[test]
    fn spring_inside_the_box_is_a_sweep_before_an_upside_break() {
        let (mut h, mut l, c, v) = series(80, 90, false, 3);
        let low = l[110..140].iter().cloned().fold(f64::MAX, f64::min);
        l[140] = low - 4.0; // wick far below everything so far, close unchanged
        h[120] = h[120].min(h[119]); // keep the high side quiet
        let r = find_ranges(&h, &l, &c, &v, &RangeCfg::default()).unwrap();
        let b = r.iter().find(|b| b.start >= 70 && b.start < 120).unwrap_or_else(|| panic!("{r:?}"));
        assert_eq!((b.sweep_bar, b.sweep_dir, b.breakout), (Some(140), -1, 1), "{b:?}");
        assert_eq!(b.sweep_ext, low - 4.0);
        // the same bar before the box is established, or in a box that breaks down, is not reported
        let r2 = find_ranges(&h[..139], &l[..139], &c[..139], &v[..139], &RangeCfg::default()).unwrap();
        assert!(r2.iter().all(|b| b.sweep_bar != Some(140)));
    }

    #[test]
    fn flat_volume_is_just_a_range() {
        let (h, l, c, v) = series(80, 90, false, 3);
        let r = find_ranges(&h, &l, &c, &v, &RangeCfg::default()).unwrap();
        assert!(!r.is_empty() && r.iter().all(|b| b.kind == Kind::Range), "{r:?}");
    }

    #[test]
    fn boxes_have_no_lookahead() {
        let (h, l, c, _) = series(60, 100, true, 5);
        let cfg = RangeCfg::default();
        let full = detect(&h, &l, &c, &cfg);
        for t in 40..c.len() {
            let pre = detect(&h[..t], &l[..t], &c[..t], &cfg);
            // boxes closed before t are identical; a box still open at t starts at the same bar
            for b in &pre {
                match b.confirm {
                    Some(_) => assert!(full.iter().any(|f| f.start == b.start && f.end == b.end && f.confirm == b.confirm && f.lo == b.lo && f.hi == b.hi), "t={t}"),
                    None => assert!(full.iter().any(|f| f.start == b.start), "t={t}"),
                }
            }
            let want = full.iter().filter(|f| f.confirm.is_some_and(|x| x < t)).count();
            assert_eq!(pre.iter().filter(|b| b.confirm.is_some()).count(), want, "t={t}");
        }
    }

    #[test]
    fn steady_drift_does_not_ratchet_the_box() {
        let mut rng = Rng(11);
        let mut c: Vec<f64> = (0..40).map(|_| 100.0 + 3.0 * (uniform(&mut rng) - 0.5)).collect();
        c.extend((1..=60).map(|i| 100.0 - 0.4 * i as f64 + 1.0 * (uniform(&mut rng) - 0.5)));
        let (h, l): (Vec<f64>, Vec<f64>) = (c.iter().map(|x| x + 0.8).collect(), c.iter().map(|x| x - 0.8).collect());
        let r = detect(&h, &l, &c, &RangeCfg::default());
        let b = r.first().expect("a box on the flat part");
        assert!(b.confirm.is_some() && b.breakout == -1 && b.lo > 96.0 && b.end < 60, "{:?}", (b.start, b.end, b.confirm, b.lo, b.hi));
    }

    #[test]
    fn random_walks_rarely_yield_boxes() {
        let hits = (0..300u64).filter(|&s| {
            let mut rng = Rng(900 + s);
            let mut x = 100.0;
            let c: Vec<f64> = (0..400).map(|_| { x += 2.0 * (uniform(&mut rng) - 0.5); x }).collect();
            let (h, l): (Vec<f64>, Vec<f64>) = (c.iter().map(|v| v + 0.4).collect(), c.iter().map(|v| v - 0.4).collect());
            !find_ranges(&h, &l, &c, &vec![1000.0; 400], &RangeCfg { nsim: 100, ..RangeCfg::default() }).unwrap().is_empty()
        }).count();
        eprintln!("range false-positive walks: {hits}/300");
        assert!(hits <= 30, "{hits}/300");
    }

    #[test]
    fn rejects_bad_input() {
        assert!(find_ranges(&[1.0], &[1.0], &[1.0], &[], &RangeCfg::default()).is_err());
        assert!(find_ranges(&[1.0], &[1.0], &[1.0], &[-1.0], &RangeCfg::default()).is_err());
    }
}
