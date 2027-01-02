//! Chart patterns (double top, wedge, flag, ...) with entry, stop and target. A shape exists only from bar `known`,
//! its break and retest use bars up to their own index, so nothing looks ahead. Thresholds are untuned.

use crate::core::atr;
use crate::modes::{swings_by, Swing};

/// Reversal needed to confirm a swing, and how close two prices count as equal, in ATRs.
const THETA: f64 = 2.0;
const EQ: f64 = 0.5;
const ATR_N: usize = 14;
/// Bars after a break in which a retest still counts.
const RETEST: usize = 10;
/// Flag: pole of at least `POLE_ATR` ATRs within `POLE` bars, pause known after `PAUSE` bars, wait `WAIT` more.
const POLE: usize = 20;
const POLE_ATR: f64 = 6.0;
const PAUSE: usize = 5;
const WAIT: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartPattern {
    DoubleTop,
    DoubleBottom,
    TripleTop,
    TripleBottom,
    HeadAndShoulders,
    InverseHeadAndShoulders,
    RisingWedge,
    FallingWedge,
    AscendingTriangle,
    DescendingTriangle,
    SymmetricalTriangle,
    Rectangle,
    BullFlag,
    BearFlag,
    BullPennant,
    BearPennant,
}

/// A straight line: value `y + m * (bar - x)`.
#[derive(Clone, Copy, Debug)]
pub struct Trigger {
    pub x: usize,
    pub y: f64,
    pub m: f64,
}

impl Trigger {
    pub fn at(&self, t: usize) -> f64 {
        self.y + self.m * (t as f64 - self.x as f64)
    }
}

#[derive(Clone, Debug)]
pub struct Setup {
    pub pattern: ChartPattern,
    /// (bar, price) of the swings (or pole and pause) that make the shape.
    pub points: Vec<(usize, f64)>,
    pub known: usize,
    /// Trade direction; None while a two-sided shape waits for its break.
    pub up: Option<bool>,
    pub trigger: Option<Trigger>,
    pub brk: Option<usize>,
    pub retest: Option<usize>,
    pub stop: f64,
    pub target: f64,
}

/// One way a shape can break.
#[derive(Clone, Copy)]
struct Side {
    up: bool,
    line: Trigger,
    stop: f64,
    height: f64,
}

struct Shape {
    pattern: ChartPattern,
    points: Vec<(usize, f64)>,
    known: usize,
    sides: Vec<Side>,
    wait: usize,
}

fn line(a: (usize, f64), b: (usize, f64)) -> Trigger {
    Trigger { x: a.0, y: a.1, m: (b.1 - a.1) / (b.0 - a.0) as f64 }
}

/// Head and shoulders, triple and double tops; bottoms are the same with the sign flipped.
fn peaks(s: &[Swing], atr: f64, want: usize) -> Option<(ChartPattern, Trigger, f64, f64, usize)> {
    use ChartPattern::*;
    let last = s.last()?;
    let g = if last.high { 1.0 } else { -1.0 };
    if s.len() < want + 1 {
        return None;
    }
    let w = &s[s.len() - want..];
    let before = g * s[s.len() - want - 1].price;
    let v: Vec<f64> = w.iter().map(|p| g * p.price).collect();
    let pt = |i: usize| (w[i].bar, w[i].price);
    let flat = |i: usize| Trigger { x: w[i].bar, y: w[i].price, m: 0.0 };
    let spread = |ix: &[usize]| {
        let p: Vec<f64> = ix.iter().map(|&i| v[i]).collect();
        p.iter().copied().fold(f64::MIN, f64::max) - p.iter().copied().fold(f64::MAX, f64::min)
    };
    let name = |top, bottom| if last.high { top } else { bottom };
    if want == 5 {
        // head and shoulders: middle peak stands out, shoulders alike, neckline through the two troughs
        let neck = line(pt(1), pt(3));
        let height = g * (w[2].price - neck.at(w[2].bar));
        if v[2] > v[0].max(v[4]) + EQ * atr && spread(&[0, 4]) <= atr && before < v[1] && (v[1] - v[3]).abs() <= 0.5 * height {
            return Some((name(HeadAndShoulders, InverseHeadAndShoulders), neck, w[2].price, height, 5));
        }
        // triple: neckline at the deeper trough
        let i = if v[1] < v[3] { 1 } else { 3 };
        if spread(&[0, 2, 4]) <= EQ * atr && before < v[i] {
            let top = (v[0].max(v[2]).max(v[4])) * g;
            return Some((name(TripleTop, TripleBottom), flat(i), top, g * (top - w[i].price), 5));
        }
        return None;
    }
    if spread(&[0, 2]) <= EQ * atr && before < v[1] {
        let top = v[0].max(v[2]) * g;
        return Some((name(DoubleTop, DoubleBottom), flat(1), top, g * (top - w[1].price), 3));
    }
    None
}

/// Wedge, triangle or rectangle from the last five swings: one line through the highs, one through the lows.
fn channel(s: &[Swing], c: &[f64], atr: f64, known: usize) -> Option<Shape> {
    use ChartPattern::*;
    let w = s.get(s.len().checked_sub(5)?..)?;
    let side = |high: bool| w.iter().filter(|p| p.high == high).map(|p| (p.bar, p.price)).collect::<Vec<_>>();
    let (hs, ls) = (side(true), side(false));
    let (up, lo) = (line(hs[0], *hs.last()?), line(ls[0], *ls.last()?));
    // the three-point side must really be a line, and closes must have stayed inside
    if hs.iter().any(|&(b, p)| (p - up.at(b)).abs() > EQ * atr) || ls.iter().any(|&(b, p)| (p - lo.at(b)).abs() > EQ * atr) {
        return None;
    }
    let (x0, x1) = (w[0].bar, w[4].bar);
    if (x0..=x1).any(|t| c[t] > up.at(t) + 0.5 * EQ * atr || c[t] < lo.at(t) - 0.5 * EQ * atr) {
        return None;
    }
    let (w0, w1) = (up.at(x0) - lo.at(x0), up.at(x1) - lo.at(x1));
    if w0 <= 0.0 || w1 <= 0.0 {
        return None;
    }
    let dir = |m: f64| {
        let d = m * (x1 - x0) as f64;
        if d > EQ * atr { 1 } else if d < -EQ * atr { -1 } else { 0 }
    };
    let converging = w1 < 0.75 * w0;
    let pattern = match (dir(up.m), dir(lo.m), converging) {
        (0, 0, _) => Rectangle,
        (0, 1, true) => AscendingTriangle,
        (-1, 0, true) => DescendingTriangle,
        (-1, 1, true) => SymmetricalTriangle,
        (1, 1, true) => RisingWedge,
        (-1, -1, true) => FallingWedge,
        _ => return None,
    };
    let last_of = |high: bool| if high { hs.last().expect("a shape has swing highs").1 } else { ls.last().expect("a shape has swing lows").1 };
    let long = Side { up: true, line: up, stop: last_of(false), height: w0 };
    let short = Side { up: false, line: lo, stop: last_of(true), height: w0 };
    let sides = match pattern {
        RisingWedge => vec![short],
        FallingWedge => vec![long],
        _ => vec![long, short],
    };
    Some(Shape { pattern, points: w.iter().map(|p| (p.bar, p.price)).collect(), known, sides, wait: x1 - x0 })
}

/// A sharp move (pole) followed by a short pause giving back under half of it.
fn flag(e: usize, h: &[f64], l: &[f64], a: &[f64], up: bool) -> Option<Shape> {
    use ChartPattern::*;
    // mirror prices for a bear flag, so that the pole always points up
    let hi = |i: usize| if up { h[i] } else { -l[i] };
    let lo = |i: usize| if up { l[i] } else { -h[i] };
    let start = e.checked_sub(POLE)?;
    if (start..e).any(|i| hi(i) >= hi(e)) {
        return None;
    }
    let foot = (start..=e).min_by(|&i, &j| lo(i).total_cmp(&lo(j)))?;
    let pole = hi(e) - lo(foot);
    let pause = e + 1..e + PAUSE + 1;
    let top = pause.clone().map(hi).fold(f64::MIN, f64::max);
    let bottom = pause.clone().map(lo).fold(f64::MAX, f64::min);
    if pole < POLE_ATR * a[e] || top > hi(e) || bottom < hi(e) - 0.5 * pole {
        return None;
    }
    let width = |r: std::ops::Range<usize>| r.clone().map(hi).fold(f64::MIN, f64::max) - r.map(lo).fold(f64::MAX, f64::min);
    let narrows = width(e + 3..e + PAUSE + 1) < 0.7 * width(e + 1..e + 3);
    let pattern = match (up, narrows) {
        (true, false) => BullFlag,
        (true, true) => BullPennant,
        (false, false) => BearFlag,
        (false, true) => BearPennant,
    };
    let g = if up { 1.0 } else { -1.0 };
    let side = Side { up, line: Trigger { x: e, y: g * top, m: 0.0 }, stop: g * bottom, height: pole };
    Some(Shape { pattern, points: vec![(foot, g * lo(foot)), (e, g * hi(e))], known: e + PAUSE, sides: vec![side], wait: WAIT })
}

/// Break and retest of one shape. None: it failed or ran out of time before breaking.
fn follow(s: Shape, h: &[f64], l: &[f64], c: &[f64], a: &[f64]) -> Option<Setup> {
    let n = c.len();
    let beyond = |x: f64, level: f64, up: bool| if up { x > level } else { x < level };
    let one = (s.sides.len() == 1).then(|| s.sides[0]);
    let mut out = Setup {
        pattern: s.pattern,
        points: s.points,
        known: s.known,
        up: one.map(|d| d.up),
        trigger: one.map(|d| d.line),
        brk: None,
        retest: None,
        stop: one.map_or(f64::NAN, |d| d.stop),
        target: one.map_or(f64::NAN, |d| d.line.at(s.known) + if d.up { d.height } else { -d.height }),
    };
    for t in s.known..n.min(s.known + s.wait + 1) {
        if let Some(d) = s.sides.iter().find(|d| beyond(c[t], d.line.at(t), d.up)) {
            let target = d.line.at(t) + if d.up { d.height } else { -d.height };
            // no trade left if the break bar already closed past the target or the stop
            if beyond(c[t], target, d.up) || !beyond(c[t], d.stop, d.up) {
                return None;
            }
            (out.up, out.trigger, out.brk, out.stop, out.target) = (Some(d.up), Some(d.line), Some(t), d.stop, target);
            for r in t + 1..n.min(t + RETEST + 1) {
                if !beyond(c[r], d.stop, d.up) || beyond(if d.up { h[r] } else { l[r] }, target, d.up) {
                    break;
                }
                let level = d.line.at(r);
                let near = if d.up { l[r] <= level + EQ * a[r] } else { h[r] >= level - EQ * a[r] };
                if near && beyond(c[r], level, d.up) {
                    out.retest = Some(r);
                    break;
                }
            }
            return Some(out);
        }
        if one.is_some_and(|d| !beyond(c[t], d.stop, d.up)) {
            return None;
        }
    }
    (n <= s.known + s.wait).then_some(out) // still waiting at the last bar
}

/// Shapes that broke out, plus those still waiting at the last bar, ordered by `known`.
pub fn find_chart_patterns(h: &[f64], l: &[f64], c: &[f64]) -> Result<Vec<Setup>, String> {
    let n = c.len();
    if h.len() != n || l.len() != n {
        return Err("high/low/close must have equal length".into());
    }
    if h.iter().chain(l).chain(c).any(|v| !v.is_finite()) || h.iter().zip(l).any(|(a, b)| a < b) {
        return Err("prices must be finite with high >= low".into());
    }
    let a = atr(h, l, c, ATR_N);
    let sw = swings_by(h, l, |i| THETA * a[i]);
    let mut shapes = vec![];
    for k in 0..sw.len() {
        let (s, known) = (&sw[..=k], sw[k].confirm);
        let at = a[known];
        let from = |(pattern, trigger, stop, height, len): (ChartPattern, Trigger, f64, f64, usize)| {
            let points: Vec<(usize, f64)> = s[s.len() - len..].iter().map(|p| (p.bar, p.price)).collect();
            let wait = points[len - 1].0 - points[0].0;
            Shape { pattern, points, known, sides: vec![Side { up: !s[k].high, line: trigger, stop, height }], wait }
        };
        // most specific first, one shape per confirmed swing
        let five = peaks(s, at, 5);
        let head = five.filter(|f| matches!(f.0, ChartPattern::HeadAndShoulders | ChartPattern::InverseHeadAndShoulders));
        let shape = head.map(from).or_else(|| channel(s, c, at, known)).or_else(|| five.map(from)).or_else(|| peaks(s, at, 3).map(from));
        shapes.extend(shape);
    }
    for up in [true, false] {
        let mut last = 0;
        for e in POLE..n.saturating_sub(PAUSE) {
            if let Some(f) = flag(e, h, l, &a, up) {
                if last == 0 || e >= last + POLE {
                    last = e;
                    shapes.push(f);
                }
            }
        }
    }
    let mut out: Vec<Setup> = shapes.into_iter().filter_map(|s| follow(s, h, l, c, &a)).collect();
    // neighbouring swings often redraw the same shape: keep the first break, not its echoes
    out.sort_by_key(|s| (s.brk.unwrap_or(n), s.known));
    let mut kept: Vec<Setup> = vec![];
    for s in out {
        let echo = s.brk.is_some_and(|b| kept.iter().any(|k| k.pattern == s.pattern && k.up == s.up && k.brk.is_some_and(|x| b - x <= RETEST)));
        if !echo {
            kept.push(s);
        }
    }
    kept.sort_by_key(|s| s.known);
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::ChartPattern::*;
    use super::*;

    /// Straight legs of `bars` bars between the turning prices; high/low = close +/- 0.2.
    fn path(turns: &[(f64, usize)]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut c = vec![turns[0].0];
        for w in turns.windows(2) {
            let (from, (to, bars)) = (w[0].0, w[1]);
            c.extend((1..=bars).map(|k| from + (to - from) * k as f64 / bars as f64));
        }
        (c.iter().map(|v| v + 0.2).collect(), c.iter().map(|v| v - 0.2).collect(), c)
    }

    fn legs(turns: &[f64]) -> Vec<Setup> {
        let (h, l, c) = path(&turns.iter().map(|&p| (p, 10)).collect::<Vec<_>>());
        find_chart_patterns(&h, &l, &c).unwrap()
    }

    fn get(v: &[Setup], p: ChartPattern) -> &Setup {
        v.iter().find(|s| s.pattern == p).unwrap_or_else(|| panic!("{p:?} missing in {:?}", v.iter().map(|s| s.pattern).collect::<Vec<_>>()))
    }

    /// Prices mirrored around 200.
    fn flip(t: &[f64]) -> Vec<f64> {
        t.iter().map(|p| 200.0 - p).collect()
    }

    #[test]
    fn double_top_and_bottom() {
        let t = [100.0, 120.0, 110.0, 120.0, 95.0];
        for (turns, p, up) in [(t.to_vec(), DoubleTop, false), (flip(&t), DoubleBottom, true)] {
            let v = legs(&turns);
            let s = get(&v, p);
            assert_eq!(s.up, Some(up));
            let b = s.brk.expect("neckline broken");
            assert!(b >= s.known && b > s.points[2].0);
            assert_eq!(s.target > s.stop, up);
        }
    }

    #[test]
    fn triple_top_and_head_and_shoulders() {
        // uneven troughs: with level troughs the same shape reads as a Rectangle
        get(&legs(&[100.0, 120.0, 110.0, 120.0, 106.0, 120.0, 95.0]), TripleTop);
        let t = [95.0, 120.0, 110.0, 132.0, 110.0, 120.0, 90.0];
        assert_eq!(get(&legs(&t), HeadAndShoulders).up, Some(false));
        assert_eq!(get(&legs(&flip(&t)), InverseHeadAndShoulders).up, Some(true));
    }

    #[test]
    fn rectangle_triangles_and_wedges() {
        get(&legs(&[100.0, 120.0, 108.0, 120.0, 108.0, 120.0, 108.0, 135.0]), Rectangle);
        get(&legs(&[90.0, 120.0, 96.0, 120.0, 106.0, 120.0, 112.0, 135.0]), AscendingTriangle);
        get(&legs(&flip(&[90.0, 120.0, 96.0, 120.0, 106.0, 120.0, 112.0, 135.0])), DescendingTriangle);
        get(&legs(&[70.0, 130.0, 90.0, 122.0, 98.0, 114.0, 103.0, 135.0]), SymmetricalTriangle);
        let w = [80.0, 110.0, 92.0, 118.0, 106.0, 126.0, 120.0, 95.0];
        assert_eq!(get(&legs(&w), RisingWedge).up, Some(false));
        assert_eq!(get(&legs(&flip(&w)), FallingWedge).up, Some(true));
    }

    #[test]
    fn flags_with_break_and_retest() {
        // flat, pole of 20 points in 8 bars, shallow drift, breakout, pullback to the line, on again
        let turns = [(100.0, 0), (100.5, 12), (100.0, 12), (120.0, 8), (117.0, 4), (118.0, 3), (123.0, 3), (119.0, 3), (126.0, 5)];
        let (h, l, c) = path(&turns);
        let v = find_chart_patterns(&h, &l, &c).unwrap();
        let s = v.iter().find(|s| matches!(s.pattern, BullFlag | BullPennant)).expect("flag");
        assert!(s.retest.is_some_and(|r| r > s.brk.unwrap()), "{s:?}");
        let mirror: Vec<_> = turns.iter().map(|&(p, n)| (220.0 - p, n)).collect();
        let (h, l, c) = path(&mirror);
        assert!(find_chart_patterns(&h, &l, &c).unwrap().iter().any(|s| matches!(s.pattern, BearFlag | BearPennant)));
    }

    #[test]
    fn a_straight_trend_has_no_pattern() {
        assert!(legs(&[100.0, 110.0, 120.0, 130.0, 140.0]).is_empty());
    }

    #[test]
    fn no_lookahead() {
        let t = [100.0, 120.0, 110.0, 120.0, 95.0, 120.0, 96.0, 120.0, 106.0, 135.0, 100.0, 120.0, 108.0, 132.0, 108.0, 120.0, 90.0];
        let (h, l, c) = path(&t.iter().map(|&p| (p, 10)).collect::<Vec<_>>());
        let full = find_chart_patterns(&h, &l, &c).unwrap();
        let key = |v: &[Setup], n: usize| -> Vec<(ChartPattern, usize, usize, Option<usize>)> {
            v.iter().filter(|s| s.brk.is_some_and(|b| b < n)).map(|s| (s.pattern, s.known, s.brk.unwrap(), s.retest.filter(|&r| r < n))).collect()
        };
        assert!(!key(&full, c.len()).is_empty());
        for n in 20..c.len() {
            let pre = find_chart_patterns(&h[..n], &l[..n], &c[..n]).unwrap();
            assert_eq!(key(&pre, n), key(&full, n), "n={n}");
        }
    }

    #[test]
    fn random_walk_no_echoes_and_no_lookahead() {
        let mut rng = crate::modes::Rng(7);
        let mut c = vec![100.0];
        for _ in 0..1500 {
            c.push(c.last().unwrap() + rng.below(2001) as f64 / 1000.0 - 1.0);
        }
        let h: Vec<f64> = c.iter().map(|v| v + 0.3).collect();
        let l: Vec<f64> = c.iter().map(|v| v - 0.3).collect();
        let full = find_chart_patterns(&h, &l, &c).unwrap();
        for (i, a) in full.iter().enumerate() {
            for b in &full[i + 1..] {
                if let (Some(x), Some(y)) = (a.brk, b.brk) {
                    assert!(a.pattern != b.pattern || a.up != b.up || x.abs_diff(y) > RETEST, "echo {a:?} {b:?}");
                }
            }
        }
        let broke = |v: &[Setup], n: usize| -> Vec<(usize, usize)> { v.iter().filter_map(|s| s.brk.filter(|&b| b < n).map(|b| (s.known, b))).collect() };
        for n in (100..c.len()).step_by(37) {
            assert_eq!(broke(&find_chart_patterns(&h[..n], &l[..n], &c[..n]).unwrap(), n), broke(&full, n), "n={n}");
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert!(find_chart_patterns(&[1.0], &[1.0, 2.0], &[1.0]).is_err());
        assert!(find_chart_patterns(&[1.0], &[2.0], &[1.0]).is_err());
    }
}
