# The device harness

End-to-end tests of the first P2P cut against real `claudia` programs (Taiga #1049): each device is a program of its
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

## Running it

The harness runs on Linux, Windows and macOS, in CI on all three (the job `devices` of `.github/workflows/gate.yml`).
It needs Rust, Node 22 and [uv](https://docs.astral.sh/uv/). On Linux and macOS, from the top of the repository:

```bash
cargo build --bin claudia
```

```bash
(cd web && npm ci && npm run build)
```

```bash
cd tests/e2e/devices && uv run --no-project --python 3.14 --with-requirements requirements.txt python -m pytest
```

On Windows, in PowerShell, from the top of the repository:

```powershell
cargo build --bin claudia
cd web; npm ci; npm run build; cd ..
cd tests\e2e\devices; uv run --no-project --python 3.14 --with-requirements requirements.txt python -m pytest
```

`$CLAUDIA_BINARY` names another `claudia` program, `$CLAUDIA_WEB` another web build, `$CLAUDIA_CHROMIUM` a Chromium
that is already there. Playwright's own Chromium comes with `playwright install chromium` (on Linux,
`playwright install --with-deps chromium` adds the system's libraries it needs).

## How a device runs

- **Started** with `--data` (a folder of its own under the test's), `--port 0` the first time, `--debug`,
  `--author-name` (Ana, Ben, Cleo, in the order started) and, once there is a listener, `--device` for each device
  started before it. It is ready when its log says `listening address=127.0.0.1:<port>`: the harness reads the port
  from that line, as the log comes, never after a sleep.
- **Stopped** (`stop`) as Ctrl-C stops it: every document closes cleanly, and the exit code is returned. On Linux
  and macOS that is SIGINT. Windows has no SIGINT, and one program can send another only Ctrl-Break, to a process
  group of its own: there each program is started in one, and `claudia` stops at Ctrl-Break as at Ctrl-C.
  **Killed** (`kill`) at once (SIGKILL; on Windows, `TerminateProcess`): nothing closes. **Started again** (`start`)
  on the same port and data folder, so that the windows and the other devices find it where it was; each start logs
  to a file of its own (`<name>-<n>.log`). On Linux each program ends with the test process, however that ends
  (`../ends_with_parent.py`); on macOS and Windows a test process that is itself killed leaves its programs running.
- **Seeded** (`seed`, or `HarnessDevices.start(seeds=…)`) with a document's file from `tests/fixtures/documents/`,
  before it starts, as a person copies a claudia file: the program makes the rest of the document's folder.

## The fingerprint

`HarnessDevice.fingerprint(document)` reads `GET /debug/documents/<id>/fingerprint`, which a program serves only with
`--debug`:

```json
{"document": "0000000000000a7a-1",
 "main": {"version": 1, "heads": [{"opening": 2682, "counter": 13}], "pending": [], "crossings": [],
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
    same_main(device.fingerprint(GREETING_ID) for device in (ana, ben, cleo))
```

What each task of the cut adds here:

- **#1059 (connections):** the listener's flag and its log line; `HarnessDevice.peer_address` read from that line, so
  that `HarnessDevices.start` gives each device `--device` for those started before it; a wait until every device
  shows one main, since devices that connect agree only after a while.
- **#1042, #1048, #1055 (windows, the session layer, the text view):** on `HarnessWindow`, opening a document and
  typing into it, beside `load`; the smoke test then opens the seeded document in every window.
- **#1063 (offline and back):** `author_place` in the debug route's answer, and a comparison of each device's place
  beside `same_main`.
- **#1057 (the scenarios):** its tests here, each a file `test_<scenario>.py`.
