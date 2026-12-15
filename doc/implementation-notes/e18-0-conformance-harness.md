# E18.0 · The conformance harness

The server's socket tests at commit 52af93e, ported to run against a running server by URL (D3017). The Python server
is the first server under test; the Rust server follows in M2.

```
tests/conformance/suite/test_*.py ──Peer, http──▶ ws://…/api/<app>/docs/<doc>/ws, http://…/api/…
        │ fixtures: server, doc, http                          ▲
tests/conformance/claudia_conformance.py ──--python-server──▶ python -m claudia_server (source at 52af93e)
                                         ──--server-url URL──▶ any server: the stub, later the Rust server
```

| What                                                              | Result                                |
| ----------------------------------------------------------------- | ------------------------------------- |
| the harness's own tests (`test_harness.py`)                       | 17 passed                             |
| the story's example: `ping` by URL against the protocol 4 stub    | passed                                |
| the suite against the Python server (`--python-server`), 31 files | 219 passed, 1 xfailed, in about 3 min |
| each ported file, with expectations broken on purpose             | the broken tests failed (105 breaks)  |

The suite holds 187 of the 484 tests of the 31 source files it draws on (220 cases with parameters). Which files, and
why the rest stay out, is in `tests/conformance/README.md`. 43 of the server's 171 test files talk to it over a socket
or HTTP; the plan's "56 that use only the WebSocket" matches no count we could make (see the comment on the story).

## How it is built

- **`Peer`** is the source's `Peer` (`test_server_app.py`) on a real socket: `websockets`' synchronous client, with a
  timeout on every wait so a server that stays silent fails the test instead of hanging it. `refused` gives the
  close code and error code of a refused hello, as the source's did.
- **The socket's path** carries the app (`/api/<app>/docs/<doc>/ws`): a server of every app tells documents apart by
  it, where the source's in-process tests built a server of one app at `/api/docs/<doc>/ws`.
- **Documents of their own.** `doc` hashes the test's node id with a token of the run, so a rerun against the same
  server does not meet the documents of the run before.
- **An address per test.** `server` is made per test from the run's server, with the run's next address from
  `10.0.0.1` up; `Peer` and `http` send it as `X-Forwarded-For`. The Python server counts failed logins
  per address with three free tries and then a wait (D1266 of the source); a test that fails five logins and a test
  after it that logs in show that the wait stays with the first.
- **The Python server** is started as `tests/e2e/live.py` starts it (every app, sealed documents, no TLS, the lowest
  hashing cost), into a temporary folder, its output into a file there.
- **The harness's own tests** run pytest in a subprocess (`runpytest_subprocess`): in-process runs imported `httpx`
  a second time, and the launcher then no longer caught the second copy's `ConnectError` while the server started.
- **Libraries.** `websockets` 17.4 and `httpx` 0.28.1, the versions the source's lockfile pins: the Python server
  depends on both already, so the harness adds no dependency to the environment it runs in.

- **Ported by five agents, one theme each,** then the helpers that more than one file needed moved into modules of
  the suite (`people`, `windows`, `uploads`, `listings`, `fonts`, `downloads`) and its `conftest.py`; `Peer` took
  extra hello parameters, `ok()` and use as a block, which every file had worked around.
- **What changes in a port:** a real app for `ListModel` (composes, unless the behaviour is another app's); people
  added with `add_user` over the protocol; documents set up with protocol requests instead of `doc.execute`; what the
  source read from the hub (kept fonts, the log, the state) read with `fonts_in_document`, `font_file`, `log` and
  `snapshot`; listings narrowed to the test's own documents; an `Origin` of the server's own URL.

## What the real server showed

- **A bug of the Python server (size 3):** a hello refused for the reserved name "AI" is answered in English whatever
  the connection's language: the document process turns the refusal into text before the locale is applied
  (`document_side.py:321` at 52af93e). The in-process tests never crossed that boundary. Kept as a strict `xfail`
  in `test_server_app.py`, which the Rust server must pass. Not logged in Taiga: the Python server is being replaced.
- **Two source tests asserted nothing** (missing test, size 3): a viewer who hears no names
  (`test_server_people_changes.py`) and a shared mark seen by its author alone (`test_server_scrapbook.py`) checked
  frames a window had never read. The ports read them first (a `ping`), and a broken expectation now fails.
- Origin and host refusals are an HTTP 403 before the socket is accepted; only the in-process server answered 4403.
- With `X-Forwarded-For` every test is a client from elsewhere, so `/api/health` leaves out the server's version,
  which it tells only its own computer.
- A server holds at most 16 uploads at once for all clients together, and a client cannot give one back.

## Assumptions

- Only the WebSocket and HTTP on the server's URL count as "what a client sees"; the server's folder, its log and
  its settings do not.
- A real server takes only names and passwords that meet its account rules, so ported tests use names like
  `Annabelle` and passwords like `Correct-Horse-9` where the source used `ann` and `correct horse battery`.
- The stub answers with made-up ids and `version` strings; it says nothing about what a real core puts there.

## What could not be run

- The Rust server: it comes with M2.
- The suite without the source: some tests build their uploads with the source's writers and read its
  `test-documents/` (README, "Running it").
- macOS and Windows: the job runs on Linux only, like the PyO3 loop; the harness itself depends on no system.
- When pytest itself is killed (`kill -9`), the Python server it started keeps running; the source's e2e harness asks
  Linux to stop it with its parent (`ends_with_parent.py`, PROC-93), this one does not yet.
