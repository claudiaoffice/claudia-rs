---
id: D3013
title: "A character's id is its run and a counter; a client counts within a run"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 3: the methods of M3"
supersedes: []
superseded-by: []
---

# D3013 · A character's id is its run and a counter; a client counts within a run

On the wire a character's id is a pair, `[run, counter]`: the id of the run it was typed in, which stays opaque, and
its counter (P2P design, decision 5). A text travels as runs, each with its run id, the counter of its first character
and its text; the k-th character of a run has the counter `start + k`. A client may compute that, and only that: it
never makes a run id, never compares counters of different runs, and never orders characters by their counters. A
paragraph's id is the id of its marker, a character like any other. Every other id stays as D3007 says.

**Notes.** Supersedes D3007 in part: D3007 forbids computing with any id. An id for every character on the wire would
multiply what a text weighs, while consecutive characters typed by one device already have consecutive counters; the
client needs to name single characters (the caret, a selection) inside the runs it holds. Agreed with the owner,
2026-12-15, with protocol 4, section 3e of `doc/protocol/protocol-4.md`. The run here is protocol 4's run, consecutive
characters by one author, as in `CharId(run, counter)` and `TextRun`, not the kernel's step chunk (Taiga #1022, D3020).
Noted 2026-12-17 with the owner, notes only (E18.1, Taiga #1083). Amended 2026-12-18 with the owner, wording only: the
kernel's "chunk" became "step chunk", since the text model has a text chunk of its own (Taiga #1051).
