# The device harness

End-to-end tests of the first P2P cut against real `claudia` programs (Taiga #1049). New tests are TypeScript with
Playwright Test (D3019), a package of its own here; the Python files are the earlier tests, kept to check our work,
and nothing new is added to them. Each device is a program of its
own, with its data folder, its port and its log; a test starts two or three, stops, kills and starts them again,
opens browser windows on them, and compares what each shows of a document by its fingerprint (D3100). It is the Rust
program's counterpart of `../live.py`, which starts the Python server, and imports nothing of that server: this
folder has its own `pytest.ini`, so the tests of `tests/e2e`, which still need it, are neither collected nor
configured here.

| File                 | What                                                                                           |
| -------------------- | ---------------------------------------------------------------------------------------------- |
| `claudia_devices.py` | `HarnessDevice` (one program), `HarnessDevices` (a test's devices), `DeviceFingerprint`, `same_main`  |
| `claudia_windows.py` | `HarnessWindow`: a Chromium page on a device, with what its console said and what it was answered; `talk` speaks protocol 4 from the page |
| `conftest.py`        | The fixtures `devices`, `browser` and `windows`; a test that fails shows every device's log     |
| `test_devices.py`    | The harness's own tests                                                                         |
| `test_window_socket.py` | A window's WebSocket on a real device (Taiga #1042): create, type, look, close codes       |
| `test_crash_recovery.py` | A device killed in a lock session shows what was typed on both devices once started again (Taiga #1045) |
| `harness/devices.ts` | TypeScript (D3019): `HarnessDevice`, `HarnessDevices`, started with `--until-input-closes` and stopped by closing their input |
| `harness/fixtures.ts` | The Playwright Test fixtures `devices` and `openWindow`; console errors fail a test, a failing test gets every log |
| `harness/composes-window.ts` | `ComposesWindow`: the web build's composes window on a device, driven by key presses and read by its `data-testid`s; `startScenarioDevice`, `textReads` |
| `one-device/*.spec.ts` | The scenarios of `doc/specs/p2p-cut/one-device.feature`, one file per rule, one test per scenario (Taiga #1057) |
| `harness/signing-in.ts` | How every test signs in: the form's name and password, and a scripted window's hello (E18.14); `connectTo` of `harness/devices.ts` is how every test connects two devices. In the Python tests it is the fixture `sign_in` |
| `harness/network.ts` | `Network`: a relay between two devices that a test breaks, as a cable pulled out, and brings back (Taiga #1065) |
| `harness/two-devices.ts` | The fixture `two`: Ana's and Ben's devices connected through a `Network`, each with a window on the document "cut" with the background's two paragraphs |
| `two-devices/*.spec.ts` | The `@core` scenarios of `doc/specs/p2p-cut/two-devices.feature`, one file per rule, one test per scenario (Taiga #1065) |
| `harness/vms.ts`     | `Vms`, `VmDevice`: the two VMs of `tests/vm/` as the host reaches them, a tunnel to each page, and the cut and the mend (Taiga #1106) |
| `two-vms/two-vms.spec.ts` | Two VMs, each running claudia, type in one document (Taiga #1106); run by `tests/vm/vms.sh check`, never in CI |
| `harness/scripted-window.ts` | `ScriptedWindow`: a window on a device scripted over protocol 4 with no browser: a hello, `replace_text` a key at a time, `look`, and every event it was sent (Taiga #1064) |
| `harness/faulty-link.ts` | `FaultyLink`: a relay between two devices that reads the peer protocol's frames, and drops, holds back or delays those of a kind, each way, or is cut and back (Taiga #1064) |
| `harness/importing.ts` | `pickFile`: sends a file to a device as the import dialog does, and holds or cancels it (Taiga #1233) |
| `harness/import-dialog.ts` | `ImportDialog`: the import dialog of the web build, a file picked in the browser's own file dialog, and what it says (Taiga #1233) |
| `harness/office-tests.ts` | What the scenarios of importing and exporting begin with, whatever the file format: Ana's front page, or her window on "Report" (Taiga #1234) |
| `import-dialog/*.spec.ts` | The scenarios of `word-import.feature` and `opendocument.feature` in `doc/specs/e18-10` in the window, in both browsers (Taiga #1233, #1234) |
| `harness/export-dialog.ts` | `ExportDialog`: the export dialog, the file the browser saves and what is in it; `DeviceSocket`: stands between a page and its device, for a made-up loss (Taiga #1235) |
| `export-dialog/*.spec.ts` | The scenarios of `word-export.feature` and `opendocument.feature` in `doc/specs/e18-10` in the window, in both browsers (Taiga #1235) |
| `imports/*.spec.ts` | The scenarios of `doc/specs/e18-10/word-import.feature` that need a device but no dialog (Taiga #1233), in the project `processes` |
| `harness/convergence.ts` | `startMesh`: two or three devices sharing a new document, each pair dialling through a `FaultyLink`; `converge`, which waits until they show one main (Taiga #1064) |
| `convergence/*.spec.ts` | Convergence with real processes: three devices, late claims, faults, restarts, meeting after being apart (Taiga #1064); the project `processes`, with no browser |

## Running it

The harness runs on Linux, Windows and macOS, in CI on Linux and Windows (the job `devices` of
`.github/workflows/gate.yml`); on macOS it is run by hand.
It needs Rust, Node 22 and [uv](https://docs.astral.sh/uv/). On Linux and macOS, from the top of the repository:

```bash
cargo build --bin claudia --example readable_link
```

```bash
(cd web && npm ci && npm run build)
```

```bash
cd tests/e2e/devices && uv run --no-project --python 3.14 --with-requirements requirements.txt python -m pytest
```

On Windows, in PowerShell, from the top of the repository:

```powershell
cargo build --bin claudia --example readable_link
cd web; npm ci; npm run build; cd ..
cd tests\e2e\devices; uv run --no-project --python 3.14 --with-requirements requirements.txt python -m pytest
```

`$CLAUDIA_BINARY` names another `claudia` program, `$CLAUDIA_WEB` another web build, `$CLAUDIA_CHROMIUM` a Chromium
that is already there. Playwright's own Chromium comes with `playwright install chromium` (on Linux,
`playwright install --with-deps chromium` adds the system's libraries it needs).

The TypeScript tests (D3019), from `tests/e2e/devices`, after the two builds above, on every system:

```bash
npm ci && npx playwright install firefox chromium && npx playwright test
```

`npm run typecheck` and `npm run lint` are what CI checks besides. `$CLAUDIA_FIREFOX` and `$CLAUDIA_CHROMIUM` name
browsers already there; `--project chromium` runs one browser only.

## How a device runs

- **Started** with `--data` (a folder of its own under the test's), `--port 0` and `--listen 127.0.0.1:0` the first
  time, `--debug` and `--device` for each device started
  before it, so that each pair of devices has one connection, dialled by the later one. It is ready when its log says
  `listening address=127.0.0.1:<port>`, then `listening for devices address=127.0.0.1:<port>`: the harness reads both
  ports from those lines, as the log comes, never after a sleep, and keeps the second as `peer_address`.
- **Stopped** (`stop`) as Ctrl-C stops it: every document closes cleanly, and the exit code is returned. On Linux
  and macOS that is SIGINT. Windows has no SIGINT, and one program can send another only Ctrl-Break, to a process
  group of its own: there each program is started in one, and `claudia` stops at Ctrl-Break as at Ctrl-C.
  **Killed** (`kill`) at once (SIGKILL; on Windows, `TerminateProcess`): nothing closes. **Started again** (`start`)
  on the same ports and data folder, so that the windows and the other devices find it where it was; each start logs
  to a file of its own (`<name>-<n>.log`). On Linux each program ends with the test process, however that ends
  (`../ends_with_parent.py`); on macOS and Windows a test process that is itself killed leaves its programs running.
- **Seeded** (`seed`, or `HarnessDevices.start(seeds=…)`) with a document's file from `tests/fixtures/documents/`,
  before it starts, as a person copies a claudia file: the program makes the rest of the document's folder.

## The fingerprint

`HarnessDevice.fingerprint(document)` reads `GET /debug/documents/<id>/fingerprint`, which a program serves only with
`--debug`:

```json
{"document": "00000000000000000000000000000a7a-1",
 "main": {"version": 2, "heads": [{"opening": "00000000000000000000000000000a7a", "counter": 13}], "pending": [], "crossings": [],
          "texts": [{"key": {"property": "text", "thing": null}, "text": "Hello world"}],
          "id_lists": [], "registers": [{"key": {"property": "title", "thing": null}, "value": {"Text": "Greeting"}}]},
 "author_place": null}
```

A device serves the fingerprint before the steps its connections have passed but it has not yet taken in, so a test
of devices that connect reads it until they agree, never once. `main` is equal on two devices exactly when they show
the same main; `same_main` compares their digests and, when they
differ, prints what each shows. `author_place` is where the device's author works, compared device by device; it is
`null` until Taiga #1063 keeps it. The answer holds the document's content: the tests read it only for documents they
made.

## Adding a test

A test takes the fixtures it needs and starts its devices:

```python
def test_a_step_reaches_every_device(devices, windows):
    ana, ben, cleo = devices.start(3, web=web_build(), seeds=GREETING)
    ...
    agree([ana, ben, cleo], GREETING_ID)
```

What each task of the cut adds here:

- **#1059 (connections), built:** `--listen` and its log line, `HarnessDevice.peer_address`, and `agree(devices,
  document)`, which reads the fingerprints again until the devices show one main, for at most 30 s. The seed document
  `empty` is a document's file with no step: seeded under another document's id, it makes a device that has none of
  that document's steps yet (`test_syncing_steps.py`).
- **#1042, #1048, #1055 (windows, the session layer, the text view):** on `HarnessWindow`, opening a document and
  typing into it, beside `load`; the smoke test then opens the seeded document in every window.
- **#1063 (offline and back):** `author_place` in the debug route's answer, and a comparison of each device's place
  beside `same_main`.
- **#1057 (the scenarios), built, in TypeScript (D3019):** `harness/` and a spec file per rule of
  `one-device.feature` in `one-device/`, each test named after its scenario. A window opens or creates its document through the start page, presses every key
  (the text view takes no inserted text), moves its caret with the arrow keys and is read by its `data-testid`s.
  `ComposesWindow.settle` waits until the device has answered every request of the window: a key press is drawn at
  once but sent only once the edit before it is answered (D3120), so a test that types in the other window or
  closes this one before then races the letters still on their way. `textReads` waits until every window draws the
  paragraphs and the device keeps them on main, which it does once the lock session ends.
- **#1065 (the two-device scenario), in TypeScript:** `HarnessDevice.connectTo` (`--device`), `copyDocumentFrom` and
  `says`, which waits for a line of the log as it comes. The fixture `two` makes the background: Ana creates the
  document and writes the two paragraphs alone, her device is stopped and its file copied to Ben's, as a device dials
  other devices only for the documents it has when it starts; then Ben's, which can't be reached itself (`isNotReached`), dials hers through a `Network`, and each opens
  a window. `Network.break` stops passing bytes on the open connection and refuses new ones, so that each device learns
  of the break only by hearing nothing, as on a real network; `back` listens again on the same port. A test that kills
  a device adds the errors its windows' browser logs while dialling it in vain to `HarnessWindow.expectedErrors`. How
  to run the two devices by hand: `doc/notes/two-devices-by-hand.md`.
- **#1064 (convergence with real processes), in TypeScript:** tests that need no browser, in the Playwright project
  `processes`, which runs them once rather than once per browser and needs no web build. `startMesh` makes two or
  three devices: Ana creates a document over protocol 4 and writes three paragraphs, her device stops, the others get
  its file, and each later device dials each earlier one it is to dial through a `FaultyLink` of its own (`TRIANGLE`:
  every pair; `CHAIN`: Ana and Cleo only through Ben). A `ScriptedWindow` types as the web client does, a key at a
  time, each sent once the one before it is answered (D3120), and stops at a refusal, as a person told the words are
  held. The devices speak TLS (#1229), so each link starts `readable_link` (`crates/claudia-server/examples/`), which has the keys of
  both from their data folders and hands it the frames in the clear. `FaultyLink` reads only the frames' lengths and kinds (D3165): `drop`, `hold` and `release`,
  `delay` on either way, `cut` and `back` as `Network` does. `converge` reads every device's fingerprint until they
  show the same main and paragraphs the test expects: a step made after a claim's release stays listed as pending for
  good (P2P design, decision 25), so equal fingerprints, not an empty `pending`, are what converging means.
