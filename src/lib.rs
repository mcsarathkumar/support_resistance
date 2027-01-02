// tests may cast and compare exactly; unwrap is allowed in clippy.toml
#![cfg_attr(test, allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_sign_loss, clippy::float_cmp))]

pub mod core;
pub mod modes;
pub mod patterns;
pub mod chartpatterns;
pub mod ranges;
pub mod reaction;
pub mod session;
pub mod structure;
pub mod traps;

#[cfg(feature = "python")]
// bar indices become i64: a slice is never longer than i64::MAX
#[allow(clippy::cast_possible_wrap)]
mod py {
    use super::core::{find_levels_ohlc as run, recommended_bars as rec, Config};
    use numpy::{IntoPyArray, PyReadonlyArray1};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::PyDict;

    /// find_levels(high, low, close, k=3, atr_n=14, tol=0.5, zone_width=1.0, max_age=250, max_dist=5.0, min_span=50, zone_touches=3, min_touches=3, max_levels=3, log=False, alpha=0.05, nsim=200, seed=0, lookback=None, touch_tol=0.25, touch_gap=10, max_slope=0.1, spread=0.6, open=None, follow=3, window=10, sweep_atr=0.5, structure=False, timeframe=None, min_bars=None, vol_null=True)
    /// vol_null: significance null keeps the volatility path (clustering, time-of-day); False = iid bootstrap (old behaviour).
    /// Candle counts: lookback=None uses recommended_bars(timeframe)['detect'] (500 if timeframe is unknown); fewer than min_bars supplied candles raises ValueError (default: the timeframe's minimum, else 120; pass 0 to disable).
    /// open: optional bar opens (else each bar is assumed to open at the previous close; only wick/body measures use it).
    /// timeframe: label echoed on every zone. structure=True adds HL/LH/BOS zones. Zone extras: defends, source, wick, rejection, core_lo/hi, last_tested, reversal, reversal_bar, status, class, id; top-level "sweeps" {zone index, bar} lists pokes-and-closes-back.
    /// -> {"zones": {column: ndarray}, "lines": {column: ndarray}}
    #[pyfunction]
    #[pyo3(signature = (high, low, close, k=3, atr_n=14, tol=0.5, zone_width=1.0, max_age=250, max_dist=5.0, min_span=50, zone_touches=3, min_touches=3, max_levels=3, log=false, alpha=0.05, nsim=200, seed=0, lookback=None, touch_tol=0.25, touch_gap=10, max_slope=0.1, spread=0.6, open=None, follow=3, window=10, sweep_atr=0.5, structure=false, timeframe=None, min_bars=None, vol_null=true))]
    #[allow(clippy::too_many_arguments)]
    fn find_levels<'py>(
        py: Python<'py>,
        high: PyReadonlyArray1<'py, f64>,
        low: PyReadonlyArray1<'py, f64>,
        close: PyReadonlyArray1<'py, f64>,
        k: usize,
        atr_n: usize,
        tol: f64,
        zone_width: f64,
        max_age: usize,
        max_dist: f64,
        min_span: usize,
        zone_touches: usize,
        min_touches: usize,
        max_levels: usize,
        log: bool,
        alpha: f64,
        nsim: usize,
        seed: u64,
        lookback: Option<usize>,
        touch_tol: f64,
        touch_gap: usize,
        max_slope: f64,
        spread: f64,
        open: Option<PyReadonlyArray1<'py, f64>>,
        follow: usize,
        window: usize,
        sweep_atr: f64,
        structure: bool,
        timeframe: Option<String>,
        min_bars: Option<usize>,
        vol_null: bool,
    ) -> PyResult<Bound<'py, PyDict>> {
        let tf = timeframe.as_deref().and_then(rec);
        let lookback = lookback.unwrap_or_else(|| tf.map_or(500, |t| t.1));
        let need = min_bars.unwrap_or_else(|| tf.map_or(120, |t| t.0));
        if close.len()? < need {
            return Err(PyValueError::new_err(format!("{} candles supplied, at least {need} needed for reliable detection (see recommended_bars); pass min_bars=0 to override", close.len()?)));
        }
        let cfg = Config { k, atr_n, tol, zone_width, max_age, min_span, max_dist, zone_touches, min_touches, max_levels, log, touch_tol, touch_gap, max_slope, spread, alpha, nsim, seed, lookback, follow, window, sweep_atr, structure, vol_null };
        let c = close.as_slice()?;
        let o: Vec<f64> = match &open {
            Some(v) => v.as_slice()?.to_vec(),
            None => (0..c.len()).map(|i| if i == 0 { c[0] } else { c[i - 1] }).collect(),
        };
        let (h, l) = (high.as_slice()?, low.as_slice()?);
        // the 200+ simulated paths run without Python's lock so other threads keep going
        let r = py.detach(|| run(&o, h, l, c, &cfg)).map_err(PyValueError::new_err)?;

        let z = PyDict::new(py);
        z.set_item("lo", r.zones.iter().map(|v| v.lo).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("hi", r.zones.iter().map(|v| v.hi).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("kind", r.zones.iter().map(|v| v.kind).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("touches", r.zones.iter().map(|v| v.touches as u64).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("p", r.zones.iter().map(|v| v.p).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("end", r.zones.iter().map(|v| v.end as u64).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("broken", r.zones.iter().map(|v| v.broken).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("first", r.zones.iter().map(|v| v.first as u64).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("last", r.zones.iter().map(|v| v.last as u64).collect::<Vec<_>>().into_pyarray(py))?;

        let f = |g: fn(&super::core::Zone) -> f64| r.zones.iter().map(g).collect::<Vec<_>>().into_pyarray(py);
        z.set_item("defends", r.zones.iter().map(|v| v.defends).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("source", r.zones.iter().map(|v| v.source.clone()).collect::<Vec<_>>())?;
        z.set_item("wick", f(|v| v.wick))?;
        z.set_item("rejection", f(|v| v.rejection))?;
        z.set_item("scored", r.zones.iter().map(|v| v.scored as u64).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("core_lo", f(|v| v.core_lo))?;
        z.set_item("core_hi", f(|v| v.core_hi))?;
        z.set_item("last_tested", r.zones.iter().map(|v| v.last_tested as u64).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("reversal", r.zones.iter().map(|v| format!("{:?}", v.reversal)).collect::<Vec<_>>())?;
        z.set_item("reversal_bar", r.zones.iter().map(|v| v.reversal_bar.map_or(-1, |b| b as i64)).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("status", r.zones.iter().map(crate::core::Zone::status).collect::<Vec<_>>())?;
        z.set_item("class", r.zones.iter().map(crate::core::Zone::class).collect::<Vec<_>>())?;
        z.set_item("id", r.zones.iter().map(|v| format!("{}:{}:{}:{:.4}", v.source, v.defends, v.first, v.lo)).collect::<Vec<_>>())?;
        z.set_item("timeframe", r.zones.iter().map(|_| timeframe.clone()).collect::<Vec<_>>())?;
        let sw: Vec<(u64, u64)> = r.zones.iter().enumerate().flat_map(|(i, v)| v.sweeps.iter().map(move |&b| (i as u64, b as u64))).collect();
        let sd = PyDict::new(py);
        sd.set_item("zone", sw.iter().map(|v| v.0).collect::<Vec<_>>().into_pyarray(py))?;
        sd.set_item("bar", sw.iter().map(|v| v.1).collect::<Vec<_>>().into_pyarray(py))?;

        let l = PyDict::new(py);
        l.set_item("kind", r.lines.iter().map(|v| v.kind).collect::<Vec<_>>().into_pyarray(py))?;
        l.set_item("x0", r.lines.iter().map(|v| v.x0 as u64).collect::<Vec<_>>().into_pyarray(py))?;
        l.set_item("y0", r.lines.iter().map(|v| v.y0).collect::<Vec<_>>().into_pyarray(py))?;
        l.set_item("x1", r.lines.iter().map(|v| v.x1 as u64).collect::<Vec<_>>().into_pyarray(py))?;
        l.set_item("y1", r.lines.iter().map(|v| v.y1).collect::<Vec<_>>().into_pyarray(py))?;
        l.set_item("slope", r.lines.iter().map(|v| v.slope).collect::<Vec<_>>().into_pyarray(py))?;
        l.set_item("y_last", r.lines.iter().map(|v| v.y_last).collect::<Vec<_>>().into_pyarray(py))?;
        l.set_item("touches", r.lines.iter().map(|v| v.touches as u64).collect::<Vec<_>>().into_pyarray(py))?;
        l.set_item("p", r.lines.iter().map(|v| v.p).collect::<Vec<_>>().into_pyarray(py))?;

        let out = PyDict::new(py);
        out.set_item("zones", z)?;
        out.set_item("lines", l)?;
        out.set_item("sweeps", sd)?;
        Ok(out)
    }

    /// find_modes(high, low, close, theta_atr=2.0, bw_atr=0.5, last_n=500, nsim=30, seed=0)
    /// -> {"price", "strength", "p"} arrays: density modes of swing prices with a random-walk-null p-value.
    #[pyfunction]
    #[pyo3(signature = (high, low, close, theta_atr=2.0, bw_atr=0.5, last_n=500, nsim=30, seed=0))]
    #[allow(clippy::too_many_arguments)]
    fn find_modes<'py>(
        py: Python<'py>,
        high: PyReadonlyArray1<'py, f64>,
        low: PyReadonlyArray1<'py, f64>,
        close: PyReadonlyArray1<'py, f64>,
        theta_atr: f64,
        bw_atr: f64,
        last_n: usize,
        nsim: usize,
        seed: u64,
    ) -> PyResult<Bound<'py, PyDict>> {
        let cfg = crate::modes::ModeCfg { theta_atr, bw_atr, last_n, nsim, seed };
        let m = crate::modes::find_modes(high.as_slice()?, low.as_slice()?, close.as_slice()?, &cfg).map_err(PyValueError::new_err)?;
        let out = PyDict::new(py);
        out.set_item("price", m.iter().map(|v| v.price).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("strength", m.iter().map(|v| v.strength).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("p", m.iter().map(|v| v.p).collect::<Vec<_>>().into_pyarray(py))?;
        Ok(out)
    }

    /// find_structure(high, low, close, theta_atr=2.0, atr_n=14, eq_atr=0.25)
    /// -> {"bar","price","is_high","confirm": ndarray, "label","trend": list[str]}
    /// label: First/HH/LH/EH (highs), First/HL/LL/EL (lows); trend after each swing:
    /// Unknown/Up/Down/Expanding/Contracting/Range. `state` is the per-bar causal trend (adds Transition after a
    /// close breaks the last opposing swing); event_* are BOS/CHoCH closes; `provisional` is the unconfirmed extreme. `confirm` is the bar the swing became knowable.
    #[pyfunction]
    #[pyo3(signature = (high, low, close, theta_atr=2.0, atr_n=14, eq_atr=0.25))]
    fn find_structure<'py>(
        py: Python<'py>,
        high: PyReadonlyArray1<'py, f64>,
        low: PyReadonlyArray1<'py, f64>,
        close: PyReadonlyArray1<'py, f64>,
        theta_atr: f64,
        atr_n: usize,
        eq_atr: f64,
    ) -> PyResult<Bound<'py, PyDict>> {
        let cfg = crate::structure::StructCfg { theta_atr, atr_n, eq_atr };
        let s = crate::structure::structure(high.as_slice()?, low.as_slice()?, close.as_slice()?, &cfg).map_err(PyValueError::new_err)?;
        let out = PyDict::new(py);
        out.set_item("bar", s.iter().map(|v| v.bar as u64).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("price", s.iter().map(|v| v.price).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("is_high", s.iter().map(|v| v.high).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("confirm", s.iter().map(|v| v.confirm as u64).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("label", s.iter().map(|v| format!("{:?}", v.label)).collect::<Vec<_>>())?;
        out.set_item("trend", s.iter().map(|v| format!("{:?}", v.trend)).collect::<Vec<_>>())?;
        let d = crate::structure::dynamics(high.as_slice()?, low.as_slice()?, close.as_slice()?, &cfg).map_err(PyValueError::new_err)?;
        out.set_item("state", d.state.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>())?;
        out.set_item("event_bar", d.events.iter().map(|e| e.bar as u64).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("event_kind", d.events.iter().map(|e| format!("{:?}", e.kind)).collect::<Vec<_>>())?;
        out.set_item("event_up", d.events.iter().map(|e| e.up).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("event_level", d.events.iter().map(|e| e.level).collect::<Vec<_>>().into_pyarray(py))?;
        // unconfirmed running extreme after the last swing: (bar, price, is_high) or None
        out.set_item("provisional", d.provisional.map(|p| (p.bar as u64, p.price, p.high)))?;
        Ok(out)
    }

    /// find_ranges(high, low, close, volume, alpha=0.05, nsim=200, seed=0, lookback=500, kind_alpha=0.05)
    /// -> trading boxes: start/end/confirm(-1 while open)/breakout(1,-1,0) arrays, lo/hi/cmf/cmf_p/drift/width_atr/p arrays,
    /// sweep_bar(-1 none)/sweep_dir(+1 high swept, -1 low swept)/sweep_ext: the last stop run inside the box, against the breakout when there is one; kind list: Accumulation / Distribution / Range. Only boxes with p <= alpha are returned; the Accumulation/Distribution label needs money-flow p <= kind_alpha.
    #[pyfunction]
    #[pyo3(signature = (high, low, close, volume, alpha=0.05, nsim=200, seed=0, lookback=500, kind_alpha=0.05))]
    fn find_ranges<'py>(
        py: Python<'py>,
        high: PyReadonlyArray1<'py, f64>,
        low: PyReadonlyArray1<'py, f64>,
        close: PyReadonlyArray1<'py, f64>,
        volume: PyReadonlyArray1<'py, f64>,
        alpha: f64,
        nsim: usize,
        seed: u64,
        lookback: usize,
        kind_alpha: f64,
    ) -> PyResult<Bound<'py, PyDict>> {
        let cfg = crate::ranges::RangeCfg { alpha, kind_alpha, nsim, seed, lookback, ..Default::default() };
        let r = crate::ranges::find_ranges(high.as_slice()?, low.as_slice()?, close.as_slice()?, volume.as_slice()?, &cfg).map_err(PyValueError::new_err)?;
        let out = PyDict::new(py);
        let u = |f: fn(&crate::ranges::Range) -> u64| r.iter().map(f).collect::<Vec<_>>().into_pyarray(py);
        let d = |f: fn(&crate::ranges::Range) -> f64| r.iter().map(f).collect::<Vec<_>>().into_pyarray(py);
        out.set_item("start", u(|v| v.start as u64))?;
        out.set_item("end", u(|v| v.end as u64))?;
        out.set_item("confirm", r.iter().map(|v| v.confirm.map_or(-1, |c| c as i64)).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("breakout", r.iter().map(|v| v.breakout).collect::<Vec<_>>().into_pyarray(py))?;
        for (k, f) in [("lo", (|v| v.lo) as fn(&crate::ranges::Range) -> f64), ("hi", |v| v.hi), ("cmf", |v| v.cmf), ("cmf_p", |v| v.cmf_p), ("drift", |v| v.drift), ("width_atr", |v| v.width_atr), ("p", |v| v.p)] {
            out.set_item(k, d(f))?;
        }
        out.set_item("sweep_bar", r.iter().map(|v| v.sweep_bar.map_or(-1, |c| c as i64)).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("sweep_dir", r.iter().map(|v| v.sweep_dir).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("sweep_ext", d(|v| v.sweep_ext))?;
        out.set_item("kind", r.iter().map(|v| format!("{:?}", v.kind)).collect::<Vec<_>>())?;
        Ok(out)
    }

    /// find_reference_levels(open, high, low, close, volume, day, week=None, month=None, or_bars=3, round_step=0.0)
    /// day/week/month: int64 period ids per bar (e.g. YYYYMMDD), non-decreasing. Previous-period levels use only earlier periods.
    /// -> {"kind": list (PDH PDL PDC PWH PWL PMH PML OPEN ORH ORL GAP ROUND), "lo","hi" arrays, "start","end" bars (inclusive), "vwap": per-bar session VWAP}
    #[pyfunction]
    #[pyo3(signature = (open, high, low, close, volume, day, week=None, month=None, or_bars=3, round_step=0.0))]
    #[allow(clippy::too_many_arguments)]
    fn find_reference_levels<'py>(
        py: Python<'py>,
        open: PyReadonlyArray1<'py, f64>,
        high: PyReadonlyArray1<'py, f64>,
        low: PyReadonlyArray1<'py, f64>,
        close: PyReadonlyArray1<'py, f64>,
        volume: PyReadonlyArray1<'py, f64>,
        day: PyReadonlyArray1<'py, i64>,
        week: Option<PyReadonlyArray1<'py, i64>>,
        month: Option<PyReadonlyArray1<'py, i64>>,
        or_bars: usize,
        round_step: f64,
    ) -> PyResult<Bound<'py, PyDict>> {
        use crate::session::{reference_levels, vwap, RefCfg};
        let (w, m) = (week.as_ref().map(|v| v.as_slice()).transpose()?, month.as_ref().map(|v| v.as_slice()).transpose()?);
        let r = reference_levels(open.as_slice()?, high.as_slice()?, low.as_slice()?, close.as_slice()?, day.as_slice()?, w, m, &RefCfg { or_bars, round_step }).map_err(PyValueError::new_err)?;
        let out = PyDict::new(py);
        out.set_item("kind", r.iter().map(|v| v.kind).collect::<Vec<_>>())?;
        out.set_item("lo", r.iter().map(|v| v.lo).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("hi", r.iter().map(|v| v.hi).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("start", r.iter().map(|v| v.start as u64).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("end", r.iter().map(|v| v.end as u64).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("vwap", vwap(high.as_slice()?, low.as_slice()?, close.as_slice()?, volume.as_slice()?, day.as_slice()?).map_err(PyValueError::new_err)?.into_pyarray(py))?;
        Ok(out)
    }

    /// recommended_bars(timeframe) -> {"min", "detect", "context"} candle counts for "1m", "5m", "15m", "1h", "1d" (aliases accepted):
    /// min = below this real levels are missed; detect = default lookback; context = candles to supply so previous-day/week/month levels exist.
    #[pyfunction]
    fn recommended_bars<'py>(py: Python<'py>, timeframe: &str) -> PyResult<Bound<'py, PyDict>> {
        let (min, detect, context) = rec(timeframe).ok_or_else(|| PyValueError::new_err("unknown timeframe; use 1m, 5m, 15m, 1h or 1d"))?;
        let out = PyDict::new(py);
        out.set_item("min", min)?;
        out.set_item("detect", detect)?;
        out.set_item("context", context)?;
        Ok(out)
    }

    /// find_patterns(open, high, low, close, day=None) -> {"bar": ndarray, "pattern": list[str], "bullish": ndarray}
    /// Reversal candlestick patterns, listed at the bar that completes them. pattern: Hammer / HangingMan / InvertedHammer /
    /// ShootingStar / BullishEngulfing / BearishEngulfing / PiercingLine / DarkCloudCover / MorningStar / EveningStar.
    /// day: int64 session id per bar (e.g. YYYYMMDD); a pattern and the move before it never cross sessions.
    #[pyfunction]
    #[pyo3(signature = (open, high, low, close, day=None))]
    fn find_patterns<'py>(
        py: Python<'py>,
        open: PyReadonlyArray1<'py, f64>,
        high: PyReadonlyArray1<'py, f64>,
        low: PyReadonlyArray1<'py, f64>,
        close: PyReadonlyArray1<'py, f64>,
        day: Option<PyReadonlyArray1<'py, i64>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let d = day.as_ref().map(|v| v.as_slice()).transpose()?;
        let r = crate::patterns::find_patterns(open.as_slice()?, high.as_slice()?, low.as_slice()?, close.as_slice()?, d).map_err(PyValueError::new_err)?;
        let out = PyDict::new(py);
        out.set_item("bar", r.iter().map(|x| x.bar as u64).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("pattern", r.iter().map(|x| format!("{:?}", x.pattern)).collect::<Vec<_>>())?;
        out.set_item("bullish", r.iter().map(|x| x.pattern.bullish()).collect::<Vec<_>>().into_pyarray(py))?;
        Ok(out)
    }

    /// find_chart_patterns(high, low, close) -> dict of per-pattern lists: pattern, points [(bar, price)], known,
    /// up (1 / -1 / 0 = not broken yet), break, retest (-1 = none), stop, target, trigger_x, trigger_y, trigger_slope
    /// (the line a close must pass: trigger_y + trigger_slope * (bar - trigger_x)). A shape is knowable from `known`.
    #[pyfunction]
    fn find_chart_patterns<'py>(py: Python<'py>, high: PyReadonlyArray1<'py, f64>, low: PyReadonlyArray1<'py, f64>, close: PyReadonlyArray1<'py, f64>) -> PyResult<Bound<'py, PyDict>> {
        let r = crate::chartpatterns::find_chart_patterns(high.as_slice()?, low.as_slice()?, close.as_slice()?).map_err(PyValueError::new_err)?;
        let bar = |v: Option<usize>| v.map_or(-1, |b| b as i64);
        let out = PyDict::new(py);
        out.set_item("pattern", r.iter().map(|x| format!("{:?}", x.pattern)).collect::<Vec<_>>())?;
        out.set_item("points", r.iter().map(|x| x.points.clone()).collect::<Vec<_>>())?;
        out.set_item("known", r.iter().map(|x| x.known).collect::<Vec<_>>())?;
        out.set_item("up", r.iter().map(|x| x.up.map_or(0, |u| if u { 1 } else { -1 })).collect::<Vec<i32>>())?;
        out.set_item("break", r.iter().map(|x| bar(x.brk)).collect::<Vec<_>>())?;
        out.set_item("retest", r.iter().map(|x| bar(x.retest)).collect::<Vec<_>>())?;
        out.set_item("stop", r.iter().map(|x| x.stop).collect::<Vec<_>>())?;
        out.set_item("target", r.iter().map(|x| x.target).collect::<Vec<_>>())?;
        out.set_item("trigger_x", r.iter().map(|x| x.trigger.map_or(-1, |t| t.x as i64)).collect::<Vec<_>>())?;
        out.set_item("trigger_y", r.iter().map(|x| x.trigger.map_or(f64::NAN, |t| t.y)).collect::<Vec<_>>())?;
        out.set_item("trigger_slope", r.iter().map(|x| x.trigger.map_or(0.0, |t| t.m)).collect::<Vec<_>>())?;
        Ok(out)
    }

    /// find_traps(high, low, close, day=None, or_bars=3) -> dict of per-row lists: bar, source, event, bullish, break_bar, level,
    /// stop, target. event "Fail": price passed a level and closed back within 3 bars, trade against the break. event "Break":
    /// an inside / NR bar or the opening range was closed through, trade with it. Entry is the close of `bar`, target is 2R.
    /// source: Extreme20 (Turtle Soup) / Swing (2B) / Inside / NR4 / NR7 / Inside+NR4 / Inside+NR7 / a chart pattern's name, and
    /// with day (int64 session id per bar, intraday only) PDH / PDL / ORH / ORL; or_bars is the opening range length.
    #[pyfunction]
    #[pyo3(signature = (high, low, close, day=None, or_bars=3))]
    fn find_traps<'py>(py: Python<'py>, high: PyReadonlyArray1<'py, f64>, low: PyReadonlyArray1<'py, f64>, close: PyReadonlyArray1<'py, f64>, day: Option<PyReadonlyArray1<'py, i64>>, or_bars: usize) -> PyResult<Bound<'py, PyDict>> {
        let d = day.as_ref().map(|v| v.as_slice()).transpose()?;
        let r = crate::traps::find_traps(high.as_slice()?, low.as_slice()?, close.as_slice()?, d, or_bars).map_err(PyValueError::new_err)?;
        let out = PyDict::new(py);
        out.set_item("bar", r.iter().map(|x| x.bar).collect::<Vec<_>>())?;
        out.set_item("source", r.iter().map(|x| x.source.as_str()).collect::<Vec<_>>())?;
        out.set_item("event", r.iter().map(|x| format!("{:?}", x.event)).collect::<Vec<_>>())?;
        out.set_item("bullish", r.iter().map(|x| x.up).collect::<Vec<_>>())?;
        out.set_item("break_bar", r.iter().map(|x| x.brk).collect::<Vec<_>>())?;
        out.set_item("level", r.iter().map(|x| x.level).collect::<Vec<_>>())?;
        out.set_item("stop", r.iter().map(|x| x.stop).collect::<Vec<_>>())?;
        out.set_item("target", r.iter().map(|x| x.target).collect::<Vec<_>>())?;
        Ok(out)
    }

    #[pymodule]
    fn support_resistance(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(find_levels, m)?)?;
        m.add_function(wrap_pyfunction!(find_patterns, m)?)?;
        m.add_function(wrap_pyfunction!(find_chart_patterns, m)?)?;
        m.add_function(wrap_pyfunction!(find_traps, m)?)?;
        m.add_function(wrap_pyfunction!(find_modes, m)?)?;
        m.add_function(wrap_pyfunction!(find_ranges, m)?)?;
        m.add_function(wrap_pyfunction!(find_reference_levels, m)?)?;
        m.add_function(wrap_pyfunction!(recommended_bars, m)?)?;
        m.add_function(wrap_pyfunction!(find_structure, m)?)
    }
}
