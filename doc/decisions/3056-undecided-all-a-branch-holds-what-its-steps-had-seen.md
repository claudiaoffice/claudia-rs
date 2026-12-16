---
id: D3056
title: "A branch holds what its steps had seen by their parents, kept up per branch in use"
status: undecided
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: branches, offline work, restores, crossed removals (#1013)"
supersedes: []
superseded-by: []
---

# D3056 · A branch holds what its steps had seen by their parents, kept up per branch in use

A branch holds the steps made on it and every step they had seen by their parents, transitively; a branch named by a
step that is not on it (a crossed removal) also holds that step and its past, and a branch not started yet, from
some heads (a checkpoint), holds what those heads had seen. Its content is what those steps make, in the order the
replica delivered them, with its crossed removals held out (D3058); its heads are the last dots of its steps that no
step of it names as a parent, and are the parents of the next step made on it. A device's previous step does not
count as seen: the device may have made it on another branch. Whether one step had seen another is a walk over
parents, which passes over steps stamped before the one looked for.

A replica keeps main's content up to date as steps come, and every other branch's from the first time it is read or
made on; a step joining a branch brings in, in the order delivered, every step it had seen that the branch did not
have yet, which is how a merge brings a branch in. A crossed removal found after it was applied makes the branch's
content again from its steps.

**Notes.** The version vector of a step's past, device chain included, would put a device's step on a branch in the
past of its next step on main, so a merge of that branch would hide work from a removal that had not seen it
(Fable's finding; tested). Rejected: a new device id per device and branch, which makes version vectors exact again,
because a replica would make steps under several ids and must find them again after opening; replaying a branch on
every read, linear in the history. Making the content again is linear in the branch, and happens only when a removal
is found to cross work after it was applied; tombstones that know which steps deleted them would avoid it and suit
undo's revival too (D3034), when a measurement asks. Second opinion (Fable) agreed, and asked for the convergence
check that a branch kept up step by step equals one made at once.
