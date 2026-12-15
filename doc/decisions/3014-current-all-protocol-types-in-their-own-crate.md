---
id: D3014
title: "The protocol's types live in a crate of their own, claudia-protocol"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 One source for the protocol's types"
supersedes: []
superseded-by: []
---

# D3014 · The protocol's types live in a crate of their own, `claudia-protocol`

The types of protocol 4 (every method's parameters and answer, every event's data, the handshake) are one crate,
`claudia-protocol`. It holds one table of the methods, each with its parameters, answer and effect, and of the events,
each with its data, and derives the JSON Schema of the protocol from it. It depends on `serde`, `serde_json` and
`schemars` and on no crate of claudia. The server, the conformance harness and `xtask` depend on it; the kernel and
the engines do not: the wire is the server's concern, and it translates between the engines' types and the
protocol's.

**Notes.** A crate of its own keeps the types usable by the harnesses without the server and its runtime, and keeps
the kernel pure (CONTRIBUTING rule 7). The cost is a translation in the server where an engine's type and the
protocol's look alike; if that turns out to be most of the server, M3 may let an engine use a protocol type and say so
in a decision. The crate layout of the transition plan gains the row "Protocol". Agreed with the owner, 2026-12-15.
