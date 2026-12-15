# E18.0 · The PyO3 loop

The Python core's tests at commit 52af93e run against the Rust code (D3016). The example is `claudia_core.names`, the
names of things (D550, D551), rebuilt as `claudia_core::names` in `crates/claudia-core`.

```
source/ (claudiaoffice/claudia at 52af93e, never changed)        this repository
  packages/claudia-core/tests/*.py ──pytest -p claudia_loop──▶ tests/pyo3-loop/claudia_loop.py
  claudia_core/__init__.py: from .names import ...  ◀── sys.modules["claudia_core.names"] = claudia_py.names
                                                                 crates/claudia-py (maturin) ──▶ crates/claudia-core
```

| What                                   | Result                                                                  |
| -------------------------------------- | ----------------------------------------------------------------------- |
| `claudia-core`'s tests, plain Python   | 1,173 passed                                                            |
| the same, with `names` from Rust       | 1,173 passed; with a fault put into the Rust code on purpose, 2 failed  |
| `name_key`, `clean_name`, `name_problem` | the same as Python's on every one of the 1,112,064 code points        |
| the plugin's own tests (pytester)      | 11 passed                                                               |

## How it is built

- **The swap** happens in `pytest_load_initial_conftests`, before the source's conftest files import `claudia_core`;
  the package's own `from .names import ...` then binds the Rust functions. The submodule `claudia_py.names` is
  reached by attribute: an extension's submodules cannot be imported by name.
- **The shim's API** is checked against the module's source, read with `ast` without importing it or its package:
  every public name, and every public method of a public class, must be there, or the run stops. Only the top-level
  package is looked up, since looking up a nested one imports its parents and would bind the Python code first.
- **`Refusal`.** The Rust code says why a name is refused as `NameProblem` (a kind and its parameters, coding
  standards §6); the shim builds the Python core's `Refusal` with its template, importing `claudia_core.errors` only
  when a name is refused, since the shim is loaded while `claudia_core` is still being imported.
- **Changed copies** keep the original's node: the copy's code is imported in place of the original's, so the
  source's fixtures and test ids stay. The original's folder goes first on `sys.path`, as pytest's default import
  mode does, for the copy's sibling imports. Every copy is checked when the run starts: it cites a decision in its first
  line and has an original.
- **Where Rust and Python differ:** Python splits on U+001C to U+001F as white space and Rust does not, so
  `is_space` adds them; `str.casefold` is `caseless::default_case_fold_str`; lengths count characters, not bytes.
- **The searches are bounded**, not endless: each taken name rules out at most one number, so the free one is among
  the first `taken + 1` (pedantic clippy refuses an open range).
- **The gate**: `claudia-py` has no Rust tests (a pyo3 extension needs Python to be tested). The test step leaves it
  out of the coverage report (`--ignore-filename-regex`), and `.cargo/mutants.toml` out of mutation testing. pyo3's
  macros pass `forbid(unsafe_code)`, so no exception was needed.

## Not done

- Only `claudia-core`'s tests run. Other packages use `names` too (the server's thing names, computes, creates);
  their tests need the whole workspace of the source installed, which comes with the first shim that needs it.
- The copy of a changed test is imported without pytest's assertion rewriting, so a failing `assert` in a copy shows
  less detail than in the original.
- No changed copy exists yet; the mechanism is proven by the plugin's tests.

- `TakenNames(None)` gives no names in the shim, where Python raises `TypeError`: pyo3 cannot tell an explicit
  `None` from a missing argument without an extractor of our own. Every caller in the source passes names or nothing.
- This branch and the protocol types' (claudiaoffice/claudia-rs#5) both add `[workspace.dependencies]` to
  `Cargo.toml` and create `.cargo/mutants.toml`: the second to merge keeps both crates and both exclusions.

## What could not be run

- The `pyo3-loop` job has not run in CI yet; every step of it ran locally, with the source extracted by
  `git archive` instead of `actions/checkout`.
