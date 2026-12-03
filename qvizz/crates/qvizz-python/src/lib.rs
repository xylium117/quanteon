//! PyO3 native extension module (`qvizz._qvizz`) for QVizz.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartOutput, Theme};

fn to_py_err(err: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(err.to_string())
}

#[pyclass]
pub struct PyChart {
    inner: Chart,
}

#[pymethods]
impl PyChart {
    #[new]
    fn new(config_json: &str) -> PyResult<Self> {
        let cfg = ChartConfig::from_json(config_json).map_err(to_py_err)?;
        let inner = Chart::new(cfg).map_err(to_py_err)?;
        Ok(Self { inner })
    }

    fn render(
        &self,
        data_json: &str,
        backend: &str,
        theme: Option<&str>,
    ) -> PyResult<(String, String)> {
        let data: ChartData = serde_json::from_str(data_json).map_err(to_py_err)?;
        let resolved_theme = match theme {
            Some(t) => Theme::by_name(t).map_err(to_py_err)?,
            None => self.inner.resolve_theme().map_err(to_py_err)?,
        };

        if backend.eq_ignore_ascii_case("html") {
            let spec = self
                .inner
                .build_spec(&data, &resolved_theme)
                .map_err(to_py_err)?;
            let html = qvizz::backends::plotly::render_plotly_html(&spec, None);
            return Ok(("html".to_string(), html));
        }

        let kind = BackendKind::from_name(backend).map_err(to_py_err)?;
        let output = self
            .inner
            .render_with_theme(&data, kind, &resolved_theme)
            .map_err(to_py_err)?;
        match output {
            ChartOutput::Svg(s) => Ok(("svg".to_string(), s)),
            ChartOutput::Html(h) => Ok(("html".to_string(), h)),
            ChartOutput::PlotlyJson(v) => Ok(("plotly".to_string(), v.to_string())),
            other => {
                let txt = other.as_text().unwrap_or_default();
                Ok((backend.to_string(), txt))
            }
        }
    }
}

#[pyfunction]
fn available_backends() -> Vec<&'static str> {
    let mut out = vec!["svg"];
    if cfg!(feature = "plotly") {
        out.push("plotly");
        out.push("html");
    }
    out
}

#[pyfunction]
fn available_palettes() -> Vec<&'static str> {
    vec![
        "okabe-ito",
        "colorblind8",
        "tableau10",
        "viridis",
        "plasma",
        "cividis",
        "blues",
        "greens",
        "oranges",
        "rdbu",
        "rgyb",
        "brbg",
        "piyg",
        "status",
    ]
}

#[pymodule]
fn _qvizz(_py: Python<'_>, m: &PyModule) -> PyResult<()> {
    m.add_class::<PyChart>()?;
    m.add_function(wrap_pyfunction!(available_backends, m)?)?;
    m.add_function(wrap_pyfunction!(available_palettes, m)?)?;
    Ok(())
}
