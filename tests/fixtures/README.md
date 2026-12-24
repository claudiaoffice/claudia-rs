# fixtures

Data that more than one language reads: the TypeScript of `web/` and `layout/` today, the Rust crates as they are
built (transition plan, "The loop for one step", step 3). A change here is a change of behaviour on every side that
reads it, so the tests on each side fail until all agree.

Everything here was copied from `claudiaoffice/claudia` at commit 52af93e, where the Python side kept it, or made by
its writers at that commit (`tests/golden/record.py`, D3018).

| File                                     | From (at 52af93e)                                                   | Read by                                    |
| ---------------------------------------- | ------------------------------------------------------------------- | ------------------------------------------ |
| `fonts/starter.lock.json`                | `packages/claudia-fonts/src/claudia_fonts/starter.lock.json`        | `layout/tests/fonts.ts`, `setup.ts`        |
| `fonts/hyphenation.lock.json`            | `packages/claudia-server/src/claudia_server/hyphenation.lock.json`  | `layout/tests/fonts.ts`, `setup.ts`        |
| `fonts/selawik/` (5 fonts, `OFL.txt`)    | `packages/claudia-fonts/src/claudia_fonts/builtin/selawik/`         | `layout/tests/setup.ts` (no URL of its own) |
| `fonts/stand-in-fonts.json`              | `test-documents/stand-in-fonts.json`                                | `layout/tests/stand-ins.test.ts`           |
| `kernel/turning.json`                    | `SINE_MILLIONTHS` of `claudia_core/turning.py`, cases of `tests/test_turning.py` | `layout/tests/turning.test.ts`  |
| `computes/number_format_cases.json`      | `packages/claudia-computes/tests/number_format_cases.json`          | `web/tests/number-format.test.ts`          |
| `computes/chart_move_cases.json`         | `packages/claudia-computes/tests/chart_move_cases.json`             | `web/tests/chart-moves.test.ts`            |
| `menus/menu-collapse.json`               | `clients/contract/fixtures/menu-collapse.json`                      | `web/tests/assemble.test.ts`               |
| `office/small.<fmt>` (6 formats)         | made by `office_file` of the server's `test_server_formats.py`      | `tests/conformance/suite/uploads.py`      |
| `fonts/made/*.ttf` (9 fonts)             | made by `claudia_fonts.testing.make_font`                           | `tests/conformance/suite/fonts.py`        |
| `help/<app>/searching-and-replacing.md`  | `packages/claudia-<app>/src/claudia_<app>/help/`                    | `web/tests/search-panel-wording.test.ts`   |

`documents/<name>/document.jsonl` are documents in the form of a claudia file (D3087), made by
`crates/claudia-server/tests/seed_documents.rs`, which fails when one is not what the build writes
(`CLAUDIA_WRITE_SEEDS=1` writes them anew). The device harness of `tests/e2e/devices/` seeds its devices' working
folders with them (Taiga #1049).

| File                                     | What its main shows                                                 | Read by                                    |
| ---------------------------------------- | ------------------------------------------------------------------- | ------------------------------------------ |
| `documents/greeting/document.jsonl`      | the text "Hello world" (a comma typed and deleted), the title "Greeting" | `tests/e2e/devices/test_devices.py`   |
| `documents/beginning/document.jsonl`     | the same document with its creating step only, "Hello, world"        | `tests/e2e/devices/test_syncing_steps.py` |

The help texts are here only until help itself moves to the Rust crates (M8). The Selawik fonts are under the SIL Open
Font License 1.1 (`fonts/selawik/OFL.txt`).
