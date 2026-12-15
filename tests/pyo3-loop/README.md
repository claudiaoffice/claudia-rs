# pyo3-loop

The PyO3 loop (D3016): the Python core's tests, at commit 52af93e of `claudiaoffice/claudia`, run against the Rust
code. The source is checked out beside this repository and never changed.

| File                   | What                                                                                     |
| ---------------------- | ---------------------------------------------------------------------------------------- |
| `shims.toml`           | Which module of the Python core is replaced by which shim of `claudia_py`                |
| `claudia_loop.py`      | The pytest plugin that swaps the modules and runs changed copies of tests                |
| `changed/`             | Test files a rethink changed, at their path in the source, each citing its decision      |
| `test_claudia_loop.py` | The plugin's own tests                                                                   |

The shims are in `crates/claudia-py`. CI runs all of it in the `pyo3-loop` job of `.github/workflows/gate.yml`.

## Running it

From the repository's root, with the source checked out at 52af93e in `source/` (any folder will do), Python 3.14
and `uv`:

```sh
uv venv
uv pip install pytest==9.2.0 maturin==1.16.0 -e source/packages/claudia-core
.venv/bin/maturin develop --locked -m crates/claudia-py/Cargo.toml
PYTHONPATH=tests/pyo3-loop .venv/bin/python -m pytest -p claudia_loop source/packages/claudia-core/tests
```

The report's header names each module that was swapped: `PyO3 loop: claudia_core.names -> claudia_py.names`. Run
`maturin develop` again after changing Rust code.

## A new shim

1. A submodule of `claudia_py` in `crates/claudia-py`, with every public name of the Python module, calling the Rust
   crate that holds the logic.
2. A line in `shims.toml`.
3. Its package's tests in the CI job, and that package installed there.

## A changed test

Copy the test file to `changed/<its path in the source>` and change the copy. Its first line says why:
`# Changed by D3xxx: <why>`. The plugin runs the copy in place of the original.
