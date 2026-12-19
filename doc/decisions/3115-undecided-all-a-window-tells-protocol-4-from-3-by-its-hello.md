---
id: D3115
title: "A window tells a claudia device from a protocol 3 server by its hello: protocol 4 first, protocol 3 after 4426"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the web's session layer on protocol 4 (#1048)"
supersedes: []
superseded-by: []
---

# D3115 · A window tells a claudia device from a protocol 3 server by its hello: protocol 4 first, protocol 3 after 4426

A `claudia` device and the Python server both answer a window at `/api/docs/{id}/ws`. The web's Open dialog says
`hello` with `protocol: 4` first. A server that speaks protocol 3 refuses another version before anything else (close
4426, D2162; or an `unsupported_protocol` refusal), and the window then opens the document on protocol 3, as before.
A protocol 4 welcome opens the composes window on protocol 4. The socket that was welcomed stays the window's, so the
device sees one window attach, not one that attaches, detaches and attaches again. Connecting again later never asks
again: a window keeps the protocol it opened with. A device answers a hello of another version with close 4426 too.

**Notes.** The hello is refused before credentials or `create` are looked at, so trying protocol 4 has no side effect
on a protocol 3 server; it costs one round trip there, until the Python server goes. A recovery key and an upload are
protocol 3's alone, so a window that brings one says protocol 3 at once. *Rejected:* (b) an HTTP route on the device
that says which protocol it speaks: a route more, and the welcome already says `supported` (D3006); (c) protocol 3
first: the protocol that stays would pay the extra round trip. Second opinion (Fable): agreed, and asked that the
welcomed socket be kept and that reconnects never ask again. Taiga #1048.
