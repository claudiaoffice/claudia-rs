---
id: D3080
title: "The claudia program is the crate claudia-server, a library of modules and the binary claudia"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: the claudia program (#1041), from the talk on the first P2P cut's architecture (#1078)"
supersedes: []
superseded-by: []
---

# D3080 · The claudia program is the crate `claudia-server`, a library of modules and the binary `claudia`

The program that is one device is the crate `claudia-server`, as the transition plan's crate layout names it: a
library, and one binary, `claudia`, whose `main.rs` only reads the command line and runs the library. It is the only
crate with async code, the network and the clock, and the top layer (coding standards §3): it may depend on every crate
below it, and nothing depends on it. The text model is a crate of its own below it, `claudia-composes` (Taiga #1051).

Its modules:

| Module       | What it is                                                                                          |
| ------------ | --------------------------------------------------------------------------------------------------- |
| `program`    | The command line, the data folder and its lock, the settings file, starting and stopping            |
| `web`        | `axum`: the web build at `/`, one `WebSocket` route for documents, the debug route for the fingerprint |
| `window`     | One task per window: the `hello` handshake, dispatch of the methods, protocol 4 events               |
| `documents`  | From a document to its document host: starts one on demand, never two for one store                |
| `host`       | One document host per open document, the only code that touches its replica and store (D3081)      |
| `connection` | One task per connection to another device: catching up, then live steps, locks and presence         |

The document host and the connections are modules, not crates, in the first P2P cut. To keep a later move cheap,
`host` and `connection` use neither `web`, `window` nor `claudia-protocol`: the document host sends events of its
own, and `window` turns them into protocol 4 (D3014). The module for windows is not called `session`, which is the
kernel's lock session. The program is a device and is called one; `claudia-server` is a name of code, not the
glossary's server.

The program serves on 127.0.0.1 at the port given (8765 by default, as the Python server did). The web build is served
from the folder given on the command line, and `/api/docs/{id}/ws` is the one route of the Python server's two that the
transition plan keeps.

**Notes.** A crate for the connections or the document host would buy nothing now, as its tests would still need
`tokio`, and module privacy keeps the boundary; when M9 puts TLS and keys on the connections (`claudia-crypto`),
`connection` can become a crate. *For now* (Taiga #1041, until #1042 fills the route): a document's `WebSocket` is
accepted and closed with 4501, "not in this build", a code of its own after HTTP's 501, since 4426 tells the person to
reload and 1013 makes the client try again for ever; it is a constant of `web`, not of `claudia-protocol`. Built so
far: `program` and `web`; the other modules come with their tasks. The architecture note
`doc/notes/p2p-cut-architecture.md`, "Crates" and "Inside the program". Second opinion (Fable), folded into the
note. Agreed with the owner on 2026-12-17 (Taiga #1078).
