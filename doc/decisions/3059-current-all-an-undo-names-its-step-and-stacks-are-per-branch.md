---
id: D3059
title: "An undo names the step it reverses; deletes are kept per character; stacks and checks are per branch"
status: current
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: per-author undo with footprints (#1012)"
supersedes: []
superseded-by: []
---

# D3059 · An undo names the step it reverses; deletes are kept per character; stacks and checks are per branch

**Naming.** A step carries `undoes`: the id of the step it reverses, or none for a step done. A redo is an undo of an
undo; there is no third kind. The field is part of step format 1, amended as D3055 amended it. It is the author's
claim: the stacks pass over one that names a step on neither stack.

**Deletes.** A character or id keeps the id of every step that deleted it, each with whether an undo revived it;
it is visible when every delete is revived (D3031). New primitives `Revive` and `ReviveIds` name the delete they
revive. A delete and a revive only add to what is known, so the result is the same in whatever order they come, a
peer's revive before its delete included. The inverse of an insert deletes the dots it took; of a delete, revives
it; of a revive, deletes again (as the redo); of a set, sets the register to the value of the winner among the sets
the undone set replaced, replacing what stands now. Losers it replaced are not made to stand again. A batch is
inverted in reverse order; a step that set one register twice is set back once.

**Stacks.** The stacks of an author on a device are derived per branch, from the steps the branch holds of that
author and device, in the order made: a step done goes on the undo stack and clears redo; an undo moves the step it
names to the other stack, as itself; refused steps and steps without primitives are no units. A branch from a
checkpoint holds, and so can undo, the steps before it.

**The check.** An undo is checked against the steps of the branch it is made on that the undone step had not seen, not
against every step the replica knows (D3031's wording): steps of other branches are not in that content and meet the
undo, if at all, when merged, as losers or crossings. An undo meets a step when both set one register, or one removes a
thing the other writes in or names (`Footprint::overlap`). Characters never meet. The undoing author's later steps on
the same device that had seen the undone step are exempt; those made at once with it, on another branch, count as
someone else's. A refused undo makes no step and consumes nothing. Ctrl-Z skips a unit whose undo would be refused and
undoes the topmost unit allowed now; the skipped unit stays on its stack and can be undone later, when nothing meets it
any more, and the host is told which units were skipped, so the window can say why.

**Notes.** A primitive of its own or a field of the payload were the alternatives for the naming; a field stands beside
`branch` and `author`, which the stacks read without the command (D3041). Second opinion (Fable) agreed with each
point; it found that add-then-remove sets of deletes diverge when a peer's revive comes first (hence the revived
marks), and that the own-steps exemption must require having seen the undone step (merges of branches). Amended
2026-12-16 with the owner: a refused unit is skipped, not blocking; skipping needs neither a new step nor local state,
since the stacks stay derived from the history (E18.1, Taiga #1012). Supersedes D3031 in part (2026-12-17, Taiga #1083):
an undo of a set is no longer allowed because the register still holds your value; it is refused when a step of its
branch outside the undone set's past set the same register, a set made at once that lost included.

Superseded in part, 2026-12-17, by D3071: the exemption of the undoing author's later steps that had seen the undone
step no longer covers units passed over above it, which are still done, so a unit beneath them is checked against them;
the rest of the check, the skip and the stacks stand.
Superseded in part, 2026-12-17, by D3072: the inverse of a removal of ids that the branch holds out (D3058) revives none
of them; every other inverse stands.
