# tests

Tests that span crates and the UI; each crate keeps its own unit and integration tests.

| Where          | What                                                          |
| -------------- | ------------------------------------------------------------- |
| `e2e/`         | The end-to-end specs and their harness (Python, Playwright)   |
| `e2e/devices/` | The device harness: real `claudia` programs and browsers      |
| `vm/`          | Two Linux VMs with claudia, connected, to try sync by hand    |
| `fixtures/`    | Data that more than one language reads (its README says what) |
| `pyo3-loop/`   | The PyO3 loop: the Python core's tests run against Rust shims |
| `conformance/` | The protocol's conformance suite, run against a server by URL |
| `golden/`      | The golden files of import and export                         |
| `office/`      | Small office files for the scenarios of import, by a script   |

`e2e/devices/` starts the Rust program `claudia` and runs on Linux, Windows and macOS, in CI on the first two (job
`devices`); its `README.md` says how to run it on each (Taiga #1049). The rest of `e2e/` was imported from
`claudiaoffice/claudia` at commit 52af93e. It does not run yet: it still imports the Python packages of the source and
starts its server, until the black-box task of E18.0 cuts those ties.
`vm/` brings up two VirtualBox VMs, each with a desktop and Firefox on its own claudia, and cuts and mends the network
between them (Taiga #1133); its `README.md` says what to install and how to use it. It is #1106's setup note.
`golden/` is made in E18.0 (M0).
