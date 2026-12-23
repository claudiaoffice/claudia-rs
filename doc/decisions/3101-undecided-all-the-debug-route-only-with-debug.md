---
id: D3101
title: "The debug route is served only with --debug, and reads only running document hosts"
status: undecided
applies-to: all
date: 2026-12-18
round: "E18.2 Server shell: the test harness (#1049)"
supersedes: []
superseded-by: []
---

# D3101 · The debug route is served only with --debug, and reads only running document hosts

The program serves `GET /debug/documents/<id>/fingerprint` (D3100) only when it is started with `--debug`. Without
the flag every path under `/debug` is not found (404), so that none of them is taken for the web client's page, as
other paths without a file are. With it, a document whose document host does not run is not found either, and the
route starts none: an id that names no document makes no folder.

The route reads through the document host, never the store, as one writer owns each replica (D3081): one request on
the windows' channel, `WindowRequest::DebugFingerprint`, named so that it is not taken for a window's, which changes
nothing and is answered with main's fingerprint. A document that could not be opened has none.

**Notes.** The answer holds a document's content, which coding standards §6 keeps out of logs: nothing logs it, and the
flag's help says it is not for a person's own documents. The program listens on 127.0.0.1 only, so the route is not
reachable from another computer. It does not check the `Host` header, though, so a web page in a browser on the same
computer could read it through DNS rebinding; that is a reason more for the flag's warning. Whether the program checks
the `Host` header, for this route and the windows' sockets, is left to the owner.
The owner decided on 2026-12-20 (decisions walk-through) that it checks both on every request, not only this route
(Taiga #1195): a request whose `Host` is not `127.0.0.1:<port>` or `localhost:<port>` of its own listener is refused,
403, and so is a `WebSocket` whose `Origin` names another page than the program's own, `http://` and one of those
names. A `WebSocket` that names no `Origin` is let through, as a browser always names one. A refusal is logged with
its kind only, never the path, which names a document, nor the headers (coding standards §6).
*Rejected:* a channel of its own for the debug route: more plumbing in the document host for a read the windows'
channel serves as well, before the connections. Fable's second opinion (2026-12-18) found that a document host that
could not open its document, waiting only for an attach, would have dropped a fingerprint asked first and then never
answered the next window; #1043 now ends such a document host at once (D3093), and a test asks a fingerprint before
the window.

Extended, 2026-12-23, by D3099: the `Origin` is checked on every request that names one, not only a `WebSocket`'s.
