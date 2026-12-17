---
id: D3071
title: "A refused unit is passed over and named; it stays done, so a unit beneath it is checked against it"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: skip a refused undo (#1023)"
supersedes: []
superseded-by: []
---

# D3071 · A refused unit is passed over and named; it stays done, so a unit beneath it is checked against it

Builds D3059's skip. `Replica::undo` and `redo` walk the author's stack on the branch from the top: a unit whose
reversal would meet a step it had not seen is passed over and stays on its stack; the first unit whose reversal meets
nothing is reversed. They return `Undone`: the step made and `passed_over`, the units passed over, top first, each a
`PassedOver` with the steps its reversal would meet. When every unit is passed over, `UndoError::Refused` names them
all, top first, and no step is made; `UndoError::Nothing` means an empty stack only. A unit passed over is still done:
the own later steps that had seen the undone step are exempt from the check (D3059) only when they are not units passed
over above it, so a unit beneath one passed over is passed over too when its reversal would meet it. A unit someone
else's claim holds is not passed over: the undo waits with `UndoError::Held`, and nothing beneath it is undone (D3065).
Redo passes over alike, a redo being an undo of an undo.

**Notes.** Second opinion (Fable): reporting in the result, rather than in a query of its own, makes the list exactly
what was decided for the step made; the same walk can become a read-only query when the host's `UndoState` needs to name
the unit Ctrl-Z would undo. Without the narrowed exemption, undoing a set beneath a newer set of the same register that
was passed over sets the register back over the newer one while it stays done, and undoing rows beneath a set in them
removes the rows. A hold is temporary and core.md says an undo "is held while someone else holds the part", so a held
unit waits rather than reorder the user's undo; whether it should be passed over instead is the owner's. A refusal
mostly lasts: the steps a unit had not seen only grow, and a colleague's undo of the step it meets is such a step too,
so "once Ben undoes his change" (Taiga #1023) does not make the unit undoable under D3059's check; that is the owner's.
Supersedes D3059 in part: the undoing author's later steps that had seen the undone step are exempt from the check only
when they are not units passed over above it; the rest of D3059's check, its skip and its stacks stand. Code: `undo.rs`,
`replicated.rs` (`reversal`), `replicated/branches.rs` (`meeting`), `replica.rs`. Agreed with the owner on 2026-12-17
(Taiga #1023).
