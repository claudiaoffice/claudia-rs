---
id: D3321
title: "The desktop client holds the core, in one program for all three apps"
status: current
applies-to: all
date: 2026-12-30
round: "E18.12 The Linux desktop client (Taiga #997)"
supersedes: []
superseded-by: []
---

# D3321 · The desktop client holds the core, in one program for all three apps

1. The core runs inside the desktop client, on threads of its own. There is no server to find, start or stop.
2. One program serves composes, computes and creates. Starting it again hands over to the one that runs.
3. On Linux this is the crate `claudia-linux`, with `gtk4`, `libadwaita` and `webkit6`. It is in a new top layer, "desktop clients", which may use the host and the
   protocol. Nothing else may depend on `claudia-server`.
4. `claudia-server` has one public way to run inside another program. It starts, tells its address, says when it has ended and why, and stops. The binary `claudia`
   uses the same one, and stays.
5. The client only starts and stops the core. Everything about documents goes through the protocol, as for the browser (coding standards §3).

**Notes.**

*Why.* In the Python version the clients' main trouble was a server beside them: who starts it, owns its port, stops and updates it. And only one program may
use the data folder (D3084), so there can't be one for each app.

*Rejected.* (a) The core as a program of its own beside the client. (b) Three programs, one for each app.

*Follows.* Supersedes D3080 in part: "nothing depends on it". Building the whole workspace on Linux needs GTK's packages; outside Linux the crate is empty. The dependency
audit gets exceptions for `system-deps`, `windows-link` and `windows-sys`, which come in two versions.

The design is in `doc/notes/e18-12-architecture.md`. Agreed by the owner on 2026-12-30.
