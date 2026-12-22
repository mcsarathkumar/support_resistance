//! Pure-Rust S/R detection over `&[f64]` slices. No Python types in here.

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
}

impl Default for Config {
    fn default() -> Self {
        Config { k: 3, atr_n: 14, tol: 0.5, zone_width: 1.0, max_age: 250, max_dist: 5.0, min_span: 50, zone_touches: 2, min_touches: 3, max_levels: 3, log: false }
    }
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub lo: f64,
    pub hi: f64,
    /// 1 resistance (above last close), -1 support (below), 0 price is inside.
    pub kind: i8,
    pub touches: usize,
    pub score: f64,
    pub first: usize,
    pub last: usize,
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
    pub touches: usize,
    pub score: f64,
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

/// Newer bars weigh more: linear in (0, 1].
fn recency(x: usize, n: usize) -> f64 {
    (x + 1) as f64 / n as f64
}

fn zones(p: &[Pivot], a: &[f64], last_close: f64, cfg: &Config) -> Vec<Zone> {
    let n = a.len();
    let mut s: Vec<Pivot> = p.to_vec();
    s.sort_by(|u, v| u.y.total_cmp(&v.y));
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        // span cap from the cluster's lowest pivot: gap-chaining merged whole ranges into one band
        let mut j = i + 1;
        while j < s.len() && s[j].y - s[i].y <= cfg.zone_width * a[s[i].x] {
            j += 1;
        }
        let g = &s[i..j];
        if g.len() >= cfg.zone_touches && g.iter().any(|q| q.x + cfg.max_age >= n) {
            let pad = 0.25 * g.iter().map(|q| a[q.x]).sum::<f64>() / g.len() as f64;
            let (lo, hi) = (g[0].y - pad, g[g.len() - 1].y + pad);
            out.push(Zone {
                lo,
                hi,
                kind: if hi < last_close { -1 } else if lo > last_close { 1 } else { 0 },
                touches: g.len(),
                score: g.iter().map(|q| recency(q.x, n)).sum(),
                first: g.iter().map(|q| q.x).min().unwrap(),
                last: g.iter().map(|q| q.x).max().unwrap(),
            });
        }
        i = j;
    }
    out.sort_by(|u, v| v.score.total_cmp(&u.score));
    // overlap suppression, then a cap per side so old resistance can't crowd out support
    let mut kept: Vec<Zone> = vec![];
    let (mut above, mut below) = (0, 0);
    for z in out {
        if kept.iter().any(|k| z.lo < k.hi && k.lo < z.hi) {
            continue;
        }
        let up = (z.lo + z.hi) / 2.0 >= last_close;
        let n_side = if up { &mut above } else { &mut below };
        if *n_side < cfg.max_levels {
            *n_side += 1;
            kept.push(z);
        }
    }
    kept
}

/// `h`, `l`, `c`, `a` must already be in the fit space (log or linear).
fn lines(p: &[Pivot], c: &[f64], a: &[f64], cfg: &Config) -> Vec<Line> {
    let n = c.len();
    let mut out = vec![];
    for high in [true, false] {
        let ps: Vec<Pivot> = p.iter().copied().filter(|q| q.high == high).collect();
        let mut cands: Vec<(Vec<usize>, f64, f64)> = vec![]; // (touching pivot idx, slope, intercept)
        for i in 0..ps.len() {
            for j in i + 1..ps.len() {
                let (u, v) = (ps[i], ps[j]);
                let m = (v.y - u.y) / (v.x - u.x) as f64;
                let at = |x: usize| u.y + m * (x as f64 - u.x as f64);
                // the line must hold on closes from its first pivot to the last bar
                let broken = (u.x..n).any(|x| {
                    let d = c[x] - at(x);
                    let t = cfg.tol * a[x];
                    if high { d > t } else { d < -t }
                });
                if broken {
                    continue;
                }
                let touch: Vec<usize> = (0..ps.len())
                    .filter(|&q| ps[q].x >= u.x && (ps[q].y - at(ps[q].x)).abs() <= cfg.tol * a[ps[q].x])
                    .collect();
                if touch.len() >= cfg.min_touches {
                    cands.push((touch, m, u.y - m * u.x as f64));
                }
            }
        }
        // most touches first; drop candidates whose touches are a subset of a kept one
        cands.sort_by(|u, v| v.0.len().cmp(&u.0.len()));
        let mut kept: Vec<Vec<usize>> = vec![];
        let mut found: Vec<Line> = vec![];
        let mut mb: Vec<(f64, f64)> = vec![]; // (slope, intercept) of accepted lines
        for (t, _, _) in cands {
            // two shared pivots define the same line: keep only the best-scored one
            if kept.iter().any(|k| t.iter().filter(|q| k.contains(q)).count() >= 2) {
                continue;
            }
            // Theil-Sen refit through the touching pivots
            let pts: Vec<(f64, f64)> = t.iter().map(|&q| (ps[q].x as f64, ps[q].y)).collect();
            let mut slopes = vec![];
            for i in 0..pts.len() {
                for j in i + 1..pts.len() {
                    slopes.push((pts[j].1 - pts[i].1) / (pts[j].0 - pts[i].0));
                }
            }
            let m = median(&mut slopes);
            let b = median(&mut pts.iter().map(|(x, y)| y - m * x).collect::<Vec<_>>());
            let (x0, x1) = (ps[t[0]].x, ps[*t.last().unwrap()].x);
            if x1 - x0 < cfg.min_span || x1 + cfg.max_age < n || (b + m * (n - 1) as f64 - c[n - 1]).abs() > cfg.max_dist * a[n - 1] {
                continue;
            }
            // near-duplicate: same value at the last bar and at the older line's start
            let at = |q: &(f64, f64), x: f64| q.1 + q.0 * x;
            if mb.iter().any(|q| {
                (at(q, (n - 1) as f64) - (b + m * (n - 1) as f64)).abs() <= cfg.tol * a[n - 1]
                    && (at(q, x1 as f64) - (b + m * x1 as f64)).abs() <= cfg.tol * a[x1]
            }) {
                continue;
            }
            mb.push((m, b));
            let back = |y: f64| if cfg.log { y.exp() } else { y };
            found.push(Line {
                kind: if high { 1 } else { -1 },
                x0,
                y0: back(b + m * x0 as f64),
                x1,
                y1: back(b + m * x1 as f64),
                slope: m,
                y_last: back(b + m * (n - 1) as f64),
                touches: t.len(),
                score: t.iter().map(|&q| recency(ps[q].x, n)).sum(),
            });
            kept.push(t);
        }
        found.sort_by(|u: &Line, v: &Line| v.score.total_cmp(&u.score));
        found.truncate(cfg.max_levels);
        out.extend(found);
    }
    out
}

pub fn find_levels(h: &[f64], l: &[f64], c: &[f64], cfg: &Config) -> Result<Levels, String> {
    let n = c.len();
    if h.len() != n || l.len() != n {
        return Err("high, low, close must have the same length".into());
    }
    if h.iter().chain(l).chain(c).any(|v| !v.is_finite() || (cfg.log && *v <= 0.0)) {
        return Err("prices must be finite (and > 0 with log=True)".into());
    }
    if h.iter().zip(l).any(|(h, l)| h < l) {
        return Err("high must be >= low".into());
    }
    if n == 0 || cfg.k == 0 || cfg.min_touches < 2 {
        return Err("need n > 0, k >= 1 and min_touches >= 2".into());
    }
    let a = atr(h, l, c, cfg.atr_n);
    let p = pivots(h, l, cfg.k);
    let zones = zones(&p, &a, c[n - 1], cfg);
    let lines = if cfg.log {
        let ln = |v: &[f64]| v.iter().map(|x| x.ln()).collect::<Vec<_>>();
        let lc = ln(c);
        let la: Vec<f64> = a.iter().zip(c).map(|(a, c)| a / c).collect();
        let lp: Vec<Pivot> = p.iter().map(|q| Pivot { y: q.y.ln(), ..*q }).collect();
        lines(&lp, &lc, &la, cfg)
    } else {
        lines(&p, c, &a, cfg)
    };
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
        assert!(r.zones.iter().any(|z| z.lo < 106.0 && z.hi > 106.0 && z.touches >= 5), "{:?}", r.zones);
        assert!(r.zones.iter().any(|z| z.lo < 94.0 && z.hi > 94.0 && z.touches >= 5), "{:?}", r.zones);
    }

    #[test]
    fn rising_channel_gives_support_line_with_true_slope() {
        let (h, l, c) = wave(200, 0.2, 1.0);
        let r = find_levels(&h, &l, &c, &Config::default()).unwrap();
        let s = r.lines.iter().find(|x| x.kind == -1).expect("support line");
        assert!((s.slope - 0.2).abs() < 0.02, "{:?}", s);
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
