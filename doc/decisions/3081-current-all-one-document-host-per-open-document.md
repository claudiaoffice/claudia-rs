---
id: D3081
title: "One document host per open document: a synchronous core in a thin task, reached only by channels"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: the claudia program (#1041), from the talk on the first P2P cut's architecture (#1078)"
supersedes: []
superseded-by: []
---

# D3081 · One document host per open document: a synchronous core in a thin task, reached only by channels

Each open document has one **document host**, which owns its `Replica` and store: one writer per document (coding
standards §14).

- **A synchronous core in a thin task.** The core takes a command and the time and returns events and its next
  deadline, as `Session::is_over` does. A thin `tokio` task around it reads the channels and sleeps until the
  deadline, so the timers are tested without a runtime.
- **The clock** is the wall clock in whole seconds, as the kernel takes it (D3028, D3069), not a monotonic one, since a
  saved session outlives a restart. The timers must stand a clock that jumps.
- **Writes to the store block**, inline in the cut; a thread per document host is the likely change if the load test
  of M2 finds it too slow, and it touches only the thin task.
- **Commands in.** Windows and connections each have a channel of their own; the document host serves windows first,
  so a connection catching up cannot hold up typing. A connection reads its catch-up from the store in parts.
- **Events out.** One bounded channel per receiver, filled without waiting. A receiver that falls behind is dropped: a
  window is closed, and a connection reconnects and catches up by its version vector. No broadcast channel, whose slow
  receivers lose events silently.
- **Snapshot and subscribe in one command**, so that nothing is missed or sent twice.
- **Stored before passed on** (D3050): only what the kernel call returned as delivered goes out, also when a receive
  fails part way.
- **A panic stays in its document** (coding standards §6): its windows are closed with one of protocol 4's close codes,
  its connections drop, and opening the document again starts a new document host from the store.

`documents` opens document hosts on demand, since a connection may ask for a document that has none, or no store yet
(a first replica, Taiga #1062).

**Notes.** The architecture note `doc/notes/p2p-cut-architecture.md`, "Inside the program". Built by Taiga
#1043–#1047; nothing of it is built by #1041. Second opinion (Fable), folded into the note. Agreed with the owner on
2026-12-17 (Taiga #1078).
