---
id: D3016
title: "The PyO3 loop: shims in claudia-py, swapped in by a pytest plugin, changed tests as copies"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 The PyO3 loop"
supersedes: []
superseded-by: []
---

# D3016 · The PyO3 loop: shims in `claudia-py`, swapped in by a pytest plugin, changed tests as copies

A module of the Python core whose behaviour stays is rebuilt in its Rust crate and tested there; its Python tests at
commit 52af93e run against the Rust code through a shim.

- **Shims** are submodules of `claudia_py`, the extension `crates/claudia-py` builds with `maturin`. A shim has the
  public API of its Python module and no logic of its own: it converts, calls the Rust crate, and builds the Python
  core's own objects (such as `Refusal`) where the API returns them. `tests/pyo3-loop/shims.toml` says which shim
  replaces which module.
- **The plugin** `tests/pyo3-loop/claudia_loop.py` puts each shim into `sys.modules` before the source's conftest
  files import the Python core, so the package's own imports bind the Rust functions. It stops the run when a shim
  lacks a public name of its module, read from the module's source, or when the package was imported too early.
- **Changed tests.** A test file that a rethink changes is copied to `tests/pyo3-loop/changed/`, at its path in the
  source, with a first line `# Changed by D<number>: <why>`. The plugin runs it in place of the original, at the
  original's place, so that the source's fixtures apply. A copy that cites no decision, or has no original, stops the
  run. The source is never changed.
- **CI** checks out the source at 52af93e beside the target, on Linux, and runs the tests of every package that has a
  shim, with the plugin's own tests, Ruff and mypy.
- **The gate.** `claudia-py` is formatted, linted and documented like every crate, but has no Rust tests: a pyo3
  extension needs a Python interpreter to be tested, and the loop tests it. It has no coverage floor and is left out
  of `cargo mutants`; its logic lives in the crates it calls, which have both.

**Notes.** The first shim is `claudia_core.names` (D550, D551), rebuilt in `claudia-core`: the whole `claudia-core`
suite, 1,173 tests, passes with it, and `name_key`, `clean_name` and `name_problem` agree with Python on every code
point. Rejected: an environment variable in the source that picks the implementation (it changes the source), and a
copy of the source's tests in the target (they would drift). Agreed with the owner, 2026-12-15.
