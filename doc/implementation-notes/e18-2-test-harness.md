# E18.2 · The test harness: real devices, browsers and a fingerprint

Task #1049 of the first P2P cut, after the architecture note `doc/notes/p2p-cut-architecture.md` ("Tests") and the
design skeleton (`doc/notes/p2p-cut-design-skeleton.md`, branch `e18-2-cut-design-skeleton`, §4). It builds the frame
every later task of the cut adds its end-to-end tests to: real `claudia` programs started, stopped, killed and started
again, browser windows on the web build they serve, and a fingerprint of each document read over a debug route. Most
of what the harness will drive is not built yet (connections #1059, the window protocol #1042, the web text view
#1048 and #1055), so the frame comes first and each of those tasks adds its part (below). It proposes D3100 and
D3101, undecided until the owner agrees their text. It builds on #1043's branch `e18-2-document-host`.

| Item | Where | What it is |
| --- | --- | --- |
| `--debug` | `program::CommandLine` | Serves the debug route as well (D3101) |
| `MainFingerprint` | `host` | Main of one document: heads, pending steps, crossings, every text and id list not empty, every register set (D3100); `MainFingerprint::of(&Replica)` is a pure function |
| `WindowRequest::DebugFingerprint` | `host` | The one read-only request the debug route sends a document host, on the windows' channel |
| `DocumentHost::main_fingerprint`, `Documents::debug_fingerprint` | `host`, `documents` | The read, through a running document host only; `None` when none runs |
| The debug route | `web::debug_route` | `GET /debug/documents/{id}/fingerprint`: `{document, main, author_place}` in JSON; 404 for everything under `/debug` without `--debug` |
| `greeting` | `tests/fixtures/documents/` | A seed document, written by `claudia-server`'s `seed_documents` test, which fails when it is stale |
| `HarnessDevice`, `HarnessDevices` | `tests/e2e/devices/claudia_devices.py` | One program, and a test's programs: start, stop, kill, start again, seed, fingerprint, logs |
| `DeviceFingerprint`, `same_main` | the same | The route's answer, the digest of main's part, the comparison that prints what each device shows |
| `HarnessWindow` | `tests/e2e/devices/claudia_windows.py` | A Chromium page on a device, with its console and the answers it got |
| The job `devices` | `.github/workflows/gate.yml` | Ruff, mypy, the web build, `claudia`, Chromium, the harness's tests |

## How it works

- **A device** is one program, started with a data folder of its own under the test's folder, `--port 0`,
  `--debug` and `--author-name`. It is ready when its log says `listening address=127.0.0.1:<port>`: a thread copies
  its standard error to a log file line by line and wakes the test at that line, so there is no sleep and no full pipe.
  A stop is Ctrl-C, and its exit code is returned: SIGINT on Linux and macOS; on Windows, which has no SIGINT, the
  program is started in a process group of its own and sent Ctrl-Break, which `claudia` answers as Ctrl-C
  (`program::interrupted`). A kill ends it at once. It starts again on the same port and data folder, so that windows
  and, later, the other devices find it where it was; each start has a log of its own. On Linux each program ends
  with the test process (`tests/e2e/ends_with_parent.py`).
- **Three systems**: the harness runs on Linux, Windows and macOS, and CI runs it on Linux and Windows, each
  with `fail-fast` off. CI ran it on macOS too until 2026-12-23, when the owner took it out: we almost never got a
  runner. The only difference in the harness is the stop; paths come from `pathlib`, ports from the program's log, and
  the seed's file keeps LF line endings everywhere (`.gitattributes`).
  `tests/e2e/devices/README.md` says how to run it on each.
- **A seed document** is a document's file put into a data folder before the program starts, as a person copies a
  claudia file; the program makes the rest of the folder. The one seed, `greeting`, has a deleted character and a
  register, so a fingerprint shows tombstones left out and a value.
- **The fingerprint** (D3100) comes from the document host, never the store, which one writer owns (D3081): the route
  sends `WindowRequest::DebugFingerprint`, which the document host serves among the windows, before connections. The
  answer is in the clear; the harness hashes main's part and compares digests, and prints both mains when they
  differ. `author_place` is `null` until #1063.
- **The debug route** (D3101) exists only with `--debug`; without it everything under `/debug` is not found. It reads
  only a running document host and starts none.
- **Browsers**: one Chromium for the run (Playwright, `$CLAUDIA_CHROMIUM` for one already there); a window per device
  loads `/` and its own assets. What the page does after that, asking `/api/docs` and opening a document's
  `WebSocket`, is not built on the program's side yet (#1042, #1048), so the smoke test checks only that the page
  loads, shows its headline, and every file of the web build is served.
- **Its own pytest root**: `tests/e2e/devices/pytest.ini`, so that `tests/e2e/conftest.py` and the specs, which still
  import the Python server, are neither loaded nor collected.

## Found in the document host

A document host that could not open its document waited for the first window to tell it why, and matched only an
attach: a fingerprint asked first would have turned that off, and every window after it would have waited forever
(Fable's second opinion found it). #1043 fixed it on its branch (19f4d10): such a document host now ends at once with
the reason, which `documents` keeps until the restart. `tests/main_fingerprint.rs` asks a fingerprint of such a
document first and then attaches a window. The request is named `DebugFingerprint`, so that it is not taken for a
window's (the coordinator, 2026-12-18); it is sent only by the debug route, so only with `--debug`, and never reaches a
document host that could not open its document, as `documents` refuses that document (D3093).

## Assumptions

- A program that was stopped frees its port at once for its next start: `tokio` binds with `SO_REUSEADDR` on Unix, and
  Windows lets a listener bind beside the old one's closing connections without it (CI on all three shows it). The
  harness asserts that a device comes back on its port, so a flaky bind would show as that assertion.
- The kernel's content of main stands in for what a person sees until `ShownText` (#1053); D3100 says how that joins.
- The tests read the debug route only for documents they made, as the answer holds document content.
- Ctrl-Break reaches the program when the harness and the program share a console, as on a Windows runner of CI
  and in a terminal. The stop's Rust test checks only that either signal ends the program (the coding standards
  forbid the `unsafe` a Rust test would need to send Ctrl-Break); the harness's stop test, which asserts the exit
  code 0, is what shows that Ctrl-Break gets there. A Ctrl-Break the program did not answer would end it with
  0xC000013A instead.

## Not done here, and who does it

- **Connections** (#1059): the program has no listener yet, so `HarnessDevice.peer_address` stays `None` and no
  `--device` is given. #1059 adds the listener's flag and log line, reads the address from it, and a wait until every
  device shows one main.
- **Typing in a window** (#1042, #1048, #1055): `HarnessWindow` loads the web build only; opening a document and typing
  come with the session layer and the text view.
- **The author's place** (#1063): `author_place` in the route's answer, and its comparison device by device.

## Adding a test

`tests/e2e/devices/README.md` says how to run the harness and what each later task adds. A test takes the fixtures it
needs, starts its devices with `devices.start(count, web=…, seeds=…)`, drives them, and ends with
`same_main(device.fingerprint(document) for device in …)`.
