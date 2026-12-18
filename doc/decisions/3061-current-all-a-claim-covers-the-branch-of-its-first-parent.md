---
id: D3061
title: "A claim covers the branch of its first parent; a branch not started yet takes no claim"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P2, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3061 · A claim covers the branch of its first parent; a branch not started yet takes no claim

A claim names no branch. It covers one branch: that of its first parent, derived as a step's (`branch_of`); every head
of a started branch is a step of it, so all parents of an honest claim agree. `Replica::claim` refuses with
`MakeError::NoDocument` before the creating step is here (D3055), and with `MakeError::Unstarted` on a branch not
started yet, or on a started branch none of whose own steps is applied (all refused), whose heads would be main's and so
make the claim cover main. A lock session on a branch restored from a checkpoint and not started yet (`Branch::From`)
claims nothing: nobody else can be on it, and its result starts the branch. Nor does a session on the offline branch,
started or not, when the host says the device is apart (D3120): nobody else can be on that branch until the devices
meet. The kernel refuses that on main. A session on a branch named by an id that has no heads here is refused with
`MakeError::Unstarted`, as its result would come after nothing. A release is never refused for its branch: it is made
after the heads of the branch its claim covers.

**Notes.** Proposal P2 of `e18-1-locks.md`. Agreed with the owner on Taiga #1014 that a claim cannot name its branch and
covers one branch only. *Fable:* agreed; "covers every branch that holds its parents" was rejected, as it would cover
branches merged or restored later. The refusal of a claim on a branch whose steps were all refused was found in review
(Fable: check it in `claim`, never refuse a release). `MakeError::NoDocument` and the wider `Unstarted` came with the
creating step (#1021, D3055). Code: `locks.rs` (`branch_of`), `replica/locking.rs`, `replica/sessions.rs`. Agreed with
the owner on 2026-12-17 (Taiga #1023). Amended 2026-12-18 with the owner's agreement (Taiga #1050).
