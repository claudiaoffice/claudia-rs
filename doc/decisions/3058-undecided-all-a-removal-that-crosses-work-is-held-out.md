---
id: D3058
title: "A removal is a delete of ids; one that crosses work is held out of the branch"
status: undecided
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: branches, offline work, restores, crossed removals (#1013)"
supersedes: []
superseded-by: []
---

# D3058 · A removal is a delete of ids; one that crosses work is held out of the branch

Deleting ids from an id list, such as rows, is a primitive of its own, `DeleteIds`, apart from deleting characters,
`Delete`, as inserting is. A step's footprint (D3030) is a function of its primitives alone: it **writes** the thing of
every container key it changes, **needs** every id it sets as a value, and **removes** the ids of its `DeleteIds`.
Deleting characters removes nothing (D3034), and an insert anchored on a deleted id needs nothing: it stays visible.

A removal R crosses a step T when both are in a branch and applied (not refused), neither had seen the other by their
parents (D3056), and R removes a thing T writes or needs and does not remove itself. Every replica computes it alike,
on each branch over the steps it holds, so it is a function of those steps; T counts whether or not its own removals
are held out, so once crossed, always crossed. On that branch R's `DeleteIds` are held out; the rest of R applies,
and later steps that saw R stay where they were made. The branch after R, from R's last dot (`Branch::after`), holds R's
past and R, whole: no work R had not seen can enter it, so R is crossed there by nothing. The
crossings of a branch, each removal with the steps it crossed, are state, as a register's losers are (D3048): the
authors of both are to be told. A removal's branch is merged by repeating the removal after the work it crossed, in
the merge's step (P2P design, decision 14: a removal is easy to repeat).

**Notes.** Holding out the whole of R would drop the inserts of later steps anchored on what R inserted, since an
insert after an id that is not here is passed over. A crossing stays listed after a repeated removal; when it stops
being listed is the domain's to say, with the offer of branches (M9). The index from things to the steps that use
and remove them makes finding a crossing cost the steps on that thing, not the history; a removal's range is scanned
from its first id, and a dishonest peer's huge range is M2's limits, as with `InsertIds`. The removal's branch is not
the one named by R's id: when R starts a branch, that is the branch R is held out of once main is merged into it
(review of #1013). Second opinion (Fable) agreed with the split and the per-branch rule, found that the past must be
the parents' (D3056), and agreed with the branch after R.
