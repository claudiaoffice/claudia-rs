---
id: D3066
title: "A released claim is pruned when every member acknowledged it; the store keeps a floor"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P7, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3066 · A released claim is pruned when every member acknowledged it; the store keeps a floor

Each member device sends its acknowledgement (`Acknowledged`): its step and lock version vectors, taken at once. A claim
and all its releases are pruned only if every member has the release, this replica has every step and lock entry any
member acknowledged, the claim made no step pending (such a claim is kept for good) and it beats no claim kept. The
store keeps a floor (`LockFloor`: the lock version vector and the greatest timestamp), written before the entries are
deleted, so that a pruned entry is never taken in again, no id is used twice, and no step is stamped at or before a
pruned release, also after opening again. A release that comes after its claim was pruned is counted and not kept.

**Notes.** Proposal P7 of `e18-1-locks.md` (D3032). *Fable:* found the three counter-examples these conditions answer: a
pruned winner reviving a loser; a pruned pair coming back; a step stamped at or before a pruned release after reopening.
The condition that this replica has every entry a member has was found in review: else a claim it beats may still come,
holding here and losing elsewhere. Joining from a pruned peer is left to sync (#1029). Code: `locks/pruning.rs`,
`locks.rs`, `replica/locking.rs`. Agreed with the owner on 2026-12-17 (Taiga #1023).
