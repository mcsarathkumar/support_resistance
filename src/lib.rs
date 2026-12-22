pub mod core;

#[cfg(feature = "python")]
mod py {
    use super::core::{find_levels as run, Config};
    use numpy::{IntoPyArray, PyReadonlyArray1};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::PyDict;

    /// find_levels(high, low, close, k=3, atr_n=14, tol=0.5, zone_width=1.0, max_age=250, max_dist=5.0, min_span=50, zone_touches=2, min_touches=3, max_levels=3, log=False)
    /// -> {"zones": {column: ndarray}, "lines": {column: ndarray}}
    #[pyfunction]
    #[pyo3(signature = (high, low, close, k=3, atr_n=14, tol=0.5, zone_width=1.0, max_age=250, max_dist=5.0, min_span=50, zone_touches=2, min_touches=3, max_levels=3, log=false))]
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
    ) -> PyResult<Bound<'py, PyDict>> {
        let cfg = Config { k, atr_n, tol, zone_width, max_age, max_dist, min_span, zone_touches, min_touches, max_levels, log };
        let r = run(high.as_slice()?, low.as_slice()?, close.as_slice()?, &cfg).map_err(PyValueError::new_err)?;

        let z = PyDict::new(py);
        z.set_item("lo", r.zones.iter().map(|v| v.lo).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("hi", r.zones.iter().map(|v| v.hi).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("kind", r.zones.iter().map(|v| v.kind).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("touches", r.zones.iter().map(|v| v.touches as u64).collect::<Vec<_>>().into_pyarray(py))?;
        z.set_item("score", r.zones.iter().map(|v| v.score).collect::<Vec<_>>().into_pyarray(py))?;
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
        l.set_item("score", r.lines.iter().map(|v| v.score).collect::<Vec<_>>().into_pyarray(py))?;

        let out = PyDict::new(py);
        out.set_item("zones", z)?;
        out.set_item("lines", l)?;
        Ok(out)
    }

    #[pymodule]
    fn support_resistance(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(find_levels, m)?)
    }
}
