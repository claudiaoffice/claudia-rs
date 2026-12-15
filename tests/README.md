# tests

Tests that span crates and the UI; each crate keeps its own unit and integration tests.

| Where          | What                                                          |
| -------------- | ------------------------------------------------------------- |
| `e2e/`         | The end-to-end specs and their harness (Python, Playwright)   |
| `fixtures/`    | Data that more than one language reads (its README says what) |
| `pyo3-loop/`   | The PyO3 loop: the Python core's tests run against Rust shims |
| `conformance/` | The protocol's conformance suite, run against a server by URL |
| `golden/`      | The golden files of import and export                         |

`e2e/` was imported from `claudiaoffice/claudia` at commit 52af93e. It does not run yet: it still imports the Python
packages of the source and starts its server, until the black-box task of E18.0 cuts those ties. `conformance/` and
`golden/` are made in E18.0 (M0).
