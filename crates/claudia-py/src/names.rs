//! The shim of `claudia_core.names`: [`claudia_core::names`] with the Python module's public API.

use claudia_core::names::{self, MAX_THING_NAME, NameProblem};
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// Adds the module's functions, class and constant to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("MAX_THING_NAME", MAX_THING_NAME)?;
    module.add_function(wrap_pyfunction!(clean_name, module)?)?;
    module.add_function(wrap_pyfunction!(name_key, module)?)?;
    module.add_function(wrap_pyfunction!(name_problem, module)?)?;
    module.add_function(wrap_pyfunction!(free_name, module)?)?;
    module.add_function(wrap_pyfunction!(free_names, module)?)?;
    module.add_function(wrap_pyfunction!(distinct_name, module)?)?;
    module.add_class::<TakenNames>()
}

#[pyfunction]
fn clean_name(text: &str) -> String {
    names::clean_name(text)
}

#[pyfunction]
fn name_key(text: &str) -> String {
    names::name_key(text)
}

/// The Python core's `Refusal`, imported when it is needed: the shim stands in for a module of `claudia_core`, which
/// is still being imported when the shim is loaded.
#[pyfunction]
fn name_problem(py: Python<'_>, text: &str) -> PyResult<Option<Py<PyAny>>> {
    let Some(problem) = names::name_problem(text) else {
        return Ok(None);
    };
    let refusal = py.import("claudia_core.errors")?.getattr("Refusal")?;
    let params = PyDict::new(py);
    let template = match problem {
        NameProblem::ControlCharacter => "a name has no control characters",
        NameProblem::Empty => "a name needs some text",
        NameProblem::TooLong { limit } => {
            params.set_item("limit", limit)?;
            "a name has at most {limit} characters"
        }
    };
    Ok(Some(refusal.call((template,), Some(&params))?.unbind()))
}

#[pyfunction]
fn free_name(label: &str, taken: &Bound<'_, PyAny>) -> PyResult<String> {
    let taken = strings(taken)?;
    Ok(names::free_name(label, taken.iter().map(String::as_str)))
}

#[pyfunction]
fn free_names(label: &str, taken: &Bound<'_, PyAny>, count: usize) -> PyResult<Vec<String>> {
    let taken = strings(taken)?;
    Ok(names::free_names(label, taken.iter().map(String::as_str), count))
}

#[pyfunction]
fn distinct_name(name: &str, taken: &Bound<'_, PyAny>) -> PyResult<String> {
    let taken = strings(taken)?;
    Ok(names::distinct_name(name, taken.iter().map(String::as_str)))
}

/// `claudia_core.names.TakenNames`.
#[pyclass(module = "claudia_core.names")]
struct TakenNames(names::TakenNames);

#[pymethods]
impl TakenNames {
    #[new]
    #[pyo3(signature = (taken = None))]
    fn new(taken: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let taken = match taken {
            Some(taken) => strings(taken)?,
            None => Vec::new(),
        };
        Ok(Self(names::TakenNames::new(taken.iter().map(String::as_str))))
    }

    fn distinct(&self, name: &str) -> String {
        self.0.distinct(name)
    }

    fn take(&mut self, name: &str) -> String {
        self.0.take(name)
    }
}

/// The strings of any Python iterable: a list, a set, a generator, a dict's keys.
fn strings(iterable: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    iterable.try_iter()?.map(|item| item?.extract::<String>()).collect()
}
