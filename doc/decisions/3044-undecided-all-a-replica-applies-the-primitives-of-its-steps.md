---
id: D3044
title: "A replica applies the merge primitives of its steps; inserts take the step's dots in order"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: text sequence (#1010)"
supersedes: []
superseded-by: []
---

# D3044 · A replica applies the merge primitives of its steps; inserts take the step's dots in order

The payload of a step in M1 is `Primitives`, a list of merge primitives (D3022): insert a text after a character (or
at the start), and delete ranges of dots. A `Replica` holds a `History<Primitives>` and the content, so far one
character sequence; it applies every step the history delivers and does not refuse (D3042), in the order delivered.
The history stays as it was: it knows no content and reads only the span (D3041), which `Primitives` computes from
itself: one dot per inserted character, at least one. The inserts of a step take its dots one after the other, from
its id on; a delete uses no dot, the step's id names it (for undo, D3031). Applying is total (D3023): an insert after a
character that is not here, an insert whose dots are taken, and a delete of dots that are not here change nothing.

**Notes.** D3041 left open whether the payload stays a type parameter; it does, and `Primitives` is its first real type.
Rejected: the history applying primitives itself (the delivery layer would depend on the content), and a payload that
states its span beside its primitives (two sources). One sequence per replica until #1011 decides how sequences and
registers are named; then primitives gain a target, and the command joins the payload with the shared domain (M3).
Characters' dots come from the step, so a peer cannot name a character with a dot that is not its own. Every id a step
names is created by a step in its parents' past, or by the step itself. Second opinion (Fable) agreed.

Proposed amendment, 2026-12-18 (Taiga #1115), not yet agreed by the owner: the note gained the sentence that every id a
step names is created by a step in its parents' past, or by the step itself.
