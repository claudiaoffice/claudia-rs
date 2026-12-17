---
id: D3072
title: "Undoing a removal held out of the branch revives nothing"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: per-author undo with footprints (#1012), proposal written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3072 · Undoing a removal held out of the branch revives nothing

When a step is undone on a branch that holds its removal out (D3058: a delete of ids that crossed work made at once),
its inverse revives none of the ids that removal named: the removal removed nothing on that branch, so there is nothing
to bring back. The rest of the step is inverted as D3059 says. The inverse is computed once, by the replica that makes
the undo, from the branch view it is made on (`BranchView::holds_out`), and travels as the undo's payload; any branch
that holds the undo holds the crossing too. A removal held out does not refuse an undo either: its removals do not count
in the check (D3059). Deleted characters are no removals (D3034), so a delete of characters is revived as before.

**Notes.** Found in the review of #1012. Before, the undo of such a removal revived ids that were never removed there,
changing nothing visible, and its redo, having seen the work the removal crossed, removed that row and the colleague's
work in it. *Fable:* invert it to nothing, as built. Supersedes D3059 in part: the inverse of a removal of ids that the
branch holds out revives none of them; D3059's inverse of every other delete, which revives it, stands. The unit is
still consumed: the undo step is made, with an empty or smaller payload. Code: `undo.rs` (`inverse`, `held_out`),
`replicated.rs` (`reversal`), `replicated/branches.rs` (`meeting`). Tests: `tests/undo/work.rs`,
`a_removal_held_out_of_the_branch_does_not_refuse_an_undo` and
`redoing_a_removal_held_out_of_the_branch_does_not_remove_what_it_crossed`. Agreed with the owner on 2026-12-17 (Taiga
#1023).
