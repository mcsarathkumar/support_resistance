pub mod core;
pub mod modes;
pub mod ranges;
pub mod reaction;
pub mod session;
pub mod structure;

#[cfg(feature = "python")]
mod py {
    use super::core::{find_levels as run, Config};
    use numpy::{IntoPyArray, PyReadonlyArray1};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::PyDict;

    /// find_levels(high, low, close, k=3, atr_n=14, tol=0.5, zone_width=1.0, max_age=250, max_dist=5.0, min_span=50, zone_touches=3, min_touches=3, max_levels=3, log=False, alpha=0.05, nsim=200, seed=0, lookback=500, touch_tol=0.25, touch_gap=10, max_slope=0.1, spread=0.6)
    /// -> {"zones": {column: ndarray}, "lines": {column: ndarray}}
    #[pyfunction]
    #[pyo3(signature = (high, low, close, k=3, atr_n=14, tol=0.5, zone_width=1.0, max_age=250, max_dist=5.0, min_span=50, zone_touches=3, min_touches=3, max_levels=3, log=false, alpha=0.05, nsim=200, seed=0, lookback=500, touch_tol=0.25, touch_gap=10, max_slope=0.1, spread=0.6))]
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
        lookback: usize,
        touch_tol: f64,
        touch_gap: usize,
        max_slope: f64,
        spread: f64,
    ) -> PyResult<Bound<'py, PyDict>> {
        let cfg = Config { k, atr_n, tol, zone_width, max_age, max_dist, min_span, zone_touches, min_touches, max_levels, log, alpha, nsim, seed, lookback, touch_tol, touch_gap, max_slope, spread, ..Config::default() };
        let r = run(high.as_slice()?, low.as_slice()?, close.as_slice()?, &cfg).map_err(PyValueError::new_err)?;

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
        out.set_item("state", d.state.iter().map(|v| format!("{:?}", v)).collect::<Vec<_>>())?;
        out.set_item("event_bar", d.events.iter().map(|e| e.bar as u64).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("event_kind", d.events.iter().map(|e| format!("{:?}", e.kind)).collect::<Vec<_>>())?;
        out.set_item("event_up", d.events.iter().map(|e| e.up).collect::<Vec<_>>().into_pyarray(py))?;
        out.set_item("event_level", d.events.iter().map(|e| e.level).collect::<Vec<_>>().into_pyarray(py))?;
        // unconfirmed running extreme after the last swing: (bar, price, is_high) or None
        out.set_item("provisional", d.provisional.map(|p| (p.bar as u64, p.price, p.high)))?;
        Ok(out)
    }

    /// find_ranges(high, low, close, volume, alpha=0.05, nsim=200, seed=0)
    /// -> trading boxes: start/end/confirm(-1 while open)/breakout(1,-1,0) arrays, lo/hi/cmf/cmf_p/drift/width_atr/p arrays,
    /// kind list: Accumulation / Distribution / Range. Only boxes with p <= alpha are returned.
    #[pyfunction]
    #[pyo3(signature = (high, low, close, volume, alpha=0.05, nsim=200, seed=0, lookback=500))]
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
    ) -> PyResult<Bound<'py, PyDict>> {
        let cfg = crate::ranges::RangeCfg { alpha, nsim, seed, lookback, ..Default::default() };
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
        out.set_item("kind", r.iter().map(|v| format!("{:?}", v.kind)).collect::<Vec<_>>())?;
        Ok(out)
    }

    #[pymodule]
    fn support_resistance(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(find_levels, m)?)?;
        m.add_function(wrap_pyfunction!(find_modes, m)?)?;
        m.add_function(wrap_pyfunction!(find_ranges, m)?)?;
        m.add_function(wrap_pyfunction!(find_structure, m)?)
    }
}
