# E18.2 · Host and Origin checked on every request

Task #1195 of the first P2P cut. The owner decided on 2026-12-20, in the decisions walk-through, that the program
checks the `Host` header on every request, and the `Origin` of every `WebSocket`, not only on the debug route (D3101,
whose notes say so). The program listens on 127.0.0.1 only, but without the checks a web page in a browser on the same
computer reaches it: through DNS rebinding, a name of the page's own that points at 127.0.0.1, and by opening a
window's `WebSocket` from its own site. The windows' sockets serve real documents, with or without `--debug`.

| Item | Where | What |
| --- | --- | --- |
| `OwnAddress` | `web::own_address` | The names of the listener the windows are served on: `127.0.0.1` or `localhost`, at its port |
| `only_for_own_address` | `web::own_address` | Layers the check over a router: every route and the web build; a request is passed on, or refused with 403 and its `Refusal` logged |
| `router` | `web` | Takes the listener's port, and layers the check over everything it serves |
| `serve_connected` | `program` | Reads the port from the listener it was given, so that a test's free port is checked as the real one is |

## How it works

- **`Host`.** It must be `127.0.0.1:<port>` or `localhost:<port>`, the port that of the listener the request came to.
  The name is compared in any case (`LocalHost`), the address and port exactly. A `Host` without a port is at 80,
  which a browser leaves out, so only a program on port 80 takes it. Another port, `08765`, `127.0.0.2` and `[::1]`
  are refused, as the program binds 127.0.0.1 alone. A request with no `Host`, or one that is not text, is refused.
- **`Origin`.** Checked only on a request that asks for a `WebSocket` (`Upgrade: websocket`, in any case), after the
  `Host`. It must be `http://` followed by an own `Host` as above: `https://`, another port and the opaque `null` are
  refused. A `WebSocket` with no `Origin` is let through: a browser always sends one for a `WebSocket`, so a client that
  sends none is no web page. The Rust tests' clients send none; the device harness's windows send their device's own.
- **Refusals.** 403, with no body, for both. The log line says the `Refusal`, `ForeignHost` or `ForeignOrigin`, and
  nothing of the request: its path names a document and its headers come from someone else (coding standards §6).
- The check is a layer over the whole router, so the debug route, the window's route, the web build and the web
  client's page fallback are all behind it; a refused request never reaches a handler.

## Tests

- `tests/own_address.rs`, against a real program on a free port with a web build and `--debug`:
  `must_not_break_a_foreign_host_and_a_foreign_origin_are_refused` (E18.2: the page and the debug route with a rebound
  `Host`, a `WebSocket` from another site); the own `Host` by address, by name and in mixed case; another port, no port,
  another loopback address, a name that only starts with the own address, and no `Host`; a `WebSocket` from the own
  page by address and by name, and one with no `Origin`; one from another port, over `https`, and from `null`.
- `src/web/own_address/tests.rs`: the same rules on header maps, besides header values that are not text, that a
  foreign `Host` is said before a foreign `Origin`, and that a plain request or an upgrade to something else is not
  refused for its `Origin`.

## Assumptions

- **A `WebSocket` without `Origin` is allowed.** The task asks to refuse one whose `Origin` is not the program's own;
  one that has none comes from no browser, and refusing it would refuse the device harness's and the Rust tests'
  clients for nothing.
- **Only a `WebSocket`'s `Origin` is checked**, as the task says. The program serves no route that changes anything
  over plain HTTP, and the browser keeps the answer of a plain request from another site from that site's page.
- **`nuxt dev` with `?server=`** (`OpenDialog.vue`, a dev-only escape hatch) can no longer open a window's `WebSocket`
  on the Rust program, as its page comes from another origin. The web build served with `--web` is the way to run the
  web client against it.
- **403 for both refusals.** A `Host` that is not the program's could have had 421 (misdirected); one status for both
  keeps the check simple, and nothing reads the difference.
