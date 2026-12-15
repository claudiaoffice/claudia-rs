# conformance

The conformance suite (D3017): the server's tests that a client could run, at commit 52af93e of
`claudiaoffice/claudia`, ported to run against a running server that they know only by its URL. They run against the
Python server now and against the Rust server from M2, where they move to protocol 4.

| File                     | What                                                                                  |
| ------------------------ | ------------------------------------------------------------------------------------- |
| `claudia_conformance.py` | The pytest plugin: the fixtures `server`, `doc` and `http`, and its options          |
| `peer.py`                | `Peer`: one WebSocket connection to a document that said hello; `refused`            |
| `python_server.py`       | Starts the source's Python server as the server under test                           |
| `stub.py`                | A stub of a protocol 4 server (`hello`, `ping`, `joined`), for the harness's own tests |
| `test_harness.py`        | The harness's own tests, among them the example that runs against the stub          |
| `suite/`                 | The ported tests, under their names in `packages/claudia-server/tests/`              |

## Running it

Against a server that runs already:

```sh
pytest -p claudia_conformance --server-url http://127.0.0.1:8765 tests/conformance/suite
```

`--protocol 4` makes the clients say version 4 in `hello`; the default is 3, the Python server's. Against the Python
server, started for the run (it needs the source's packages; CI uses the source's own lockfile):

```sh
cd source && uv sync --frozen --all-packages && cd ..    # the source checked out at 52af93e in source/
source/.venv/bin/python -m pytest -p claudia_conformance --python-server tests/conformance
```

## The fixtures

- `server`: the server under test (`server.url`, `server.protocol`), one per run, as this test's client sees it: from
  an address of the test's own (`server.address`), which every socket and HTTP request says in `X-Forwarded-For`, so
  that the waits a server imposes after failed logins hold up no other test. The Python server is started to count
  clients by that header.
- `doc`: a document name of the test's own. A test that makes a document passes `create=True` in its first hello.
- `http`: an `httpx.Client` on the server's URL.

`Peer(server, doc=doc, user=…, password=…, app="composes", create=True)` opens the document's socket at
`/api/<app>/docs/<doc>/ws` and says hello; `peer.request(method, params)` gives the whole answer frame, and the events
that came before it are in `peer.pushed`. A real server takes only names and passwords that meet its account rules.

## A ported test

Copy the file from `packages/claudia-server/tests/` to `suite/` under the same name. Its first line names the source:
`# Ported from packages/claudia-server/tests/<name> at 52af93e (D3017)`. Change it only as far as a server by URL
needs: `Peer` and the fixtures in place of `TestClient`, a real app in place of `ListModel`, names and passwords a real
server accepts. A test that protocol 4 changes says so where it changes: `# Changed by D3xxx: <why>`.

## Which files

The server's 171 test files hold 88 that open a socket. A file belongs if everything it asserts is what a client
sees and it needs nothing beyond the standard server (every app, sealed documents, the lowest hashing cost).
