# Protocol 4: the protocol between the core and its clients

**Status: part 1 agreed (2026-12-15); part 2 next.** Protocol 4 is what the Rust core speaks to the web UI and the
desktop shells. It is protocol 3 of the Python server (`doc/transition/3-claudia-protocol-3.json`, frozen at 52af93e)
changed where the peer-to-peer design (`doc/transition/1-claudia-local-first-p2p-redesign.md`) requires it, and typed
throughout. The Python server never speaks it (transition plan, principle 2).

| Part                       | What                                                                                      | State   |
| -------------------------- | ----------------------------------------------------------------------------------------- | ------- |
| 1. The rules               | What changes for every method, as decisions D3005–D3012                                   | agreed  |
| 2. Every method            | Each of the 286 methods of protocol 3: kept, changed or dropped, and by which rule        | here    |
| 3. The methods of M2, M3   | Parameters, answers and events of the 48 methods the vertical slice needs, typed in full | after   |

The methods of M4 to M10 get their types in the rethink of their milestone, when the module behind them is rebuilt.
This document is a design for review, not a second source of types: the Rust types of the protocol crate implement it,
derive its JSON Schema, and the web's TypeScript is generated from that schema (E18.0, "One source for the protocol's
types").

Out of scope, each with its own version and document: the protocol between peers (M9), the administration routes of a
shared server (M11), and the contract between the page and the desktop shells
(`clients/contract/shell-contract.v1.schema.json` in the source).

## Part 1: the rules

Agreed with the owner on 2026-12-15. Each rule is a decision; the decision holds it in full, with its reasons.

| Rule | Decision | In short |
| ---- | -------- | -------- |
| R1   | D3005    | The framing of protocol 3 stays: JSON frames, one answer per request, events before the answer, `hello` first, the same close codes |
| R2   | D3006    | Version 4; the welcome says which versions the core speaks; additions an older client may ignore raise a minor version |
| R3   | D3007    | Everything a command addresses is named by an id the core made, an opaque string; an ordered place is "after this id" |
| R4   | D3008    | One anchor type for "where" (after a character, a cell, a place on a slide) instead of positions; numbers only in viewport reads |
| R5   | D3009    | The 15 methods whose parameters differ per app get one shape each |
| R6   | D3010    | No `base`, no `revision`, no `stale`: a command answers with an opaque `version`; the restore consensus goes |
| R7   | D3011    | Every answer and event has a declared type; text events are id operations; an event a request caused carries its `id` as `cause` |
| R8   | D3012    | The error codes stay but `stale`; a step that waits behind a lock answers `waiting: true`, with the events `waiting`, `released` and `offline_branch` |
