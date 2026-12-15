---
id: D3022
title: "A step is its command plus the command lowered into merge primitives"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3022 · A step is its command plus the command lowered into merge primitives

A step carries its **command** (kind, author, final values: for the history, its labels, undo and rights) and the command **lowered into merge primitives**: insert into and delete from a sequence, set a register, set a position key, set a parent, add and remove, add to a counter. The kernel merges and checks only the primitives and never interprets a command kind. A step also carries the author device's UTC time in whole seconds, passed in by the host. The time is for people only and is never used for ordering (P2P design, decision 6); it is encrypted with the content.

**Notes.** Apps define the lowering. Commands that carry final values worked in Python (replay needs no clock or randomness) and stay. The time is encrypted so that a relay, which already sees device ids and step counts, does not also learn when someone works. A lock session's result carries the time of its release. Grilling of #1008, Q3.
