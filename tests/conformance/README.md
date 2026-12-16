# conformance

The conformance suite (D3017): the server's tests that a client could run, at commit 52af93e of
`claudiaoffice/claudia`, ported to run against a running server that they know only by its URL. They run against the
Python server now and against the Rust server from M2, where they move to protocol 4.

| File                     | What                                                                                   |
| ------------------------ | -------------------------------------------------------------------------------------- |
| `claudia_conformance.py` | The pytest plugin: the fixtures `server`, `doc` and `http`, and its options            |
| `peer.py`                | `Peer`: one WebSocket connection to a document that said hello; `refused`              |
| `python_server.py`       | Starts the source's Python server as the server under test                             |
| `stub.py`                | A stub of a protocol 4 server (`hello`, `ping`, `joined`), for the harness's own tests |
| `test_harness.py`        | The harness's own tests, among them the example that runs against the stub             |
| `suite/`                 | The ported tests, under their names in `packages/claudia-server/tests/`                |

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

The small office files and fonts the tests upload are fixtures (`tests/fixtures/office/`, `tests/fixtures/fonts/made/`),
and the workbooks with charts come from the golden-file corpus (`tests/golden/`, D3018). The suite still needs the
source's packages beside it, even against another server: `test_server_embedded_fonts.py` and some tests of
`test_server_import.py` write files with the source's writers and read the server's exports with its readers. That tie
goes as those tests move to golden files of their own.

A server holds at most 16 uploads at once, for 300 seconds, for all its clients together. A test that uploads makes a
document of its upload when it is done (`uploads.used_up`); three tests cannot, and hold one each for the rest of the
run. Keep that budget in mind when porting more tests that upload.

## The fixtures

- `server`: the server under test (`server.url`, `server.protocol`), one per run, as this test's client sees it: from
  an address of the test's own (`server.address`, `10.0.0.1` upwards), which every socket and HTTP request says in `X-Forwarded-For`, so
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

A test belongs if everything it asserts is what a client sees (frames, close codes and HTTP answers on the server's
URL) and it needs nothing beyond the standard server (every app, sealed documents, the lowest hashing cost, clients
counted by `X-Forwarded-For`). For now the suite takes such tests from the files that already speak to the server
over a socket or HTTP: 43 of the server's 171 test files, of which 31 have tests that belong. Tests that call the
server's methods in-process are rewritten as socket requests milestone by milestone, as each method is built (D3017).

| Source file                          | Tests ported |
| ------------------------------------ | ------------ |
| `test_document_calls.py`             | 1 of 10      |
| `test_documents_page.py`             | 1 of 10      |
| `test_server_admin_api.py`           | 1 of 32      |
| `test_server_admission.py`           | 1 of 15      |
| `test_server_ai_consent.py`          | 10 of 12     |
| `test_server_app.py`                 | 19 of 25     |
| `test_server_audit.py`               | 14 of 15     |
| `test_server_cli.py`                 | 2 of 77      |
| `test_server_details_import.py`      | 5 of 11      |
| `test_server_download.py`            | 5 of 6       |
| `test_server_embedded_fonts.py`      | 15 of 16     |
| `test_server_existence_hidden.py`    | 1 of 4       |
| `test_server_export_import.py`       | 8 of 9       |
| `test_server_export_offload.py`      | 3 of 11      |
| `test_server_hosts.py`               | 6 of 16      |
| `test_server_idle.py`                | 1 of 7       |
| `test_server_import.py`              | 19 of 25     |
| `test_server_kept_fonts_download.py` | 2 of 2       |
| `test_server_listing.py`             | 8 of 15      |
| `test_server_login_waits.py`         | 2 of 13      |
| `test_server_membership.py`          | 7 of 33      |
| `test_server_password_methods.py`    | 2 of 4       |
| `test_server_people_changes.py`      | 11 of 13     |
| `test_server_protocol_version.py`    | 6 of 6       |
| `test_server_recovery.py`            | 6 of 19      |
| `test_server_scrapbook.py`           | 11 of 17     |
| `test_server_sealed_app.py`          | 3 of 7       |
| `test_server_sharing.py`             | 1 of 8       |
| `test_server_suite.py`               | 7 of 16      |
| `test_server_templates_api.py`       | 3 of 12      |
| `test_server_uid.py`                 | 6 of 18      |

The 12 other files that open a socket have no test that belongs:

| Source file                            | Why it stays out                                                                           |
| -------------------------------------- | ------------------------------------------------------------------------------------------ |
| `test_document_edges.py`               | a server of its own make (plain folder, one connection), and the document link's internals |
| `test_document_glasses.py`             | language packages and a plain folder; asserts on the processes                             |
| `test_document_heavy_jobs.py`          | a heavy test model, gate files on disk, the worker processes                               |
| `test_document_host.py`                | process ids, server options (`--max-documents 1`, a plain folder), an administrator        |
| `test_document_templates.py`           | a template library of its own, and internal calls                                          |
| `test_server_admin_fonts_getting.py`   | an administrator's session, and font folders on disk                                       |
| `test_server_journal_writer.py`        | stores that fail or stall on purpose, and the journal's internals                          |
| `test_server_keys_stay_out_of_logs.py` | the log, and keys read from the file on disk                                               |
| `test_server_sealed_blocks.py`         | the sealed files on disk                                                                   |
| `test_server_setup.py`                 | the model and log of an in-memory document                                                 |
| `test_server_signing_key.py`           | keys read from the file on disk; an in-memory server                                       |
| `test_supervisor.py`                   | a fake clock, killed processes, an administrator, restarts, the log                        |

Within a ported file, a test left out needs the disk, the log, the clock, a restart, a second server, a server set up
otherwise, or internals of the server. One expectation fails on the Python server and is marked `xfail(strict=True)`
with the reason: a reserved name refused in the connection's language (`test_server_app.py`). The Rust server must
pass it.
