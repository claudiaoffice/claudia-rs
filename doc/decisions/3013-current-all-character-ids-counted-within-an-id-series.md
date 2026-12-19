---
id: D3013
title: "A character's id is its id series and a counter; a client counts within an id series"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 3: the methods of M3"
supersedes: []
superseded-by: []
---

# D3013 · A character's id is its id series and a counter; a client counts within an id series

On the wire a character's id is a pair, `[series, counter]`: its id series, which stays opaque, and its counter (P2P
design, decision 5). A text travels as text chunks, each with its id series, the counter of its first character and
its text; the k-th character of a text chunk has the counter `start + k`. A client may compute that, and only that: it
never makes an id series, never compares counters of different id series, and never orders characters by their
counters. A paragraph's id is the id of its paragraph break, a character like any other. Every other id stays as D3007
says.

**Notes.** Supersedes D3007 in part: D3007 forbids computing with any id. An id for every character on the wire would
multiply what a text weighs, while consecutive characters typed by one device already have consecutive counters; the
client needs to name single characters (the caret, a selection) inside the text chunks it holds. Agreed with the owner,
2026-12-15, with protocol 4, section 3e of `doc/protocol/protocol-4.md`. The text chunk here is protocol 4's,
consecutive characters of one opening, as in `CharId(series, counter)` and `TextChunk`, not the kernel's step chunk
(Taiga #1022, D3020). Noted 2026-12-17 with the owner, notes only (E18.1, Taiga #1083). Amended 2026-12-18 with the
owner, wording only: the kernel's "chunk" became "step chunk", since the text model has a text chunk of its own (Taiga
#1051).

Amended 2026-12-19 with the owner's agreement (Taiga #1113), wording only: the run became the text chunk, the run's id
the id series, and the marker the paragraph break (D3135). The notes' "by one author" became "of one opening", which
counting within one series already implied (D3124); the decision's text never said "one author".
