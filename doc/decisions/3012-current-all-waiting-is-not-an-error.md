---
id: D3012
title: "Errors as before, except stale; waiting is not an error"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 1: the rules"
supersedes: []
superseded-by: []
---

# D3012 · Errors as before, except stale; waiting is not an error

The error codes of protocol 3 stay with their meaning, except `stale` (D3010). A step that touches a part somebody holds
and that was made without knowing the lock (P2P design, decision 25) is not refused: it is accepted, its answer says
`waiting: true`, and two new events say when it waited and when it was let through (`waiting`, `released`). An offline
branch that is offered for merging on reconnect arrives as the event `offline_branch` (P2P design, decision 13). How
the web shows these three needs mock-ups first (P2P design, "Open work"); the protocol only carries them.

**Notes.** `locked` stays for what the author's own program knows is held (refused before it is sent); waiting covers the
crossing that no replica could have known about. Both are in the P2P design; the protocol has to be able to say them. Rule R8 of `doc/protocol/protocol-4.md`; agreed with the owner, 2026-12-15.
