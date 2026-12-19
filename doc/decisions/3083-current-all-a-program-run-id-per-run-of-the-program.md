---
id: D3083
title: "A random program run id per run of the program, never kept"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: the claudia program (#1041), from the talk on the first P2P cut's architecture (#1078)"
supersedes: []
superseded-by: []
---

# D3083 · A random program run id per run of the program, never kept

At start the program draws a random 64-bit **program run id** (`ProgramRunId`) and keeps it only in memory. A
connection's hello carries it, so that a program can tell that it reached itself, or that two devices dialled each other
at once. It is never written to the data folder, and not logged.

**Notes.** Kept nowhere, it adds nothing that can be followed from one run to the next. What the hello carries and
how a tie is broken is Taiga #1058's and #1059's. Randomness is the program's (`getrandom`); the kernel draws none.
The architecture note `doc/notes/p2p-cut-architecture.md`, "Ids". Decided by the owner on 2026-12-17 (Taiga #1078).

Superseded in part, 2026-12-18, by D3161: the program run id is drawn per run and document, by `documents`, not once
per run of the program. What stands: random, 64 bits, kept only in memory, never written.

Amended 2026-12-19 with the owner's agreement (Taiga #1113), wording only: the run id became the program run id,
`ProgramRunId` (D3135).
