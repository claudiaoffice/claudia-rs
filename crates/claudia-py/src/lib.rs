//! The `PyO3` shims of the transition (D3016): Rust modules with the public API of the Python core's, so that the
//! Python core's own tests run against the Rust code. Each shim holds no logic of its own; it converts and calls.
//! The pytest plugin in `tests/pyo3-loop/` puts a shim in the place of its Python module. A shim goes once its
//! module's tests are ported to Rust (transition plan, "The loop for one step").

use pyo3::prelude::*;

mod names;

/// The extension module `claudia_py`, with one submodule per shim.
#[pymodule]
fn claudia_py(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let names = PyModule::new(module.py(), "names")?;
    names::register(&names)?;
    module.add_submodule(&names)
}
