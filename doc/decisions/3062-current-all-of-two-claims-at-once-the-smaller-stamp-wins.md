---
id: D3062
title: "Of two claims at once, the smaller (Lamport, device) wins, unless it was released before the other was made"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P3, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3062 · Of two claims at once, the smaller (Lamport, device) wins, unless it was released before the other was made

Two claims on one branch that hold a common id are decided pairwise: a claim loses to one of another claimant that holds
an id it holds, stands before it by (Lamport timestamp, device), and was not released before it was made (its release,
if here, is not stamped before it). A claimant's own claims, of one author on one device, never beat each other. A claim
that lost holds nothing and may still beat another; its claimant's typing is pending behind the winner.

**Notes.** Proposal P3 of `e18-1-locks.md`: P2P design decision 24, made a function of the entries alone, so every
replica decides alike. The claimant exemption keeps a lock handed over to a new session before the old one's release
holding (Fable found it). Code: `locks/rule.rs` (`is_beaten`, `beats`). Agreed with the owner on 2026-12-17 (Taiga
#1023).
