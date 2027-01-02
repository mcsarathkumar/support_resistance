//! Reversal candlestick patterns. A hit at bar t uses bars <= t only. Each pattern needs a prior move of more than
//! 1 ATR over the 5 bars before it, with that move and the pattern inside one session. At most one hit per bar.
//! Gaps are not required (intraday bars rarely gap). Shapes only: no predictive value has been tested.

/// Trend lookback before the pattern, and the bars its ATR averages.
const TREND: usize = 5;
const ATR_N: usize = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Hammer,
    HangingMan,
    InvertedHammer,
    ShootingStar,
    BullishEngulfing,
    BearishEngulfing,
    PiercingLine,
    DarkCloudCover,
    MorningStar,
    EveningStar,
}

impl Pattern {
    /// True: reversal of a fall. False: reversal of a rise.
    pub fn bullish(self) -> bool {
        use Pattern::*;
        matches!(self, Hammer | InvertedHammer | BullishEngulfing | PiercingLine | MorningStar)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Bar that completes the pattern.
    pub bar: usize,
    pub pattern: Pattern,
}

#[derive(Clone, Copy, PartialEq)]
enum Move {
    Up,
    Down,
    Flat,
}

/// `day`: session id per bar (non-decreasing); None treats the series as one session.
pub fn find_patterns(o: &[f64], h: &[f64], l: &[f64], c: &[f64], day: Option<&[i64]>) -> Result<Vec<Hit>, String> {
    let n = c.len();
    if o.len() != n || h.len() != n || l.len() != n || day.is_some_and(|d| d.len() != n) {
        return Err("open/high/low/close/day must have equal length".into());
    }
    if o.iter().chain(h).chain(l).chain(c).any(|v| !v.is_finite()) || h.iter().zip(l).any(|(a, b)| a < b) {
        return Err("prices must be finite with high >= low".into());
    }
    let tr: Vec<f64> = (0..n)
        .map(|i| if i == 0 { h[0] - l[0] } else { (h[i] - l[i]).max((h[i] - c[i - 1]).abs()).max((l[i] - c[i - 1]).abs()) })
        .collect();
    Ok((TREND + 1..n).filter_map(|i| at(i, o, h, l, c, day, &tr).map(|pattern| Hit { bar: i, pattern })).collect())
}

fn at(i: usize, o: &[f64], h: &[f64], l: &[f64], c: &[f64], day: Option<&[i64]>, tr: &[f64]) -> Option<Pattern> {
    use Pattern::*;
    // (move into a pattern of `len` bars ending at i, ATR just before it)
    let before = |len: usize| {
        let s = i + 1 - len;
        if s <= TREND || day.is_some_and(|d| d[s - TREND - 1] != d[i]) {
            return (Move::Flat, 0.0);
        }
        let w = &tr[s.saturating_sub(ATR_N)..s];
        let atr = w.iter().sum::<f64>() / w.len() as f64;
        let m = c[s - 1] - c[s - TREND - 1];
        (if m > atr { Move::Up } else if m < -atr { Move::Down } else { Move::Flat }, atr)
    };
    let body = |k: usize| (c[k] - o[k]).abs();
    let up = |k: usize| c[k] > o[k];
    let down = |k: usize| c[k] < o[k];

    // three bars: long candle, small one, then a close back past the first one's midpoint
    let (a, b) = (i - 2, i - 1);
    let (m3, atr3) = before(3);
    let star = body(a) > 0.5 * atr3 && body(b) < 0.4 * body(a);
    let mid = (o[a] + c[a]) / 2.0;
    if m3 == Move::Down && star && down(a) && up(i) && c[i] > mid {
        return Some(MorningStar);
    }
    if m3 == Move::Up && star && up(a) && down(i) && c[i] < mid {
        return Some(EveningStar);
    }

    // two bars
    let (m2, atr2) = before(2);
    let big = body(b) > 0.3 * atr2;
    let half = (o[b] + c[b]) / 2.0;
    if m2 == Move::Down && big && down(b) && up(i) && o[i] <= c[b] {
        if c[i] >= o[b] && body(i) > body(b) {
            return Some(BullishEngulfing);
        }
        if c[i] > half && c[i] < o[b] {
            return Some(PiercingLine);
        }
    }
    if m2 == Move::Up && big && up(b) && down(i) && o[i] >= c[b] {
        if c[i] <= o[b] && body(i) > body(b) {
            return Some(BearishEngulfing);
        }
        if c[i] < half && c[i] > o[b] {
            return Some(DarkCloudCover);
        }
    }

    // one bar; tiny candles make wick ratios meaningless
    let (m1, atr1) = before(1);
    let range = h[i] - l[i];
    if m1 == Move::Flat || range < 0.7 * atr1 {
        return None;
    }
    let (upper, lower) = (h[i] - o[i].max(c[i]), o[i].min(c[i]) - l[i]);
    if lower >= 2.0 * body(i) && upper <= 0.15 * range {
        Some(if m1 == Move::Down { Hammer } else { HangingMan })
    } else if upper >= 2.0 * body(i) && lower <= 0.15 * range {
        Some(if m1 == Move::Down { InvertedHammer } else { ShootingStar })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pattern::*;

    type Bar = [f64; 4]; // open, high, low, close

    /// Seven bars moving `step` per bar, then `tail`.
    fn series(step: f64, tail: &[Bar]) -> [Vec<f64>; 4] {
        let trend = (0..7).map(|i| {
            let o = 100.0 + step * i as f64;
            let c = o + step;
            [o, o.max(c) + 0.2, o.min(c) - 0.2, c]
        });
        let bars: Vec<Bar> = trend.chain(tail.iter().copied()).collect();
        [0, 1, 2, 3].map(|k| bars.iter().map(|b| b[k]).collect())
    }

    fn last(step: f64, tail: &[Bar]) -> Option<Pattern> {
        let [o, h, l, c] = series(step, tail);
        find_patterns(&o, &h, &l, &c, None).unwrap().into_iter().find(|x| x.bar == c.len() - 1).map(|x| x.pattern)
    }

    #[test]
    fn each_shape_after_its_trend() {
        // the fall ends at 86, the rise at 114
        let cases: [(f64, &[Bar], Pattern); 10] = [
            (-2.0, &[[85.0, 85.6, 82.0, 85.5]], Hammer),
            (2.0, &[[115.0, 115.6, 112.0, 115.5]], HangingMan),
            (-2.0, &[[85.0, 88.0, 84.9, 85.5]], InvertedHammer),
            (2.0, &[[115.0, 118.0, 114.9, 115.5]], ShootingStar),
            (-2.0, &[[85.8, 88.6, 85.6, 88.4]], BullishEngulfing),
            (2.0, &[[114.2, 114.4, 111.4, 111.6]], BearishEngulfing),
            (-2.0, &[[85.5, 87.5, 85.4, 87.4]], PiercingLine),
            (2.0, &[[114.5, 114.6, 112.5, 112.6]], DarkCloudCover),
            (-2.0, &[[85.9, 86.1, 85.5, 85.8], [86.0, 88.4, 85.9, 88.2]], MorningStar),
            (2.0, &[[114.1, 114.5, 113.9, 114.2], [114.0, 114.1, 111.6, 111.8]], EveningStar),
        ];
        for (step, tail, want) in cases {
            assert_eq!(last(step, tail), Some(want));
            assert_eq!(want.bullish(), step < 0.0, "{want:?}");
        }
    }

    #[test]
    fn needs_a_trend_in_the_same_session_and_is_causal() {
        assert_eq!(last(0.0, &[[100.0, 100.6, 97.0, 100.5]]), None);
        let [o, h, l, c] = series(-2.0, &[[85.0, 85.6, 82.0, 85.5], [85.5, 86.0, 85.0, 85.2]]);
        let day = [1, 1, 1, 1, 1, 1, 1, 2, 2];
        assert!(find_patterns(&o, &h, &l, &c, Some(&day)).unwrap().is_empty());
        let all = find_patterns(&o, &h, &l, &c, None).unwrap();
        let cut = find_patterns(&o[..8], &h[..8], &l[..8], &c[..8], None).unwrap();
        assert_eq!(cut, all.iter().copied().filter(|x| x.bar < 8).collect::<Vec<_>>());
    }

    #[test]
    fn bad_input_is_an_error() {
        let x = [1.0; 8];
        assert!(find_patterns(&x, &x, &x, &x[..7], None).is_err());
        assert!(find_patterns(&x, &x, &x, &x, Some(&[0; 7])).is_err());
        assert!(find_patterns(&[f64::NAN; 8], &x, &x, &x, None).is_err());
    }
}
