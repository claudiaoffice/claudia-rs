---
id: D3017
title: "The conformance harness: ported copies of the server's socket tests, run against a server by URL"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 The conformance harness"
supersedes: []
superseded-by: []
---

# D3017 · The conformance harness: ported copies of the server's socket tests, run against a server by URL

The tests of `packages/claudia-server` at commit 52af93e that a client could run become the conformance suite of the
core: they run against a running server that the suite knows only by its URL, the Python server first, the Rust server
from M2.

- **Copies, ported, test by test.** The tests of a file that belong (below) are copied to `tests/conformance/suite/`,
  into a file under its name in the source, and changed only as far as a server by URL needs: the harness's `Peer` in place of Starlette's test client, a real
  app in place of the test-only `ListModel`, the account rules of a real server. Its first line names its source.
  When protocol 4 changes what a test expects, the copy changes and cites the decision.
- **Which tests.** A test belongs if everything it asserts is what a client sees (WebSocket frames and HTTP answers
  on the server's URL) and it needs nothing beyond the standard server below. Tests of internals, of the disk, the
  clock or the logs, or of a server set up differently, stay out; they come back as Rust tests when their module is
  ported. For now the suite takes the tests that already speak over a socket; tests that call the server's methods
  in-process are rewritten as socket requests milestone by milestone, as each method is built. The list, with the
  reason for what is left out, is in `tests/conformance/README.md`.
- **One standard server.** Every app, sealed documents, no TLS, passwords hashed at the lowest cost; the Python
  server is started like that with `--python-server`. Each test makes its own document under a name of its own
  (the `doc` fixture) and its own users, so tests share a server without sharing state and need no reset.
- **An address per test.** A server makes an address wait after failed logins, and every test comes from the same
  computer, so each test's sockets and HTTP requests say an address of the test's own in `X-Forwarded-For`
  (`10.0.0.1` upwards, never the same twice in a run), and the
  server under test counts clients by that header (the Python server with `--behind-proxy --proxy-hops 1`). A test
  of refused logins then holds up no other test. A server under test must count by the header the same way, and
  it sees every test as a client from elsewhere, not from its own computer.
- **The plugin** `tests/conformance/claudia_conformance.py` gives the fixtures: `server` (from `--server-url`, or
  `--python-server`), `doc`, and `http`, an HTTP client on the same URL. `--protocol` sets the version said in
  `hello`: 3 for the Python server, 4 for a protocol 4 server. Protocol 4 keeps the framing (D3005), so one client
  speaks both.
- **The stub** in `tests/conformance/stub.py` answers `hello`, `ping` and `joined` as protocol 4 says; the harness's
  own tests run against it, and the story's example (`ping` by URL) is one of them.

**Notes.** The source's tests run Starlette's in-process test client with whatever server each test builds; many build
one on `ListModel`, a document model only the tests have, and a server started from the command line serves only the
real apps. So the files cannot run unchanged by URL, unlike the PyO3 loop's (D3016), and the copies are where protocol 4
changes them anyway; the source stays the frozen reference. Rejected: running the source's files in place through a
plugin that swaps the test client (most of them build servers a URL cannot reach), a reset method in the protocol for
tests (the protocol is not for tests), one server per test (slow, and it would hide state leaking between
documents), and a server of their own for the tests of refused logins (two servers per run, and a mark on every such
test). Agreed with the owner, 2026-12-15.
