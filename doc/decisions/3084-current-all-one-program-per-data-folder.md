---
id: D3084
title: "One program per data folder, locked at start"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: the claudia program (#1041), from the talk on the first P2P cut's architecture (#1078)"
supersedes: []
superseded-by: []
---

# D3084 · One program per data folder, locked at start

A program locks its data folder at start, with `std::fs::File::try_lock` on the file `<data>/lock`, and holds the
lock until it ends; the system releases it when the program stops, a crash included. When the lock is held, the
program refuses to start and says that another claudia program uses the folder. The lock file is never deleted.

**Notes.** The store's own comment says two writers on one folder would give out the same numbers (D3053), and two
programs would each keep a list of openings and draw authors. Not the settings file: an editor that saves by renaming
a new file into place would swap the file under the lock. The architecture note `doc/notes/p2p-cut-architecture.md`,
"Inside the program"; the lock file's name is Taiga #1041's, second opinion Fable. Agreed with the owner on
2026-12-17 (Taiga #1078).

Extended, 2026-12-23, by D3096: without `--data`, the data folder is the system's place for a program's data.

Extended, 2026-12-23, by D3222: a program locks its working folder in the same way.
