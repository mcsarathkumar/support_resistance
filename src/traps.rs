//! Failed breaks (traps) and compression-bar breakouts. One rule for every level: the first bar that passes it either
//! closes beyond (a break) or not (a failure), and a break fails when a close comes back within `RETURN` bars.
//! Each row uses bars up to its own `bar` only and is never revised. Constants are untuned; no edge is claimed.

use crate::chartpatterns::{find_chart_patterns, Trigger};
use crate::core::atr;
use crate::modes::swings_by;
use crate::session::{reference_levels, RefCfg};

/// Bars after a break in which a close back inside is a failure, and bars an inside / NR bar stays live.
const RETURN: usize = 3;
/// Turtle Soup: a break of the 20-bar extreme, itself at least 4 bars old.
const EXTREME: usize = 20;
const EXTREME_AGE: usize = 4;
/// Reversal (in ATRs) that confirms a swing, and the bars a swing stays live.
const THETA: f64 = 2.0;
const ATR_N: usize = 14;
const MAX_AGE: usize = 250;
/// Target distance in multiples of the stop distance.
const REWARD: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Break,
    Fail,
}

/// Entry is the close of `bar`.
#[derive(Clone, Debug, PartialEq)]
pub struct Trap {
    pub bar: usize,
    /// Extreme20 / Swing / PDH / PDL / ORH / ORL / Inside / NR4 / NR7 / Inside+NR4 / Inside+NR7, or a chart pattern's name.
    pub source: String,
    pub event: Event,
    /// Trade direction: with the break, or against it after a failure.
    pub up: bool,
    /// First bar past the level.
    pub brk: usize,
    /// The level at `bar`.
    pub level: f64,
    pub stop: f64,
    pub target: f64,
}

struct Level {
    source: String,
    /// True for a high (broken upwards).
    high: bool,
    line: Trigger,
    from: usize,
    until: usize,
    /// Opposite side of a two-sided source: the stop of a breakout trade. None: only failures are reported.
    other: Option<f64>,
}

fn flat(source: &str, high: bool, x: usize, y: f64, from: usize, until: usize, other: Option<f64>) -> Level {
    Level { source: source.into(), high, line: Trigger { x, y, m: 0.0 }, from, until, other }
}

/// `last[i]`: last bar of bar i's session.
fn levels(h: &[f64], l: &[f64], c: &[f64], day: Option<&[i64]>, or_bars: usize, last: &[usize]) -> Result<Vec<Level>, String> {
    let n = c.len();
    let mut out = vec![];
    for i in EXTREME..n {
        let w = i - EXTREME..i;
        // ties: the most recent bar
        let top = w.clone().max_by(|&a, &b| h[a].total_cmp(&h[b])).expect("window is not empty");
        let bottom = w.rev().min_by(|&a, &b| l[a].total_cmp(&l[b])).expect("window is not empty");
        for (x, y, high) in [(top, h[top], true), (bottom, l[bottom], false)] {
            if i - x >= EXTREME_AGE {
                out.push(flat("Extreme20", high, x, y, i, i, None));
            }
        }
    }
    let a = atr(h, l, c, ATR_N);
    out.extend(swings_by(h, l, |i| THETA * a[i]).iter().map(|s| flat("Swing", s.high, s.bar, s.price, s.confirm + 1, s.confirm + MAX_AGE, None)));
    for i in 1..n {
        let same_day = |back: usize| i >= back && last[i - back] == last[i];
        let narrowest = |k: usize| same_day(k - 1) && (1..k).all(|j| h[i] - l[i] < h[i - j] - l[i - j]);
        let inside = same_day(1) && h[i] < h[i - 1] && l[i] > l[i - 1];
        let name = match (inside, narrowest(7), narrowest(4)) {
            (true, true, _) => "Inside+NR7",
            (true, _, true) => "Inside+NR4",
            (true, ..) => "Inside",
            (_, true, _) => "NR7",
            (_, _, true) => "NR4",
            _ => continue,
        };
        let until = last[i].min(i + RETURN);
        out.push(flat(name, true, i, h[i], i + 1, until, Some(l[i])));
        out.push(flat(name, false, i, l[i], i + 1, until, Some(h[i])));
    }
    if let Some(d) = day {
        // closes stand in for opens: only the OPEN and GAP levels use them, and those are skipped
        let r = reference_levels(c, h, l, c, d, None, None, &RefCfg { or_bars, round_step: 0.0 })?;
        for k in 0..r.len() {
            let v = &r[k];
            let (high, other) = match v.kind {
                "PDH" => (true, None),
                "PDL" => (false, None),
                "ORH" => (true, Some(r[k + 1].lo)), // ORL always follows ORH
                "ORL" => (false, Some(r[k - 1].lo)),
                _ => continue,
            };
            out.push(flat(v.kind, high, v.start, v.lo, v.start, v.end, other));
        }
    }
    for s in find_chart_patterns(h, l, c)? {
        if let (Some(b), Some(high), Some(line)) = (s.brk, s.up, s.trigger) {
            out.push(Level { source: format!("{:?}", s.pattern), high, line, from: b, until: b, other: None });
        }
    }
    Ok(out)
}

/// The break and / or failure of one level.
fn follow(v: &Level, h: &[f64], l: &[f64], c: &[f64], last: &[usize], out: &mut Vec<Trap>) {
    // mirror prices for a low, so that the level is always broken upwards
    let g = if v.high { 1.0 } else { -1.0 };
    let wick = |t: usize| if v.high { h[t] } else { -l[t] };
    let beyond = |t: usize| g * c[t] > g * v.line.at(t);
    let Some(b) = (v.from..c.len().min(v.until + 1)).find(|&t| wick(t) > g * v.line.at(t)) else { return };
    let mut row = |bar: usize, event: Event, up: bool, stop: f64| {
        let risk = c[bar] - stop;
        if if up { risk > 0.0 } else { risk < 0.0 } {
            out.push(Trap { bar, source: v.source.clone(), event, up, brk: b, level: v.line.at(bar), stop, target: c[bar] + REWARD * risk });
        }
    };
    if let Some(other) = v.other.filter(|_| beyond(b)) {
        row(b, Event::Break, v.high, other);
    }
    if let Some(r) = (b..=last[b].min(b + RETURN)).find(|&t| !beyond(t)) {
        row(r, Event::Fail, !v.high, g * (b..=r).map(wick).fold(f64::MIN, f64::max));
    }
}

/// Rows ordered by bar. `day`: session id per bar (non-decreasing); adds the previous-day and opening-range levels (first
/// `or_bars` bars) and keeps every break, failure and inside / NR bar within one session. Leave it out for daily bars.
pub fn find_traps(h: &[f64], l: &[f64], c: &[f64], day: Option<&[i64]>, or_bars: usize) -> Result<Vec<Trap>, String> {
    let n = c.len();
    if h.len() != n || l.len() != n || day.is_some_and(|d| d.len() != n) {
        return Err("high/low/close/day must have equal length".into());
    }
    if h.iter().chain(l).chain(c).any(|v| !v.is_finite()) || h.iter().zip(l).any(|(a, b)| a < b) {
        return Err("prices must be finite with high >= low".into());
    }
    let mut last = vec![n.saturating_sub(1); n];
    if let Some(d) = day {
        for i in (0..n.saturating_sub(1)).rev() {
            last[i] = if d[i] == d[i + 1] { last[i + 1] } else { i };
        }
    }
    let mut lv = levels(h, l, c, day, or_bars, &last)?;
    // when one bar gives the same row for several levels of a source, the most recent level speaks for them
    lv.sort_by_key(|v| std::cmp::Reverse(v.line.x));
    let mut rows = vec![];
    for v in &lv {
        follow(v, h, l, c, &last, &mut rows);
    }
    rows.sort_by(|a, b| (a.bar, &a.source, a.event as u8, a.up).cmp(&(b.bar, &b.source, b.event as u8, b.up)));
    rows.dedup_by(|b, a| (a.bar, &a.source, a.event, a.up) == (b.bar, &b.source, b.event, b.up));
    // failures of both sides in one bar: the order inside the bar is unknown, so neither is a signal
    let pair = |t: &Trap| (t.bar, t.source.trim_end_matches(['H', 'L']).to_string());
    let fails = |up: bool| rows.iter().filter(|t| t.event == Event::Fail && t.up == up).map(pair).collect::<std::collections::HashSet<_>>();
    let (long, short) = (fails(true), fails(false));
    rows.retain(|t| t.event == Event::Break || !(long.contains(&pair(t)) && short.contains(&pair(t))));
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Bar = (f64, f64, f64); // high, low, close
    const FLAT: Bar = (101.0, 99.0, 100.0);

    fn run(b: &[Bar], day: Option<&[i64]>) -> Vec<Trap> {
        let [h, l, c] = [|x: &Bar| x.0, |x: &Bar| x.1, |x: &Bar| x.2].map(|f| b.iter().map(f).collect::<Vec<f64>>());
        find_traps(&h, &l, &c, day, 3).unwrap()
    }

    fn flat_then(n: usize, tail: &[Bar]) -> Vec<Bar> {
        vec![FLAT; n].into_iter().chain(tail.iter().copied()).collect()
    }

    fn of<'a>(v: &'a [Trap], source: &str) -> Vec<&'a Trap> {
        v.iter().filter(|t| t.source == source).collect()
    }

    #[test]
    fn turtle_soup_needs_an_old_extreme() {
        // a spike, `gap` bars later a poke above it that closes back
        let soup = |gap: usize| {
            let mut b = flat_then(25, &[(105.0, 99.0, 100.0)]);
            b.extend(vec![FLAT; gap - 1]);
            b.push((106.0, 99.0, 100.0));
            run(&b, None)
        };
        let v = soup(4);
        let want = Trap { bar: 29, source: "Extreme20".into(), event: Event::Fail, up: false, brk: 29, level: 105.0, stop: 106.0, target: 88.0 };
        assert_eq!(of(&v, "Extreme20").last(), Some(&&want));
        assert!(of(&soup(3), "Extreme20").iter().all(|t| t.bar != 28));
    }

    #[test]
    fn a_break_fails_only_if_price_is_back_within_three_bars() {
        let held = |bars: usize| {
            let mut b = flat_then(25, &[(105.0, 99.0, 100.0), FLAT, FLAT, FLAT, (106.0, 100.0, 105.5)]);
            b.extend(vec![(105.9, 105.1, 105.5); bars - 1]);
            b.push((105.8, 103.0, 104.0));
            let v = run(&b, None);
            of(&v, "Extreme20").iter().find(|t| t.brk == 29).map(|t| (t.bar, t.event, t.up, t.stop))
        };
        assert_eq!(held(3), Some((32, Event::Fail, false, 106.0)));
        assert_eq!(held(4), None);
    }

    #[test]
    fn inside_and_narrow_bars_break_or_fail() {
        let quiet = (100.5, 99.5, 100.0);
        // out and held: a break, stopped at the other side of the quiet bar
        let v = run(&flat_then(10, &[quiet, (101.0, 100.0, 101.0)]), None);
        let t = of(&v, "Inside+NR7")[0];
        assert_eq!((t.bar, t.event, t.up, t.stop, t.target), (11, Event::Break, true, 99.5, 104.0));
        // out and straight back: the other way (early hikkake)
        let v = run(&flat_then(10, &[quiet, (101.0, 99.8, 100.2)]), None);
        let t = of(&v, "Inside+NR7")[0];
        assert_eq!((t.bar, t.event, t.up, t.stop), (11, Event::Fail, false, 101.0));
        // both sides in one bar: order unknown, so nothing
        assert!(of(&run(&flat_then(10, &[quiet, (101.0, 99.0, 100.0)]), None), "Inside+NR7").is_empty());
        // three bars later still counts, four does not
        for (wait, n) in [(2, 1), (3, 0)] {
            let mut b = flat_then(10, &[quiet]);
            b.extend(vec![quiet; wait]);
            b.push((101.0, 100.0, 101.0));
            assert_eq!(of(&run(&b, None), "Inside+NR7").len(), n, "wait {wait}");
        }
        // wide mother bar: inside without being narrow
        let v = run(&flat_then(10, &[(103.0, 97.0, 100.0), (101.5, 98.5, 100.0), (102.0, 100.0, 101.0)]), None);
        assert_eq!(of(&v, "Inside").len(), 1);
        // narrowest of 4 but not of 7, and not inside
        let v = run(&flat_then(10, &[(100.4, 99.6, 100.0), FLAT, FLAT, FLAT, (101.2, 100.2, 100.5), (102.0, 100.4, 101.8)]), None);
        assert_eq!(of(&v, "NR4").iter().map(|t| (t.bar, t.event)).collect::<Vec<_>>(), [(15, Event::Break)]);
    }

    #[test]
    fn swing_and_chart_pattern_failures() {
        let path = |turns: &[(f64, usize)]| -> Vec<Bar> {
            let mut c = vec![turns[0].0];
            for w in turns.windows(2) {
                c.extend((1..=w[1].1).map(|k| w[0].0 + (w[1].0 - w[0].0) * k as f64 / w[1].1 as f64));
            }
            c.into_iter().map(|x| (x + 0.2, x - 0.2, x)).collect()
        };
        let mut b = path(&[(100.0, 0), (120.0, 10), (110.0, 10), (119.0, 9)]);
        b.push((121.0, 118.5, 119.0));
        let v = run(&b, None);
        let t = of(&v, "Swing")[0];
        assert_eq!((t.bar, t.event, t.up, t.level, t.stop), (30, Event::Fail, false, 120.2, 121.0));
        // double top breaks its neckline and is back above it at once
        let v = run(&path(&[(100.0, 0), (120.0, 10), (110.0, 10), (120.0, 10), (109.0, 11), (115.0, 3)]), None);
        let t = of(&v, "DoubleTop")[0];
        assert!(t.event == Event::Fail && t.up && t.bar > t.brk && t.stop < t.level, "{t:?}");
    }

    #[test]
    fn session_levels_and_session_boundary() {
        let low = (100.0, 98.0, 99.0);
        let mut b = flat_then(10, &[low, low, low, low]);
        b.push((101.5, 99.0, 99.5)); // through the opening range and the previous day's high, and back
        let day: Vec<i64> = (0..b.len()).map(|i| (i >= 10) as i64).collect();
        let v = run(&b, Some(&day));
        for s in ["PDH", "ORH"] {
            assert_eq!(of(&v, s).iter().map(|t| (t.bar, t.event, t.up)).collect::<Vec<_>>(), [(14, Event::Fail, false)], "{s}");
        }
        assert!(run(&b, None).iter().all(|t| !t.source.ends_with('H')));
        // opening range broken and held: stop at its other side; previous-day levels give failures only
        b[14] = (102.0, 99.0, 101.8);
        let v = run(&b, Some(&day));
        assert_eq!(of(&v, "ORH").iter().map(|t| (t.event, t.up, t.stop)).collect::<Vec<_>>(), [(Event::Break, true, 98.0)]);
        assert!(of(&v, "PDH").is_empty());

        // a break on the last bar of a day cannot fail on the next day
        let b = flat_then(25, &[(105.0, 99.0, 100.0), FLAT, FLAT, FLAT, (106.0, 100.0, 105.5), (105.8, 103.0, 104.0)]);
        let day: Vec<i64> = (0..b.len()).map(|i| (i >= 30) as i64).collect();
        let fails = |d: Option<&[i64]>| of(&run(&b, d), "Extreme20").iter().filter(|t| t.brk == 29).count();
        assert_eq!((fails(None), fails(Some(&day))), (1, 0));
    }

    /// Random walk on a 1/8 grid, so that mirrored prices are exact.
    fn walk(n: usize) -> Vec<Bar> {
        let mut rng = crate::modes::Rng(11);
        let mut c = 400.0;
        (0..n)
            .map(|_| {
                c += rng.below(17) as f64 / 8.0 - 1.0;
                (c + rng.below(9) as f64 / 8.0, c - rng.below(9) as f64 / 8.0, c)
            })
            .collect()
    }

    #[test]
    fn mirrored_prices_mirror_the_rows() {
        let b = walk(1500);
        let flip: Vec<Bar> = b.iter().map(|&(h, l, c)| (800.0 - l, 800.0 - h, 800.0 - c)).collect();
        let day: Vec<i64> = (0..1500).map(|i| i / 75).collect();
        for s in ["Extreme20", "Swing", "PDH", "ORH", "ORL", "Inside", "NR4", "NR7", "Inside+NR4", "Inside+NR7"] {
            let other = match s { "PDH" => "PDL", "ORH" => "ORL", "ORL" => "ORH", s => s };
            let key = |v: Vec<Trap>, s: &str, up: bool| -> Vec<(usize, bool, bool, usize)> {
                let mut k: Vec<_> = of(&v, s).iter().map(|t| (t.bar, t.event == Event::Break, t.up == up, t.brk)).collect();
                k.sort();
                k
            };
            let a = key(run(&b, Some(&day)), s, true);
            assert!(a.len() > 3, "{s}: {}", a.len());
            assert_eq!(a, key(run(&flip, Some(&day)), other, false), "{s}");
        }
    }

    #[test]
    fn rows_are_final_sane_and_unique() {
        let b = walk(1200);
        let day: Vec<i64> = (0..1200).map(|i| i / 75).collect();
        let full = run(&b, Some(&day));
        assert!(full.iter().any(|t| t.source == "Swing"));
        for t in &full {
            let g = if t.up { 1.0 } else { -1.0 };
            let c = b[t.bar].2;
            assert!(g * (c - t.stop) > 0.0 && g * (t.target - c) > 0.0 && t.brk <= t.bar && t.bar - t.brk <= 3, "{t:?}");
            assert_eq!(full.iter().filter(|x| (x.bar, &x.source, x.event, x.up) == (t.bar, &t.source, t.event, t.up)).count(), 1, "{t:?}");
        }
        for n in (30..1200).step_by(23) {
            let want: Vec<_> = full.iter().filter(|t| t.bar < n).cloned().collect();
            assert_eq!(run(&b[..n], Some(&day[..n])), want, "n={n}");
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert!(find_traps(&[1.0], &[1.0, 2.0], &[1.0], None, 3).is_err());
        assert!(find_traps(&[1.0], &[2.0], &[1.0], None, 3).is_err());
        assert!(find_traps(&[1.0; 5], &[1.0; 5], &[1.0; 5], Some(&[1; 4]), 3).is_err());
        assert!(find_traps(&[1.0; 2], &[1.0; 2], &[1.0; 2], Some(&[2, 1]), 3).is_err());
        assert!(find_traps(&[], &[], &[], Some(&[]), 3).unwrap().is_empty());
    }
}
