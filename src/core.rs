//! Pure-Rust S/R detection over `&[f64]` slices. No Python types in here.

use crate::modes::Rng;
use crate::reaction::{react, Params, Reversal};

#[derive(Clone, Debug)]
pub struct Config {
    /// Fractal window: a pivot is the extreme of `k` bars on each side.
    pub k: usize,
    /// Bars in the simple-ATR average.
    pub atr_n: usize,
    /// Tolerance in ATRs: trendline touch distance and duplicate-line distance.
    pub tol: f64,
    /// Max zone span in ATRs (a zone never grows wider than this before padding).
    pub zone_width: f64,
    /// Drop levels whose last touch is older than this many bars.
    pub max_age: usize,
    /// Min bars between a trendline's first and last touch.
    pub min_span: usize,
    /// Drop trendlines that end further than this many ATRs from the last close.
    pub max_dist: f64,
    /// Minimum pivots in a zone.
    pub zone_touches: usize,
    /// Minimum touches on a trendline.
    pub min_touches: usize,
    /// Cap per side: zones above/below price, and support/resistance lines.
    pub max_levels: usize,
    /// Fit trendlines in log-price space.
    pub log: bool,
    /// Trendline touch distance in ATRs (`tol` is the close-break tolerance and duplicate distance).
    pub touch_tol: f64,
    /// Touches closer than this many bars count as one (a double pivot is not two confirmations).
    pub touch_gap: usize,
    /// Largest allowed |slope| in ATRs per bar.
    pub max_slope: f64,
    /// Largest gap between consecutive touches as a fraction of the touch span.
    pub spread: f64,
    /// Significance level of the random-walk null test.
    pub alpha: f64,
    /// Null simulations per side.
    pub nsim: usize,
    pub seed: u64,
    /// Only the last `lookback` bars are analysed.
    pub lookback: usize,
    /// Bars after a touch used to measure follow-through (rejection).
    pub follow: usize,
    /// Bars after a retest of a broken zone in which a flip or failure must show.
    pub window: usize,
    /// A sweep pokes through a zone by this many ATRs and closes back.
    pub sweep_atr: f64,
    /// Also emit zones from confirmed HL/LH swings and broken (BOS) levels, merged into overlapping pivot zones.
    pub structure: bool,
    /// Null model keeps the volatility path (clustering, time-of-day pattern); false = iid bootstrap.
    pub vol_null: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { k: 3, atr_n: 14, tol: 0.5, zone_width: 1.0, max_age: 250, max_dist: 5.0, min_span: 50, zone_touches: 3, min_touches: 3, max_levels: 3, log: false, touch_tol: 0.25, touch_gap: 10, max_slope: 0.1, spread: 0.6, alpha: 0.05, nsim: 200, seed: 0, lookback: 500, follow: 3, window: 10, sweep_atr: 0.5, structure: false, vol_null: true }
    }
}

/// Candle counts per timeframe: `(min, detect, context)`.
/// `min`: below it the detector misses real planted levels (synthetic power test, round 7).
/// `detect`: bars to analyse (`lookback`). `context`: bars to supply so previous-day/week/month levels have prior sessions.
/// A convention from the power floor and session coverage, not an empirical optimum (rounds 9-10 found none).
pub fn recommended_bars(timeframe: &str) -> Option<(usize, usize, usize)> {
    match timeframe.to_ascii_lowercase().as_str() {
        "1m" | "1min" | "1minute" => Some((200, 375, 1125)),
        "5m" | "5min" | "5minute" => Some((200, 375, 750)),
        "15m" | "15min" | "15minute" => Some((200, 250, 500)),
        "60m" | "1h" | "60min" | "60minute" | "1hour" => Some((125, 250, 250)),
        "1d" | "d" | "daily" | "1day" => Some((200, 250, 250)),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub lo: f64,
    pub hi: f64,
    /// 1 resistance (above last close), -1 support (below), 0 price is inside.
    pub kind: i8,
    /// Independent pivots (>= `touch_gap` bars apart) inside the zone before it was broken.
    pub touches: usize,
    /// Chance a random walk with the same bars' returns yields a band this well touched (max-statistic test).
    pub p: f64,
    /// First and last pivot bar.
    pub first: usize,
    pub last: usize,
    /// Rectangle's right edge: the bar of the first close through the zone, or the last bar if intact.
    pub end: usize,
    pub broken: bool,
    /// Side the zone defends: -1 support, 1 resistance (`kind` is relative to the last close instead).
    pub defends: i8,
    /// Where the zone came from: "PIVOT" (clustered swing pivots), "HL"/"LH" (structure), "BOS", joined by '+' when merged.
    pub source: String,
    /// Mean wick share of touch bars on the defended side, and mean follow-through in ATRs over `scored` touches (NaN if none).
    pub wick: f64,
    pub rejection: f64,
    pub scored: usize,
    /// Wick-to-body core (median pivot price .. median body edge of the touch bars).
    pub core_lo: f64,
    pub core_hi: f64,
    /// Bars that poked through the zone and closed back.
    pub sweeps: Vec<usize>,
    pub last_tested: usize,
    /// Break -> retest -> flip sequence for broken zones.
    pub reversal: Reversal,
    pub reversal_bar: Option<usize>,
}

impl Zone {
    /// Descriptive label from the touch count (doc rule 3); more touches is not stronger.
    pub fn class(&self) -> &'static str {
        match self.touches { 0 | 1 => "Potential", 2 => "Developing", 3 => "Established", 4 | 5 => "Repeatedly tested", _ => "Heavily tested" }
    }
    /// Active / Broken (closed through, no resolution) / Flipped (retest rejected on the new side).
    pub fn status(&self) -> &'static str {
        match (self.broken, self.reversal) { (false, _) => "Active", (true, Reversal::Flipped) => "Flipped", _ => "Broken" }
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    /// 1 resistance, -1 support.
    pub kind: i8,
    pub x0: usize,
    pub y0: f64,
    pub x1: usize,
    pub y1: f64,
    /// Per-bar slope (log-price units if `Config::log`).
    pub slope: f64,
    /// Line value (price) at the last bar.
    pub y_last: f64,
    /// Independent touches (>= `touch_gap` bars apart).
    pub touches: usize,
    /// Chance a random walk with the same bars' returns yields a line this well supported (max-statistic test).
    pub p: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Levels {
    pub zones: Vec<Zone>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Copy)]
struct Pivot {
    x: usize,
    y: f64,
    high: bool,
}

/// Simple mean true range over the last `n` bars (no Wilder smoothing).
pub(crate) fn atr(h: &[f64], l: &[f64], c: &[f64], n: usize) -> Vec<f64> {
    let tr: Vec<f64> = (0..h.len())
        .map(|i| {
            let r = h[i] - l[i];
            if i == 0 { r } else { r.max((h[i] - c[i - 1]).abs()).max((l[i] - c[i - 1]).abs()) }
        })
        .collect();
    let mut cum = vec![0.0; tr.len() + 1];
    for (i, t) in tr.iter().enumerate() {
        cum[i + 1] = cum[i] + t;
    }
    (0..tr.len())
        .map(|i| {
            let s = (i + 1).saturating_sub(n);
            (cum[i + 1] - cum[s]) / (i + 1 - s) as f64
        })
        .collect()
}

fn pivots(h: &[f64], l: &[f64], k: usize) -> Vec<Pivot> {
    let n = h.len();
    let mut out = vec![];
    if n < 2 * k + 1 {
        return out;
    }
    for i in k..n - k {
        // strict on the left, non-strict on the right so a flat top yields one pivot
        if (i - k..i).all(|j| h[j] < h[i]) && (i + 1..=i + k).all(|j| h[j] <= h[i]) {
            out.push(Pivot { x: i, y: h[i], high: true });
        }
        if (i - k..i).all(|j| l[j] > l[i]) && (i + 1..=i + k).all(|j| l[j] >= l[i]) {
            out.push(Pivot { x: i, y: l[i], high: false });
        }
    }
    out
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 }
}

struct Cluster {
    /// Independent touches, oldest first.
    t: Vec<Pivot>,
    lo: f64,
    hi: f64,
    first: usize,
    last: usize,
    end: usize,
    broken: bool,
    support: bool,
}

/// Span-capped clusters of pivot prices (from each cluster's lowest pivot: gap-chaining merged whole ranges
/// into one band). A zone ends at the first close `tol` ATRs through it on the side its pivots defend;
/// pivots after that belong to a different story and are dropped. Touches closer than `touch_gap` count once.
fn clusters(p: &[Pivot], a: &[f64], c: &[f64], cfg: &Config) -> Vec<Cluster> {
    let n = c.len();
    let mut s: Vec<Pivot> = p.to_vec();
    s.sort_by(|u, v| u.y.total_cmp(&v.y));
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        let mut j = i + 1;
        while j < s.len() && s[j].y - s[i].y <= cfg.zone_width * a[s[i].x] {
            j += 1;
        }
        let mut g: Vec<Pivot> = s[i..j].to_vec();
        i = j;
        g.sort_by_key(|q| q.x);
        let support = g.iter().filter(|q| !q.high).count() * 2 > g.len();
        let pad = 0.25 * g.iter().map(|q| a[q.x]).sum::<f64>() / g.len() as f64;
        let (lo, hi) = (g.iter().map(|q| q.y).fold(f64::INFINITY, f64::min) - pad, g.iter().map(|q| q.y).fold(f64::NEG_INFINITY, f64::max) + pad);
        let brk = (g[0].x..n).find(|&x| if support { c[x] < lo - cfg.tol * a[x] } else { c[x] > hi + cfg.tol * a[x] });
        let end = brk.unwrap_or(n - 1);
        let mut t: Vec<Pivot> = vec![];
        for q in g.iter().filter(|q| q.x < end) {
            if t.last().is_none_or(|l| q.x - l.x >= cfg.touch_gap) {
                t.push(*q);
            }
        }
        if let (Some(f), Some(l)) = (t.first(), t.last()) {
            out.push(Cluster { lo, hi, first: f.x, last: l.x, end, broken: brk.is_some(), support, t });
        }
    }
    out
}

fn null_max_zone_touches(h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> Vec<usize> {
    let mut rng = Rng(cfg.seed);
    let mut v: Vec<usize> = (0..cfg.nsim)
        .map(|_| {
            let (hh, ll, cc) = resample(h, l, c, &mut rng, cfg.vol_null);
            let (a, p) = (atr(&hh, &ll, &cc, cfg.atr_n), pivots(&hh, &ll, cfg.k));
            clusters(&p, &a, &cc, cfg).iter().map(|k| k.t.len()).max().unwrap_or(0)
        })
        .collect();
    v.sort_unstable();
    v
}

fn zones(o: &[f64], h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> Vec<Zone> {
    let n = c.len();
    let (a, p) = (atr(h, l, c, cfg.atr_n), pivots(h, l, cfg.k));
    let null = null_max_zone_touches(h, l, c, cfg);
    let pval = |k: usize| (1 + null.iter().filter(|&&v| v >= k).count()) as f64 / (cfg.nsim + 1) as f64;
    let last_close = c[n - 1];
    let prm = Params { follow: cfg.follow, window: cfg.window, sweep_atr: cfg.sweep_atr, tol: cfg.tol };
    let mut out: Vec<Zone> = clusters(&p, &a, c, cfg)
        .into_iter()
        .filter(|k| k.t.len() >= cfg.zone_touches && pval(k.t.len()) <= cfg.alpha && k.last + cfg.max_age >= n)
        .map(|k| {
            let xs: Vec<usize> = k.t.iter().map(|q| q.x).collect();
            let r = react(k.lo, k.hi, k.support, &xs, k.end, k.broken, o, h, l, c, &a, &prm);
            Zone {
                lo: k.lo,
                hi: k.hi,
                kind: if k.hi < last_close { -1 } else if k.lo > last_close { 1 } else { 0 },
                touches: k.t.len(),
                p: pval(k.t.len()),
                first: k.first,
                last: k.last,
                end: k.end,
                broken: k.broken,
                defends: if k.support { -1 } else { 1 },
                source: "PIVOT".into(),
                wick: r.wick,
                rejection: r.rejection,
                scored: r.scored,
                core_lo: r.core_lo,
                core_hi: r.core_hi,
                sweeps: r.sweeps,
                last_tested: r.last_tested,
                reversal: r.reversal,
                reversal_bar: r.reversal_bar,
            }
        })
        .collect();
    // intact zones first, then best supported, then most recent
    out.sort_by(|u, v| u.broken.cmp(&v.broken).then(v.touches.cmp(&u.touches)).then(v.last.cmp(&u.last)));
    // overlap suppression among zones alive at the same time, then a cap per side
    let mut kept: Vec<Zone> = vec![];
    let (mut above, mut below) = (0, 0);
    for z in out {
        if kept.iter().any(|k| z.lo < k.hi && k.lo < z.hi && z.first <= k.end && k.first <= z.end) {
            continue;
        }
        let n_side = if (z.lo + z.hi) / 2.0 >= last_close { &mut above } else { &mut below };
        if *n_side < cfg.max_levels {
            *n_side += 1;
            kept.push(z);
        }
    }
    kept
}

/// Zones from market structure: each confirmed HL (support) and LH (resistance), and each level a close broke
/// (BOS/CHoCH: the broken swing, now a flip candidate). One-touch levels, so `p` is 1.0 (untested, descriptive).
fn structure_zones(o: &[f64], h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> Vec<Zone> {
    use crate::structure::{dynamics, structure, Label, StructCfg};
    let n = c.len();
    let (sc, a) = (StructCfg { atr_n: cfg.atr_n, ..StructCfg::default() }, atr(h, l, c, cfg.atr_n));
    let (Ok(sw), Ok(dy)) = (structure(h, l, c, &sc), dynamics(h, l, c, &sc)) else { return vec![] };
    let prm = Params { follow: cfg.follow, window: cfg.window, sweep_atr: cfg.sweep_atr, tol: cfg.tol };
    let last_close = c[n - 1];
    let mk = |bar: usize, price: f64, support: bool, end: Option<usize>, source: &str| {
        let pad = 0.25 * a[bar];
        let (lo, hi) = (price - pad, price + pad);
        let brk = end.or_else(|| (bar..n).find(|&x| if support { c[x] < lo - cfg.tol * a[x] } else { c[x] > hi + cfg.tol * a[x] }));
        let e = brk.unwrap_or(n - 1);
        let r = react(lo, hi, support, &[bar], e, brk.is_some(), o, h, l, c, &a, &prm);
        Zone { lo, hi, kind: if hi < last_close { -1 } else if lo > last_close { 1 } else { 0 }, touches: 1, p: 1.0, first: bar, last: bar, end: e, broken: brk.is_some(),
            defends: if support { -1 } else { 1 }, source: source.into(), wick: r.wick, rejection: r.rejection, scored: r.scored, core_lo: r.core_lo, core_hi: r.core_hi,
            sweeps: r.sweeps, last_tested: r.last_tested, reversal: r.reversal, reversal_bar: r.reversal_bar }
    };
    let mut out = vec![];
    for s in &sw {
        match (s.label, s.high) {
            (Label::HL, false) => out.push(mk(s.bar, s.price, true, None, "HL")),
            (Label::LH, true) => out.push(mk(s.bar, s.price, false, None, "LH")),
            _ => {}
        }
    }
    for e in &dy.events {
        // the swing the close broke: latest confirmed swing of that side at this price, known before the event
        #[allow(clippy::float_cmp)] // e.level is a copy of a swing price
        if let Some(s) = sw.iter().rev().find(|s| s.high == e.up && s.price == e.level && s.confirm <= e.bar) {
            out.push(mk(s.bar, e.level, !e.up, Some(e.bar), "BOS"));
        }
    }
    out
}

/// Fold structure zones into pivot zones: an overlapping (price and time) pair becomes one zone with both sources.
fn merge_structure(mut zs: Vec<Zone>, st: Vec<Zone>) -> Vec<Zone> {
    for s in st {
        match zs.iter_mut().find(|z| z.defends == s.defends && s.lo < z.hi && z.lo < s.hi && s.first <= z.end && z.first <= s.end) {
            Some(z) => if !z.source.split('+').any(|t| t == s.source) { z.source = format!("{}+{}", z.source, s.source) },
            None => zs.push(s),
        }
    }
    zs
}

struct Cand {
    /// Indices into the side's pivots: independent touches, oldest first.
    t: Vec<usize>,
}

/// Every pivot-pair line that survives the geometric rules, with its independent touches.
/// `ps` are one side's pivots in fit space; `c`, `a` likewise. Used on real data and on null paths.
fn candidates(ps: &[Pivot], high: bool, c: &[f64], a: &[f64], cfg: &Config) -> Vec<Cand> {
    let n = c.len();
    let mut out = vec![];
    for i in 0..ps.len() {
        for j in i + 1..ps.len() {
            let (u, v) = (ps[i], ps[j]);
            if v.x - u.x < cfg.touch_gap {
                continue;
            }
            let m = (v.y - u.y) / (v.x - u.x) as f64;
            if m.abs() > cfg.max_slope * a[n - 1] {
                continue;
            }
            let at = |x: usize| u.y + m * (x as f64 - u.x as f64);
            // the line must hold on closes from its first pivot to the last bar
            let broken = (u.x..n).any(|x| {
                let d = c[x] - at(x);
                if high { d > cfg.tol * a[x] } else { d < -cfg.tol * a[x] }
            });
            if broken {
                continue;
            }
            let mut t: Vec<usize> = vec![];
            for q in i..ps.len() {
                if (ps[q].y - at(ps[q].x)).abs() <= cfg.touch_tol * a[ps[q].x] && t.last().is_none_or(|&l| ps[q].x - ps[l].x >= cfg.touch_gap) {
                    t.push(q);
                }
            }
            let span = ps[*t.last().expect("the line passes through its first pivot")].x - u.x;
            let widest = t.windows(2).map(|w| ps[w[1]].x - ps[w[0]].x).max().unwrap_or(0);
            if t.len() >= 2 && span >= cfg.min_span && widest as f64 <= cfg.spread * span as f64 {
                out.push(Cand { t });
            }
        }
    }
    out
}

/// Pivots (fit space), closes and ATRs for the lines search.
fn line_inputs(h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> (Vec<Pivot>, Vec<f64>, Vec<f64>) {
    let a = atr(h, l, c, cfg.atr_n);
    let p = pivots(h, l, cfg.k);
    if cfg.log {
        let la = a.iter().zip(c).map(|(a, c)| a / c).collect();
        (p.iter().map(|q| Pivot { y: q.y.ln(), ..*q }).collect(), c.iter().map(|x| x.ln()).collect(), la)
    } else {
        (p, c.to_vec(), a)
    }
}

/// Null path: a bootstrap of the bars with their volatility path kept. Each bar's log-return and wick shape are
/// divided by the local volatility (centred RMS of returns over `VOL_WIN` bars), resampled with replacement, and
/// multiplied back by the volatility at the target bar. This keeps volatility clustering and time-of-day
/// seasonality (an iid shuffle destroys both, which made ordinary clustered data look "structured") and removes
/// everything else, so it is still a random walk with no levels. `vol = false` gives the old iid bootstrap.
const VOL_WIN: usize = 20;
pub(crate) fn resample(h: &[f64], l: &[f64], c: &[f64], rng: &mut Rng, vol: bool) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let n = c.len();
    let m = n - 1;
    let bar = |i: usize| ((c[i] / c[i - 1]).ln(), (h[i] / c[i]).ln(), (l[i] / c[i]).ln());
    // sig[i], i in 1..n: centred RMS of returns (cumulative sums keep it O(n)); flat 1.0 for the iid null
    let mut sig = vec![1.0; n];
    if vol {
        let mut cum = vec![0.0; n + 1];
        for i in 1..n {
            let r = bar(i).0;
            cum[i + 1] = cum[i] + r * r;
        }
        let global = (cum[n] / m as f64).sqrt().max(1e-12);
        for (i, s) in sig.iter_mut().enumerate().skip(1) {
            let (a, b) = (i.saturating_sub(VOL_WIN / 2).max(1), (i + VOL_WIN / 2).min(n - 1));
            *s = if b + 1 - a >= 5 { ((cum[b + 1] - cum[a]) / (b + 1 - a) as f64).sqrt().max(1e-12) } else { global };
        }
    }
    let (mut hh, mut ll, mut cc) = (vec![h[0]], vec![l[0]], vec![c[0]]);
    while cc.len() < n {
        let j = cc.len();
        let k = 1 + rng.below(m);
        let (r, uh, ul) = bar(k);
        let f = sig[j] / sig[k];
        let nc = cc[j - 1] * (r * f).exp();
        cc.push(nc);
        hh.push(nc * (uh * f).exp());
        ll.push(nc * (ul * f).exp());
    }
    (hh, ll, cc)
}

/// `[resistance, support]`: for each side, the sorted max-touch counts over `nsim` random-walk paths.
fn null_max_touches(h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> [Vec<usize>; 2] {
    let mut rng = Rng(cfg.seed);
    let (mut res, mut sup) = (vec![], vec![]);
    for _ in 0..cfg.nsim {
        let (hh, ll, cc) = resample(h, l, c, &mut rng, cfg.vol_null);
        let (p, fc, fa) = line_inputs(&hh, &ll, &cc, cfg);
        for (high, dst) in [(true, &mut res), (false, &mut sup)] {
            let ps: Vec<Pivot> = p.iter().copied().filter(|q| q.high == high).collect();
            dst.push(candidates(&ps, high, &fc, &fa, cfg).iter().map(|k| k.t.len()).max().unwrap_or(0));
        }
    }
    res.sort_unstable();
    sup.sort_unstable();
    [res, sup]
}

fn lines(h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> Vec<Line> {
    let n = c.len();
    let (p, fc, fa) = line_inputs(h, l, c, cfg);
    let null = null_max_touches(h, l, c, cfg);
    let back = |y: f64| if cfg.log { y.exp() } else { y };
    let mut out = vec![];
    for (side, high) in [true, false].into_iter().enumerate() {
        let ps: Vec<Pivot> = p.iter().copied().filter(|q| q.high == high).collect();
        // max-statistic p-value: also controls for the number of candidate lines searched
        let pval = |k: usize| (1 + null[side].iter().filter(|&&v| v >= k).count()) as f64 / (cfg.nsim + 1) as f64;
        let mut cands: Vec<Cand> = candidates(&ps, high, &fc, &fa, cfg).into_iter().filter(|k| k.t.len() >= cfg.min_touches && pval(k.t.len()) <= cfg.alpha).collect();
        cands.sort_by(|u, v| v.t.len().cmp(&u.t.len()).then(v.t.last().cmp(&u.t.last())));
        let mut found: Vec<Line> = vec![];
        let mut mb: Vec<(f64, f64, usize)> = vec![]; // (slope, intercept, first touch) of accepted lines
        let mut taken: Vec<Vec<usize>> = vec![];
        for k in cands {
            // two shared pivots define the same line; a fan of lines through the same swing highs is one idea, not several
            if taken.iter().any(|t| k.t.iter().filter(|q| t.contains(q)).count() >= 2) {
                continue;
            }
            // Theil-Sen refit through the touching pivots
            let pts: Vec<(f64, f64)> = k.t.iter().map(|&q| (ps[q].x as f64, ps[q].y)).collect();
            let mut slopes = vec![];
            for i in 0..pts.len() {
                for j in i + 1..pts.len() {
                    slopes.push((pts[j].1 - pts[i].1) / (pts[j].0 - pts[i].0));
                }
            }
            let m = median(&mut slopes);
            let b = median(&mut pts.iter().map(|(x, y)| y - m * x).collect::<Vec<_>>());
            let (x0, x1) = (ps[k.t[0]].x, ps[*k.t.last().expect("a candidate line has touches")].x);
            let broken = (x0..n).any(|x| {
                let d = fc[x] - (b + m * x as f64);
                if high { d > cfg.tol * fa[x] } else { d < -cfg.tol * fa[x] }
            });
            if broken || x1 + cfg.max_age < n || (b + m * (n - 1) as f64 - fc[n - 1]).abs() > cfg.max_dist * fa[n - 1] {
                continue;
            }
            // near-duplicate: same value at the last bar, or at the later of the two starts
            let at = |q: &(f64, f64, usize), x: f64| q.1 + q.0 * x;
            if mb.iter().any(|q| {
                let later = q.2.max(x0);
                let xs = later as f64;
                (at(q, (n - 1) as f64) - (b + m * (n - 1) as f64)).abs() <= cfg.tol * fa[n - 1] || (at(q, xs) - (b + m * xs)).abs() <= cfg.tol * fa[later]
            }) {
                continue;
            }
            mb.push((m, b, x0));
            taken.push(k.t.clone());
            found.push(Line {
                kind: if high { 1 } else { -1 },
                x0,
                y0: back(b + m * x0 as f64),
                x1,
                y1: back(b + m * x1 as f64),
                slope: m,
                y_last: back(b + m * (n - 1) as f64),
                touches: k.t.len(),
                p: pval(k.t.len()),
            });
        }
        found.truncate(cfg.max_levels);
        out.extend(found);
    }
    out
}

/// Without opens, a bar is assumed to open at the previous close (gap-free); this only affects wick/body measures.
pub fn find_levels(h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> Result<Levels, String> {
    let o: Vec<f64> = (0..c.len()).map(|i| if i == 0 { c[0] } else { c[i - 1] }).collect();
    find_levels_ohlc(&o, h, l, c, cfg)
}

pub fn find_levels_ohlc(o: &[f64], h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> Result<Levels, String> {
    let n = c.len();
    if h.len() != n || l.len() != n || o.len() != n {
        return Err("open, high, low, close must have the same length".into());
    }
    // the significance null takes log price ratios, so non-positive prices (spreads, bad ticks) would give NaN paths and fake significance
    if h.iter().chain(l).chain(o).chain(c).any(|v| !v.is_finite() || *v <= 0.0) {
        return Err("prices must be finite and > 0".into());
    }
    if h.iter().zip(l).any(|(h, l)| h < l) {
        return Err("high must be >= low".into());
    }
    if n == 0 || cfg.k == 0 || cfg.min_touches < 2 || cfg.atr_n == 0 || cfg.nsim == 0 {
        return Err("need n > 0, k >= 1, min_touches >= 2, atr_n >= 1 and nsim >= 1".into());
    }
    // only the last `lookback` bars; indices are shifted back at the end
    let w = n.saturating_sub(cfg.lookback);
    let (o, h, l, c) = (&o[w..], &h[w..], &l[w..], &c[w..]);
    let n = c.len();
    if n < 2 {
        return Ok(Levels::default());
    }
    let mut zones = zones(o, h, l, c, cfg);
    if cfg.structure {
        zones = merge_structure(zones, structure_zones(o, h, l, c, cfg));
    }
    let mut lines = lines(h, l, c, cfg);
    for z in &mut zones {
        z.first += w;
        z.last += w;
        z.end += w;
        z.last_tested += w;
        z.reversal_bar = z.reversal_bar.map(|b| b + w);
        z.sweeps.iter_mut().for_each(|b| *b += w);
    }
    for q in &mut lines {
        q.x0 += w;
        q.x1 += w;
    }
    Ok(Levels { zones, lines })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sine wave (period 20, amplitude 5) around a drifting midline; high/low = close +/- 1.
    fn wave(n: usize, drift: f64, scale: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let c: Vec<f64> = (0..n)
            .map(|x| scale * (100.0 + drift * x as f64 + 5.0 * (std::f64::consts::TAU * x as f64 / 20.0).sin()))
            .collect();
        let h = c.iter().map(|v| v + scale).collect();
        let l = c.iter().map(|v| v - scale).collect();
        (h, l, c)
    }

    #[test]
    fn flat_range_gives_two_zones() {
        let (h, l, c) = wave(200, 0.0, 1.0);
        let r = find_levels(&h, &l, &c, &Config::default()).unwrap();
        assert!(r.zones.iter().any(|z| z.lo < 106.0 && z.hi > 106.0 && z.touches >= 5 && !z.broken && z.end == 199), "{:?}", r.zones);
        assert!(r.zones.iter().any(|z| z.lo < 94.0 && z.hi > 94.0 && z.touches >= 5), "{:?}", r.zones);
    }

    #[test]
    fn zones_carry_reaction_fields() {
        let (h, l, c) = wave(200, 0.0, 1.0);
        let r = find_levels(&h, &l, &c, &Config::default()).unwrap();
        let z = r.zones.iter().find(|z| z.lo < 106.0 && z.hi > 106.0).unwrap();
        assert_eq!((z.defends, z.status(), z.class()), (1, "Active", "Heavily tested"));
        assert!(z.scored >= 4 && z.rejection > 0.0, "{z:?}");
        assert!(z.core_lo <= z.core_hi && z.last_tested >= z.last);
    }

    #[test]
    fn structure_zones_are_tagged_causal_and_merge_with_pivot_zones() {
        let (h, l, c) = wave(300, 0.2, 1.0);
        let base = Config { nsim: 50, ..Config::default() };
        let plain = find_levels(&h, &l, &c, &base).unwrap();
        let with = find_levels(&h, &l, &c, &Config { structure: true, ..base.clone() }).unwrap();
        assert!(with.zones.len() > plain.zones.len());
        assert!(with.zones.iter().any(|z| z.source == "HL" || z.source == "LH"), "{:?}", with.zones.iter().map(|z| &z.source).collect::<Vec<_>>());
        assert!(with.zones.iter().all(|z| z.first <= z.end && z.end < 300));
        // a structure zone found on a prefix never ends beyond that prefix
        let pre = find_levels(&h[..200], &l[..200], &c[..200], &Config { structure: true, ..base }).unwrap();
        assert!(pre.zones.iter().all(|z| z.end < 200 && z.last_tested < 200));
    }

    #[test]
    fn rising_channel_gives_support_line_with_true_slope() {
        let (h, l, c) = wave(200, 0.2, 1.0);
        let r = find_levels(&h, &l, &c, &Config::default()).unwrap();
        let s = r.lines.iter().find(|x| x.kind == -1).expect("support line");
        assert!((s.slope - 0.2).abs() < 0.02, "{s:?}");
        assert!(r.lines.iter().any(|x| x.kind == 1 && (x.slope - 0.2).abs() < 0.02));
    }

    #[test]
    fn scale_invariant() {
        let (h, l, c) = wave(200, 0.2, 1.0);
        let (h2, l2, c2) = wave(200, 0.2, 10.0);
        let (a, b) = (
            find_levels(&h, &l, &c, &Config::default()).unwrap(),
            find_levels(&h2, &l2, &c2, &Config::default()).unwrap(),
        );
        assert_eq!(a.zones.len(), b.zones.len());
        assert_eq!(a.lines.len(), b.lines.len());
        for (x, y) in a.zones.iter().zip(&b.zones) {
            assert_eq!(x.touches, y.touches);
            assert!((x.lo * 10.0 - y.lo).abs() < 1e-6);
        }
    }

    fn random_walk(n: usize, seed: u64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut rng = Rng(seed);
        let mut u = || (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        let (mut c, mut h, mut l) = (vec![100.0], vec![100.5], vec![99.5]);
        for _ in 1..n {
            let z = (-2.0 * u().max(1e-12).ln()).sqrt() * (std::f64::consts::TAU * u()).cos();
            let nc = c[c.len() - 1] + z;
            c.push(nc);
            h.push(nc + 0.5 * u());
            l.push(nc - 0.5 * u());
        }
        (h, l, c)
    }

    #[test]
    fn random_walks_rarely_yield_lines() {
        let cfg = Config { nsim: 100, ..Config::default() };
        let hits = (0..60u64).filter(|&s| {
            let (h, l, c) = random_walk(400, 1000 + s);
            !find_levels(&h, &l, &c, &cfg).unwrap().lines.is_empty()
        }).count();
        eprintln!("line false-positive walks: {hits}/60");
        // two sides at alpha 0.05 each, so up to ~10% by design; a heuristic filter would be far higher
        assert!(hits <= 9, "false-positive walks: {hits}/60");
    }

    #[test]
    fn every_line_has_three_independent_touches_and_small_p() {
        let (h, l, c) = wave(300, 0.2, 1.0);
        let r = find_levels(&h, &l, &c, &Config::default()).unwrap();
        assert!(!r.lines.is_empty());
        for q in &r.lines {
            assert!(q.touches >= 3 && q.x1 - q.x0 >= 50 && q.p <= 0.05, "{q:?}");
        }
    }

    /// Noise reflected between two walls; the walls move down by `shift` at `at`.
    fn walled(n: usize, at: usize, shift: f64, seed: u64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut rng = Rng(seed);
        let mut u = || (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        let (mut x, mut c) = (100.0, vec![]);
        for i in 0..n {
            let (lo, hi) = if i < at { (98.5, 101.5) } else { (98.5 - shift, 101.5 - shift) };
            x += 2.8 * (u() - 0.5) + if i == at { -shift } else { 0.0 };
            if x < lo { x = 2.0 * lo - x }
            if x > hi { x = 2.0 * hi - x }
            c.push(x);
        }
        (c.iter().map(|v| v + 0.5).collect(), c.iter().map(|v| v - 0.5).collect(), c)
    }

    #[test]
    fn cluster_ends_at_the_break_and_drops_later_pivots() {
        // tests the geometry directly; significance is covered by the flat-range and random-walk tests
        let (h, l, c) = walled(500, 250, 30.0, 7);
        let (a, p) = (atr(&h, &l, &c, 14), pivots(&h, &l, 3));
        let cs = clusters(&p, &a, &c, &Config::default());
        let old = cs.iter().find(|k| k.lo < 99.0 && k.hi > 97.0 && k.first < 200 && k.t.len() >= 10).expect("old support");
        assert!(old.broken && old.end >= 250 && old.end < 262 && old.last < old.end, "{:?}", (old.first, old.last, old.end));
        let new = cs.iter().find(|k| k.lo < 69.5 && k.hi > 67.0 && k.t.len() >= 10).expect("new support");
        assert!(!new.broken && new.first >= 250 && new.end == 499);
    }

    #[test]
    fn random_walks_rarely_yield_zones() {
        let cfg = Config { nsim: 100, ..Config::default() };
        let hits = (0..60u64).filter(|&s| {
            let (h, l, c) = random_walk(400, 5000 + s);
            !find_levels(&h, &l, &c, &cfg).unwrap().zones.is_empty()
        }).count();
        eprintln!("zone false-positive walks: {hits}/60");
        assert!(hits <= 12, "false-positive walks: {hits}/60");
    }

    #[test]
    fn no_fan_of_lines_through_the_same_pivots() {
        let cfg = Config { alpha: 1.0, nsim: 20, min_span: 20, touch_gap: 5, spread: 0.8, max_slope: 0.3, touch_tol: 0.4, tol: 0.75, ..Config::default() };
        for seed in 0..15u64 {
            let (h, l, c) = random_walk(200, 300 + seed);
            let r = find_levels(&h, &l, &c, &cfg).unwrap();
            for (i, a) in r.lines.iter().enumerate() {
                for b in &r.lines[i + 1..] {
                    assert!(!(a.kind == b.kind && a.x0 == b.x0 && a.x1 == b.x1), "seed {seed}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn lines_have_no_lookahead() {
        let (h, l, c) = wave(400, 0.15, 1.0);
        let cfg = Config { nsim: 50, ..Config::default() };
        // a line found on a prefix only uses bars up to that prefix: its touches end before the prefix end
        for t in [250, 300, 350] {
            for q in &find_levels(&h[..t], &l[..t], &c[..t], &cfg).unwrap().lines {
                assert!(q.x1 < t);
            }
        }
    }

    #[test]
    fn recommended_bars_are_consistent() {
        for tf in ["1m", "5m", "15m", "1h", "1d", "Daily", "60minute"] {
            let (min, detect, context) = recommended_bars(tf).unwrap();
            assert!(min <= detect && detect <= context, "{tf}");
        }
        assert!(recommended_bars("3w").is_none());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(find_levels(&[1.0], &[2.0], &[1.0], &Config::default()).is_err());
        assert!(find_levels(&[1.0, 2.0], &[1.0], &[1.0], &Config::default()).is_err());
        assert!(find_levels(&[f64::NAN], &[1.0], &[1.0], &Config::default()).is_err());
    }

    #[test]
    fn log_mode_runs() {
        let (h, l, c) = wave(200, 0.2, 1.0);
        let cfg = Config { log: true, ..Config::default() };
        assert!(!find_levels(&h, &l, &c, &cfg).unwrap().lines.is_empty());
    }
}
