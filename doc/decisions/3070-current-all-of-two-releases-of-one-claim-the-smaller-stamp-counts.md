---
id: D3070
title: "Of two releases of one claim, the one with the smaller (Lamport, device) counts"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P11, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3070 · Of two releases of one claim, the one with the smaller (Lamport, device) counts

A claim may be released twice at once: by its claimant and an owner, or by two devices of its author. The release with
the smaller (Lamport timestamp, device) counts, on every replica, for pending steps and for pruning. Pruning forgets
every release of the claim; one that comes after its claim was pruned is counted and not kept, as is a release that a
plain-file prune cut short leaves without its claim.

**Notes.** Proposal P11 of `e18-1-locks.md`, found in review: keeping the first release to arrive made pending steps
count at different timestamps on different replicas. *Fable:* agreed; safe with pruning, as a replica holding only the
later release judges more pending and so prunes later. Code: `locks.rs` (`release_of`). Agreed with the owner on
2026-12-17 (Taiga #1023).
