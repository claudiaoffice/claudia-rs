---
id: D3104
title: "A window's WebSocket closes with protocol 3's codes; one that fell behind with 1011"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the window's WebSocket (#1042)"
supersedes: []
superseded-by: []
---

# D3104 · A window's WebSocket closes with protocol 3's codes; one that fell behind with 1011

The window module closes a window's `WebSocket` with these codes, each after an answer refusing the hello where there
is one (D3005: the codes 4400–4513 keep their meaning):

| When | Refusal | Close | The web |
| --- | --- | --- | --- |
| The first frame is not JSON, not a request, not `hello`, or its parameters do not read; the URL's id is no document's id | `bad_request` | 4400 | final |
| No document by that id is here | `not_found` | 4404 | final |
| No hello within 5 s | `bad_request` | 4408 | final |
| The hello names another version of the protocol, or none, checked before anything else | `unsupported_protocol` | 4426 | final |
| The document is closed until the program restarts: its store failed, or it cannot be opened (D3093) | `held` | 4513 | final |
| The document host ended, as after a panic, while the window came in or after | `restarted` | 4512 | connects again |
| The window fell behind its events and its document host let it go (D3081, D3092) | — | 1011 | connects again |
| The program stops | none, also at a hello in flight | 1001 | connects again |
| The window closed | — | the window's code, answered | — |

A document host tells a window why it lets it go, before its channel of events closes: it fell behind, a write
failed, or the program stops; a panic tells nothing, which the window takes for a document host that ended. A
program that stops closes every window itself, as `axum`'s graceful shutdown does not wait for a `WebSocket` once it
is upgraded; a frame sent to a window has 5 s and the close 1 s, so that a window that reads nothing does not keep its
task alive. Closing, the window task reads on until the window answers the close, as a socket dropped before that may
be reset (Windows does), and the window then sees 1006.

**Notes.** *Why 1011 for a window that fell behind, not 1013:* protocol 3 gave 1013 to a window that may not come back
("the document is full, or the connection was too slow"), and the web keeps it final, for protocol 3 too; reconnecting
mends a window that fell behind. 1011 is already among the codes the web connects again after. *Rejected:* 4512, which
tells the person their last change may be lost; 1008, which says the client broke a rule; a new code in 4400–4513,
which D3005 fixes. *Why no refusal as the program stops:* the web takes every refusal of a hello but `closed` and
`restarted` as final. A window that never comes back after a true fall behind reconnects every second for ever; that is
accepted for the cut. Second opinion (Fable): 1011, and the close alone at a stopping hello, both taken. Agreed with
#1048 in the shared `intercom` file. Taiga #1042.

Amended and agreed by the owner on 2026-12-19 (decisions review): the row for 4426 said "final; the web tries protocol 3"; nothing falls back since protocol 3 goes (D3115, Taiga #1138), so it reads "final".

Extended by D3225 (Taiga #1210, 2026-12-23): a window open on a document closes with 4404 when its file is taken out of the working
folder, and with 4512 when the file was changed or renamed; a hello is refused with `restarted` while the file still changes.

Extended by D3230 (Taiga #1213, 2026-12-25): 4514, final, when another file is in place of the document's.
