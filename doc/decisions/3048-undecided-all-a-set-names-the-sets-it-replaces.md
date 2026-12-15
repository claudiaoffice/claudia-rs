---
id: D3048
title: "A set names the sets it replaces; the sets left standing are the value and its losers"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: registers, position keys, parents, row and column ids (#1011)"
supersedes: []
superseded-by: []
---

# D3048 · A set names the sets it replaces; the sets left standing are the value and its losers

A register (P2P design, decision 11) holds the sets that stand: a set primitive carries its value, or none to clear
the register, and the ids of the steps whose sets of that register its author saw standing (`replaces`), which it
removes. Of the sets that stand, the one with the greatest stamp, then the greatest step id, gives the value
(D3037); the others are the **losers**, sets made at once with the winner that never saw it, and their authors are to
be told. Losers are state, not events: a loser stays until a set that saw it replaces it, so the domain remembers whom
it has told. A set is named by its step's id; a step that sets one register twice keeps the last. A `replaces` that
names a set not here (a refused step, D3042, or a peer's mistake) is passed over. A value is a small enum: an integer,
a text, a thing's id, a position key, or bytes the domain encodes; the kernel reads only ids and position keys, so an
id hidden in bytes is invisible to footprints (D3030), and whatever names a thing has a register of its own.
`Registers::setting` builds a set that replaces what stands on the replica.

**Notes.** Telling the loser at the moment of applying is not deterministic: with A, then C that saw A, and B made at
once with both, one order of arrival tells A's author and another does not. The sets that stand are a function of
the steps applied, whatever their order. Rejected: asking the history whether one step is in another's past (an index
and a walk per set, for what the author knew when making the step). Undo (D3031) reads the winning set's id to tell
whether the register still holds your value. Floats are left out of values: they have no total equality. Second
opinion (Fable) agreed.
