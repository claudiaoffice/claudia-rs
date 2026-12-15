# tests

Tests that span crates and the UI; each crate keeps its own unit and integration tests.

| Where          | What                                                          |
| -------------- | ------------------------------------------------------------- |
| `e2e/`         | The end-to-end specs and their harness (Python, Playwright)   |
| `conformance/` | The protocol's conformance suite, run against a server by URL |
| `golden/`      | The golden files of import and export                         |

`e2e/` is imported from `claudiaoffice/claudia` at commit 52af93e; the others are made in E18.0 (M0).
