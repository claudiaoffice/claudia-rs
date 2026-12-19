---
id: D3078
title: "The kernel drops waiting steps and lock entries by id, and never makes a step or lock entry over a limit"
status: current
applies-to: all
date: 2026-12-19
round: "E18.1 Limits on what other devices send, for the first P2P cut (Taiga #1028)"
supersedes: []
superseded-by: []
---

# D3078 · The kernel drops waiting steps and lock entries by id, and never makes a step or lock entry over a limit

**Dropping.** `Replica::is_waiting(id)` says whether a step waits in the causal buffer and `Replica::drop_waiting(ids)`
drops those named that wait, returning how many; `is_lock_waiting` and `drop_waiting_locks` do the same for the lock
stream's buffer. The kernel keeps no record of who brought what and no count of bytes: the document host keeps those
(D3166). `Replica::history().buffered()` and `Replica::locks_buffered()` give the counts.

**The limits.** `SEALED_LIMIT` (4 MiB) and `PARENTS_LIMIT` (1,024) of D3163 are constants of `claudia_core::storage`,
stated there once; the wire's `SEALED_LIMIT` is the kernel's. `OverLimit::{Bytes(n), Parents(n)}` names the limit
broken and by how much, with `OverLimit::check_bytes` and `check_parents`.

**Where a step is made.** A step's parents are checked when it is built, its bytes once it is sealed, before it is
stored; a lock entry's both before it is stored. One over a limit is not made: `MakeError::Limit`, `UndoError::Limit`,
`EndError::Limit` (the session is not ended and stays saved, its result with it) and `RecoverError::Limit`. The
opening's next step or entry takes its counter. A lock entry refused has taken a tick of the clock; a timestamp never
used leaves no gap anyone counts.

**Where a step is received.** The document host checks the parents after unsealing (D3163's table) with
`OverLimit::check_parents`; unsealing itself does not, so that a replica opening its own store is not refused for a
limit that may move.

**Notes.** Proposed by Taiga #1028, not yet agreed by the owner. Second opinion (Fable): agreed with the constants in
one place and one error variant reused in the four errors; preferred the check on the receiving path to a check inside
`unseal`, as `unseal` also runs when a replica opens its store, and D3163 expects the numbers to move, so a stored step
over a lowered limit would make a document unopenable. The cheapest to reverse: one helper, two call sites.

What a person sees in the cut: the window's edit is refused with an error. Taiga #1044's build answers any
`MakeError` it does not name with protocol 4's `not_found`, so this one too until Taiga #1053 gives it a shape of its
own that says why. A lock session whose result is over a limit cannot end
and blocks typing in its document until then: refusing such typing before the session takes it is the domain's,
Taiga #1137.

Agreed by the owner on 2026-12-19, as written (decisions review).
