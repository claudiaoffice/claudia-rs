---
id: D3020
title: "Our own replication kernel, grown from the peer-text spike"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3020 · Our own replication kernel, grown from the peer-text spike

The kernel's replication (ids, steps, causal order, the merge primitives, locks, branches, undo) is our own code, grown from `spikes/peer-text`, not a CRDT library. Loro, Automerge, yrs, diamond-types, Fugue, Peritext and Weidner's Articulated are read as references, and ideas from them are welcome.

**Notes.** The libraries merge well but offer none of what claudia needs besides merging: pending steps hidden until a lock ends (P2P design, decision 25), lock sessions (26), a signature by the author on every step (4), branches people offer and merge on purpose (13, 14, 20), and a kernel that stays pure with every dependency a decision (CONTRIBUTING, rule 7). The spike already shows step chunks, the B+ tree (2–3 µs per insert at 50,000 characters) and lock sessions. Grilling of #1008, Q1. Amended 2026-12-16 with the owner, wording only: "runs" became "chunks" (Taiga #1022). Amended 2026-12-18 with the owner, wording only: "chunks" became "step chunks", since the text model has text chunks of its own (Taiga #1051).
