---
id: D3186
title: "The listener for devices holds at most 64 connections, 8 of them in their hello; more are refused \"limit\" and logged"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 M9 Cryptography, people and peers: a cap on connections to the listener for devices (Taiga #1131)"
supersedes: []
superseded-by: []
---

# D3186 · The listener for devices holds at most 64 connections, 8 of them in their hello; more are refused "limit" and logged

**The caps.** The listener for devices (D3160) holds at most 64 connections open at once, and at most 8 of them still
in their hello: from the moment it takes the connection until the hellos are done, within 5 s (D3163). A connection
counts as open until it closes, whatever the reason. Connections this device dialled are not counted: the diallers are
its own, one per document and device address (D3164).

**Settings.** Both are settings in the settings file (D3085), in the section `[listener_for_devices]`, as `open` and
`in_hello`; a value left out takes its default. Settings that would refuse every connection are refused as the file is
read: either zero, or more in their hello than open.

```toml
[listener_for_devices]
open = 64
in_hello = 8
```

**A connection over a cap** is refused: the listener sends the preamble and the closing "limit", as far as the system
takes them at once, drops the connection, and logs a warning with the other end's address, the cap it reached and its
number. It never waits on the other end, and a refused connection takes no room. An honest dialler that reads the
closing waits its longest, 30 s, before it dials again (D3164); one that sees only the connection break dials again
within a second.

**Notes.** Agreed with the owner on 2026-12-20 in the decisions walk-through (Taiga #1131): "the caps are settings in
the program's settings file, defaulting to 64 open connections and 8 still in their hello; the excess is refused and
logged." Each connection was limited before, 4 KiB before the hello and 5 s to send it (D3163), but their number was
not: anyone who reaches the listener could hold as many as they liked. It was left in #1059 because the default address
is loopback, so only programs on the same machine reach it, and limits per peer wait for known peers (M9). Caps per
listener, not per address, are what can be known before a peer proves who it is; one address can hold every place
until then. The caps are each device's own, so changing them needs no new protocol version. Every refusal is logged,
so a flood of connections floods the log too: accepted while the listener is reached from the same machine only, to be
revisited with known peers.
