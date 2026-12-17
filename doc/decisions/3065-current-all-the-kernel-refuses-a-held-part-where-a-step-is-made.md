---
id: D3065
title: "The kernel refuses a held part where a step is made"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P6, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3065 · The kernel refuses a held part where a step is made

`make`, `make_on`, `merge`, `undo`, `redo`, `claim` and `begin_session` check the claims this replica knows on the
branch before anything is made: another claimant's, not lost, not released, made no longer ago than the longest session
time (D3069) before the attempt's time. One held id refuses the whole step; a merge is checked with what it brings in,
against claims on its target only. The attempt's time, its author's clock, is "now" for expiry: a claim older than that
stops blocking here, and steps made then are pending everywhere until a release (decision 25.4). A lock session's result
is not checked (D3068). The errors say why nothing was made: `MakeError::Held` names the claim that holds a part;
`MakeError::NoDocument` before the creating step is here, and `MakeError::HasDocument` when `create` meets a document
already here, delivered or waiting (D3055); `MakeError::Unstarted` when the branch has no heads here, so the step would
come after nothing, or a claim would cover another branch (D3061); `MakeError::NotHeld` for a release of a claim not
here or released already; `MakeError::Store` when the store fails. An undo or a redo returns `UndoError::Held` when
someone else holds a part its unit touches: it waits, and nothing beneath it is undone (D3071); its other errors are
`Nothing`, `Refused` and `Store`.

**Notes.** Proposal P6 of `e18-1-locks.md`. *Why:* every step goes through `make_after`, the seam #1012 and #1013 left,
so the domain cannot forget the check. `NoDocument`, `HasDocument` and the wider `Unstarted` came with the creating step
(#1021, D3055); an undo maps them and `NotHeld` to `UndoError::Nothing`, as a branch with no heads or a replica without
a document has nothing to reverse. Code: `replicated.rs` (`check_free`), `locks/rule.rs` (`refusing`), `replica.rs`,
`replica/errors.rs`, `replica/locking.rs`, `replica/sessions.rs`. Agreed with the owner on 2026-12-17 (Taiga #1023).
