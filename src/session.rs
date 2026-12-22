//! Reference levels (previous day/week/month high-low, previous close, day open, opening range, gap, round
//! numbers, session VWAP). The caller supplies period ids (e.g. the date as an integer) so the library stays
//! timestamp-free. A level for period P uses only periods before P (opening range: only bars once it has closed).

#[derive(Clone, Debug)]
pub struct RefLevel {
    pub kind: &'static str,
    pub lo: f64,
    pub hi: f64,
    /// First bar the level is knowable and last bar it applies to (inclusive).
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug)]
pub struct RefCfg {
    /// Opening range length in bars (e.g. 3 for 15 minutes of 5-minute bars).
    pub or_bars: usize,
    /// Round-number spacing in price units; 0 disables.
    pub round_step: f64,
}

impl Default for RefCfg {
    fn default() -> Self {
        RefCfg { or_bars: 3, round_step: 0.0 }
    }
}

/// Inclusive (start, end) bar spans of consecutive equal ids; ids must be non-decreasing.
fn spans(ids: &[i64]) -> Result<Vec<(usize, usize)>, String> {
    let mut out: Vec<(usize, usize)> = vec![];
    for (i, &id) in ids.iter().enumerate() {
        match out.last_mut() {
            Some(s) if ids[s.0] == id => s.1 = i,
            Some(s) if ids[s.0] > id => return Err(format!("period ids must be non-decreasing (bar {i})")),
            _ => out.push((i, i)),
        }
    }
    Ok(out)
}

const MAX_ROUND: usize = 200;

fn hl(h: &[f64], l: &[f64], s: (usize, usize)) -> (f64, f64) {
    (h[s.0..=s.1].iter().cloned().fold(f64::NEG_INFINITY, f64::max), l[s.0..=s.1].iter().cloned().fold(f64::INFINITY, f64::min))
}

/// Previous-period high/low as levels over the whole of the next period.
fn prior(ids: &[i64], h: &[f64], l: &[f64], hi_kind: &'static str, lo_kind: &'static str, out: &mut Vec<RefLevel>) -> Result<(), String> {
    let sp = spans(ids)?;
    for w in sp.windows(2) {
        let (ph, pl) = hl(h, l, w[0]);
        out.push(RefLevel { kind: hi_kind, lo: ph, hi: ph, start: w[1].0, end: w[1].1 });
        out.push(RefLevel { kind: lo_kind, lo: pl, hi: pl, start: w[1].0, end: w[1].1 });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn reference_levels(o: &[f64], h: &[f64], l: &[f64], c: &[f64], day: &[i64], week: Option<&[i64]>, month: Option<&[i64]>, cfg: &RefCfg) -> Result<Vec<RefLevel>, String> {
    let n = c.len();
    if [o.len(), h.len(), l.len(), day.len()].iter().any(|&m| m != n) || week.is_some_and(|w| w.len() != n) || month.is_some_and(|m| m.len() != n) {
        return Err("all inputs must have the same length".into());
    }
    let mut out = vec![];
    prior(day, h, l, "PDH", "PDL", &mut out)?;
    if let Some(w) = week {
        prior(w, h, l, "PWH", "PWL", &mut out)?;
    }
    if let Some(m) = month {
        prior(m, h, l, "PMH", "PML", &mut out)?;
    }
    let sp = spans(day)?;
    for (d, s) in sp.iter().enumerate() {
        out.push(RefLevel { kind: "OPEN", lo: o[s.0], hi: o[s.0], start: s.0, end: s.1 });
        if cfg.or_bars > 0 && s.0 + cfg.or_bars - 1 < s.1 {
            let r = (s.0, s.0 + cfg.or_bars - 1);
            let (rh, rl) = hl(h, l, r);
            out.push(RefLevel { kind: "ORH", lo: rh, hi: rh, start: r.1 + 1, end: s.1 });
            out.push(RefLevel { kind: "ORL", lo: rl, hi: rl, start: r.1 + 1, end: s.1 });
        }
        if d > 0 {
            let p = sp[d - 1];
            let (ph, pl) = hl(h, l, p);
            out.push(RefLevel { kind: "PDC", lo: c[p.1], hi: c[p.1], start: s.0, end: s.1 });
            // a gap exists only when the open is outside the previous day's whole range; the zone is the empty space
            if o[s.0] > ph {
                out.push(RefLevel { kind: "GAP", lo: ph, hi: o[s.0], start: s.0, end: s.1 });
            } else if o[s.0] < pl {
                out.push(RefLevel { kind: "GAP", lo: o[s.0], hi: pl, start: s.0, end: s.1 });
            }
        }
        if cfg.round_step > 0.0 {
            let (dh, dl) = hl(h, l, *s);
            let mut m = (dl / cfg.round_step).ceil();
            if (dh / cfg.round_step).floor() - m >= MAX_ROUND as f64 {
                return Err(format!("round_step {} gives more than {MAX_ROUND} round levels in one session; use a larger step", cfg.round_step));
            }
            while m * cfg.round_step <= dh {
                let y = m * cfg.round_step;
                out.push(RefLevel { kind: "ROUND", lo: y, hi: y, start: s.0, end: s.1 });
                m += 1.0;
            }
        }
    }
    Ok(out)
}

/// Session VWAP of the typical price (h+l+c)/3, reset at each period id change; NaN while cumulative volume is zero.
pub fn vwap(h: &[f64], l: &[f64], c: &[f64], v: &[f64], day: &[i64]) -> Result<Vec<f64>, String> {
    let n = c.len();
    if [h.len(), l.len(), v.len(), day.len()].iter().any(|&m| m != n) {
        return Err("all inputs must have the same length".into());
    }
    spans(day)?;
    let (mut pv, mut vv) = (0.0, 0.0);
    Ok((0..n)
        .map(|i| {
            if i > 0 && day[i] != day[i - 1] {
                (pv, vv) = (0.0, 0.0);
            }
            pv += (h[i] + l[i] + c[i]) / 3.0 * v[i];
            vv += v[i];
            if vv > 0.0 { pv / vv } else { f64::NAN }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Day 1: bars 0..4, day 2: bars 4..8, day 3: bars 8..12.
    fn data() -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<i64>) {
        let day: Vec<i64> = (0..12).map(|i| i / 4).collect();
        let o: Vec<f64> = (0..12).map(|i| 100.0 + i as f64).collect();
        let h: Vec<f64> = o.iter().map(|v| v + 2.0).collect();
        let l: Vec<f64> = o.iter().map(|v| v - 1.0).collect();
        let c: Vec<f64> = o.iter().map(|v| v + 0.5).collect();
        (o, h, l, c, day)
    }

    fn get<'a>(r: &'a [RefLevel], k: &str, start: usize) -> Option<&'a RefLevel> {
        r.iter().find(|x| x.kind == k && x.start == start)
    }

    #[test]
    fn previous_day_levels_use_only_earlier_days() {
        let (o, h, l, c, day) = data();
        let r = reference_levels(&o, &h, &l, &c, &day, None, None, &RefCfg::default()).unwrap();
        // day 1 high = bar 3 high = 103+2 = 105, low = bar 0 low = 99; known from day 2's first bar
        assert_eq!(get(&r, "PDH", 4).map(|x| (x.hi, x.end)), Some((105.0, 7)));
        assert_eq!(get(&r, "PDL", 4).map(|x| x.lo), Some(99.0));
        assert_eq!(get(&r, "PDC", 4).map(|x| x.lo), Some(103.5));
        assert!(get(&r, "PDH", 0).is_none(), "no previous day for the first day");
        assert_eq!(get(&r, "OPEN", 8).map(|x| x.lo), Some(108.0));
    }

    #[test]
    fn opening_range_starts_after_it_closes() {
        let (o, h, l, c, day) = data();
        let r = reference_levels(&o, &h, &l, &c, &day, None, None, &RefCfg { or_bars: 2, round_step: 0.0 }).unwrap();
        // day 2 OR = bars 4,5: high 105+2 = 107, low 103; applies from bar 6
        let x = get(&r, "ORH", 6).unwrap();
        assert_eq!((x.hi, x.end), (107.0, 7));
        assert_eq!(get(&r, "ORL", 6).map(|x| x.lo), Some(103.0));
    }

    #[test]
    fn gap_only_when_open_is_outside_previous_range() {
        let (mut o, mut h, mut l, c, day) = data();
        // day 2 opens at 110 (> day 1 high 105): gap-up zone 105..110
        (o[4], h[4], l[4]) = (110.0, 112.0, 109.0);
        let r = reference_levels(&o, &h, &l, &c, &day, None, None, &RefCfg::default()).unwrap();
        assert_eq!(get(&r, "GAP", 4).map(|x| (x.lo, x.hi)), Some((105.0, 110.0)));
        assert!(get(&r, "GAP", 8).is_none());
        let _ = &mut l;
    }

    #[test]
    fn week_levels_and_round_numbers_and_bad_ids() {
        let (o, h, l, c, day) = data();
        let week: Vec<i64> = (0..12).map(|i| i / 8).collect();
        let r = reference_levels(&o, &h, &l, &c, &day, Some(&week), None, &RefCfg { or_bars: 0, round_step: 5.0 }).unwrap();
        assert_eq!(get(&r, "PWH", 8).map(|x| x.hi), Some(109.0)); // bars 0..8: max high = bar 7: 107+2
        assert!(r.iter().any(|x| x.kind == "ROUND" && x.lo == 105.0 && x.start == 0));
        let bad = vec![1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(reference_levels(&o, &h, &l, &c, &bad, None, None, &RefCfg::default()).is_err());
    }

    #[test]
    fn vwap_resets_each_day_and_is_causal() {
        let (_, h, l, c, day) = data();
        let v = vec![1.0; 12];
        let w = vwap(&h, &l, &c, &v, &day).unwrap();
        let tp = |i: usize| (h[i] + l[i] + c[i]) / 3.0;
        assert!((w[0] - tp(0)).abs() < 1e-12);
        assert!((w[5] - (tp(4) + tp(5)) / 2.0).abs() < 1e-12);
        let pre = vwap(&h[..6], &l[..6], &c[..6], &v[..6], &day[..6]).unwrap();
        assert_eq!(&w[..6], &pre[..]);
    }
}
