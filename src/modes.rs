//! Persistence swings (ATR-threshold zigzag) and density modes with a block-bootstrap random-walk null.
//! A mode's p-value = fraction of null paths whose strongest mode is at least as strong.

use crate::core::atr;

/// splitmix64: deterministic, no dependency.
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    #[allow(clippy::cast_possible_truncation)] // the result is below n, so it fits
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

/// A confirmed swing. `confirm` is the first bar at which it was knowable (no look-ahead before it).
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub bar: usize,
    pub price: f64,
    pub high: bool,
    pub confirm: usize,
}

/// Zigzag swings; a swing is confirmed by a reversal of at least `theta(i)` (price units) seen at bar `i`.
pub fn swings_by(h: &[f64], l: &[f64], theta: impl Fn(usize) -> f64) -> Vec<Swing> {
    let (mut pts, mut hi, mut lo, mut dir) = (vec![], 0usize, 0usize, 0i8);
    for i in 1..h.len() {
        if h[i] > h[hi] {
            hi = i;
        }
        if l[i] < l[lo] {
            lo = i;
        }
        if dir >= 0 && h[hi] - l[i] >= theta(i) && hi < i {
            pts.push(Swing { bar: hi, price: h[hi], high: true, confirm: i });
            dir = -1;
            lo = i;
            hi = i;
        } else if dir <= 0 && h[i] - l[lo] >= theta(i) && lo < i {
            pts.push(Swing { bar: lo, price: l[lo], high: false, confirm: i });
            dir = 1;
            hi = i;
            lo = i;
        }
    }
    pts
}

/// Zigzag swings with a constant threshold: (bar, price, is_high).
pub fn swings(h: &[f64], l: &[f64], theta: f64) -> Vec<(usize, f64, bool)> {
    swings_by(h, l, |_| theta).into_iter().map(|s| (s.bar, s.price, s.high)).collect()
}

const GRID: usize = 400;

/// Gaussian-kernel density of `prices`; returns (grid, density, indices of local maxima).
fn density(prices: &[f64], bw: f64) -> (Vec<f64>, Vec<f64>, Vec<usize>) {
    let lo = prices.iter().copied().fold(f64::INFINITY, f64::min) - 3.0 * bw;
    let hi = prices.iter().copied().fold(f64::NEG_INFINITY, f64::max) + 3.0 * bw;
    let xs: Vec<f64> = (0..GRID).map(|i| lo + (hi - lo) * i as f64 / (GRID - 1) as f64).collect();
    let f: Vec<f64> = xs
        .iter()
        .map(|x| prices.iter().map(|p| (-0.5 * ((x - p) / bw).powi(2)).exp()).sum())
        .collect();
    let m = (1..GRID - 1).filter(|&i| f[i] > f[i - 1] && f[i] >= f[i + 1]).collect();
    (xs, f, m)
}

fn strongest(prices: &[f64], bw: f64) -> f64 {
    if prices.len() < 2 {
        return 0.0;
    }
    density(prices, bw).1.iter().copied().fold(0.0, f64::max)
}

#[derive(Clone, Debug)]
pub struct Mode {
    pub price: f64,
    pub strength: f64,
    /// Share of null paths whose strongest mode is >= this one (small = unlikely by chance).
    pub p: f64,
}

pub struct ModeCfg {
    pub theta_atr: f64,
    pub bw_atr: f64,
    pub last_n: usize,
    pub nsim: usize,
    pub seed: u64,
}

impl Default for ModeCfg {
    fn default() -> Self {
        ModeCfg { theta_atr: 2.0, bw_atr: 0.5, last_n: 500, nsim: 30, seed: 0 }
    }
}

/// Block-bootstrap (blocks of 20 returns) path ending at the last close, with the real high-low ranges.
fn null_strength(c: &[f64], h: &[f64], l: &[f64], theta: f64, bw: f64, rng: &mut Rng) -> f64 {
    let n = c.len();
    let r: Vec<f64> = (1..n).map(|i| (c[i] / c[i - 1]).ln()).collect();
    let rng_hl: Vec<f64> = (1..n).map(|i| (h[i] - l[i]) / c[i]).collect();
    let m = r.len();
    let mut idx = Vec::with_capacity(m + 20);
    while idx.len() < m {
        let s = rng.below(m);
        idx.extend((0..20).map(|k| (s + k) % m));
    }
    idx.truncate(m);
    let mut cum = 0.0;
    let cs: Vec<f64> = idx
        .iter()
        .map(|&i| {
            cum += r[i];
            cum
        })
        .collect();
    let total = cum;
    let (mut hh, mut ll) = (Vec::with_capacity(m), Vec::with_capacity(m));
    for (j, &i) in idx.iter().enumerate() {
        let p = c[n - 1] * (cs[j] - total).exp();
        hh.push(p * (1.0 + rng_hl[i] / 2.0));
        ll.push(p * (1.0 - rng_hl[i] / 2.0));
    }
    let pts: Vec<f64> = swings(&hh, &ll, theta).iter().map(|s| s.1).collect();
    strongest(&pts, bw)
}

/// Density modes of swing prices over the last `last_n` bars, each with a null p-value.
pub fn find_modes(h: &[f64], l: &[f64], c: &[f64], cfg: &ModeCfg) -> Result<Vec<Mode>, String> {
    let n = c.len();
    if h.len() != n || l.len() != n || n < 30 {
        return Err("need equal-length high/low/close with >= 30 bars".into());
    }
    if h.iter().chain(l).chain(c).any(|v| !v.is_finite() || *v <= 0.0) || h.iter().zip(l).any(|(a, b)| a < b) {
        return Err("prices must be finite, > 0, with high >= low".into());
    }
    let a = atr(h, l, c, 14)[n - 1];
    let s = n.saturating_sub(cfg.last_n);
    let (hh, ll, cc) = (&h[s..], &l[s..], &c[s..]);
    let (theta, bw) = (cfg.theta_atr * a, cfg.bw_atr * a);
    let pts: Vec<f64> = swings(hh, ll, theta).iter().map(|p| p.1).collect();
    if pts.len() < 4 {
        return Ok(vec![]);
    }
    let (xs, f, idx) = density(&pts, bw);
    let mut rng = Rng(cfg.seed);
    let null: Vec<f64> = (0..cfg.nsim).map(|_| null_strength(cc, hh, ll, theta, bw, &mut rng)).collect();
    Ok(idx
        .into_iter()
        .map(|i| Mode {
            price: xs[i],
            strength: f[i],
            p: null.iter().filter(|&&v| v >= f[i]).count() as f64 / cfg.nsim.max(1) as f64,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normal(rng: &mut Rng) -> f64 {
        let u = |r: &mut Rng| (r.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        ((-2.0 * (1.0 - u(rng)).ln()).sqrt()) * (std::f64::consts::TAU * u(rng)).cos()
    }

    /// width > 0: random walk (sigma .6) reflecting between 100 and 100+width; width == 0: free walk.
    fn walk(width: f64, n: usize, rng: &mut Rng) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut p = vec![100.0 + width.max(5.0) / 2.0];
        for _ in 1..n {
            let mut x = p[p.len() - 1] + 0.6 * normal(rng);
            if width > 0.0 {
                while x < 100.0 || x > 100.0 + width {
                    x = if x < 100.0 { 200.0 - x } else { 2.0 * (100.0 + width) - x };
                }
            }
            p.push(x);
        }
        (p.iter().map(|v| v + 0.3).collect(), p.iter().map(|v| v - 0.3).collect(), p)
    }

    #[test]
    fn zigzag_finds_alternating_swings() {
        let c: Vec<f64> = (0..200).map(|x| 100.0 + 10.0 * (std::f64::consts::TAU * x as f64 / 40.0).sin()).collect();
        let (h, l): (Vec<f64>, Vec<f64>) = (c.iter().map(|v| v + 0.5).collect(), c.iter().map(|v| v - 0.5).collect());
        let s = swings(&h, &l, 5.0);
        assert!(s.len() >= 8, "{}", s.len());
        assert!(s.windows(2).all(|w| w[0].2 != w[1].2), "swings must alternate high/low");
    }

    #[test]
    fn detects_tight_walls_and_stays_quiet_on_free_walk() {
        let hits = |width: f64| {
            (0..10u64)
                .filter(|&seed| {
                    let mut rng = Rng(100 + seed);
                    let (h, l, c) = walk(width, 1500, &mut rng);
                    let cfg = ModeCfg { nsim: 40, seed, ..ModeCfg::default() };
                    find_modes(&h, &l, &c, &cfg).unwrap().iter().any(|m| m.p <= 0.1)
                })
                .count()
        };
        let (walls, free) = (hits(3.0), hits(0.0));
        assert!(walls >= 8, "tight walls detected {walls}/10");
        assert!(free <= 3, "free walk false positives {free}/10");
    }

    #[test]
    fn deterministic_and_rejects_bad_input() {
        let mut rng = Rng(1);
        let (h, l, c) = walk(0.0, 600, &mut rng);
        let cfg = ModeCfg::default();
        let (a, b) = (find_modes(&h, &l, &c, &cfg).unwrap(), find_modes(&h, &l, &c, &cfg).unwrap());
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(x, y)| x.price == y.price && x.p == y.p));
        assert!(find_modes(&h[..10], &l[..10], &c[..10], &cfg).is_err());
    }
}
