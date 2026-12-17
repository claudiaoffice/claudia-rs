---
id: D3021
title: "Two layers; the kernel holds the state in generic data structures"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3021 · Two layers; the kernel holds the state in generic data structures

`claudia-core` has two layers. The **replication layer** (ids, steps, causal order, merge primitives, locks, branches, undo, storage) knows no domain and depends on nothing above it. The **shared-domain layer** (objects, styles, tables, palette, CSS) sits on top of it. The replication layer holds the whole state of a document in generic data structures: character sequences, registers, position-key lists, parents, sets and counters, keyed by ids. Apps and the shared domain lower their commands into operations on them, and read through views that apply their rules (a frame kept on its slide, the back edge of a parent loop ignored). No app keeps a model of its own.

**Notes.** In Python about 280 of the 324 names apps import from `claudia_core` are shared domain, and the server reads `document.model` directly 67 times. With the kernel holding the state, "applying always succeeds" (D3023) is a property of the kernel instead of a promise every app keeps; convergence is tested once and generically (#1016); snapshots and undo work alike for every app. M1 builds only the replication layer. Grilling of #1008, Q2 and Q19. Amended 2026-12-16 with the owner, wording only: "containers" became "data structures", since the glossary's container is an object (Taiga #1022). Noted 2026-12-17 with the owner: of these structures the kernel builds sequences of characters and of ids and registers, with position-key lists and parents as views over registers (D3049); sets and counters are not built and are deferred (E18.1, Taiga #1083; Taiga item to follow).
