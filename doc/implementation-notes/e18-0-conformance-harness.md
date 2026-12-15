# E18.0 · The conformance harness

The server's socket tests at commit 52af93e, ported to run against a running server by URL (D3017). The Python server
is the first server under test; the Rust server follows in M2.

```
tests/conformance/suite/test_*.py ──Peer, http──▶ ws://…/api/<app>/docs/<doc>/ws, http://…/api/…
        │ fixtures: server, doc, http                          ▲
tests/conformance/claudia_conformance.py ──--python-server──▶ python -m claudia_server (source at 52af93e)
                                         ──--server-url URL──▶ any server: the stub, later the Rust server
```

| What                                                       | Result                    |
| ---------------------------------------------------------- | ------------------------- |
| the harness's own tests (`test_harness.py`)                | 13 passed                 |
| the story's example: `ping` by URL against the protocol 4 stub | passed                |
| `hello` by URL against the Python server, started by `--python-server` | passed        |

## How it is built

- **`Peer`** is the source's `Peer` (`test_server_app.py`) on a real socket: `websockets`' synchronous client, with a
  timeout on every wait so a server that stays silent fails the test instead of hanging it. `refused` gives the
  close code and error code of a refused hello, as the source's did.
- **The socket's path** carries the app (`/api/<app>/docs/<doc>/ws`): a server of every app tells documents apart by
  it, where the source's in-process tests built a server of one app at `/api/docs/<doc>/ws`.
- **Documents of their own.** `doc` hashes the test's node id with a token of the run, so a rerun against the same
  server does not meet the documents of the run before.
- **An address per test.** `server` is made per test from the run's server, with an address `10.x.y.z` hashed
  from the test's node id; `Peer` and `http` send it as `X-Forwarded-For`. The Python server counts failed logins
  per address with three free tries and then a wait (D1266 of the source); a test that fails five logins and a test
  after it that logs in show that the wait stays with the first.
- **The Python server** is started as `tests/e2e/live.py` starts it (every app, sealed documents, no TLS, the lowest
  hashing cost), into a temporary folder, its output into a file there.
- **The harness's own tests** run pytest in a subprocess (`runpytest_subprocess`): in-process runs imported `httpx`
  a second time, and the launcher then no longer caught the second copy's `ConnectError` while the server started.
- **Libraries.** `websockets` 17.4 and `httpx` 0.28.1, the versions the source's lockfile pins: the Python server
  depends on both already, so the harness adds no dependency to the environment it runs in.

## Assumptions

- Only the WebSocket and HTTP on the server's URL count as "what a client sees"; the server's folder, its log and
  its settings do not.
- A real server takes only names and passwords that meet its account rules, so ported tests use names like
  `Annabelle` and passwords like `Correct-Horse-9` where the source used `ann` and `correct horse battery`.
- The stub answers with made-up ids and `version` strings; it says nothing about what a real core puts there.

## What could not be run

- The Rust server: it comes with M2.
- macOS and Windows: the job runs on Linux only, like the PyO3 loop; the harness itself depends on no system.
- When pytest itself is killed (`kill -9`), the Python server it started keeps running; the source's e2e harness asks
  Linux to stop it with its parent (`ends_with_parent.py`, PROC-93), this one does not yet.
