---
id: D3029
title: "A step's parents are the heads its author had seen"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3029 · A step's parents are the heads its author had seen

A step names as its parents the ids of the steps at the frontier of what its author had seen (its heads), and carries a Lamport timestamp. Version vectors are computed when needed: for sync (what a peer is missing) and for checkpoints. They are not stored on every step.

**Notes.** P2P design, decision 6. Hashes over ciphertext come with the Merkle roots of the cryptography paper (decision 19), not through the parents. Grilling of #1008, Q11. Superseded in part, 2026-12-17, by D3057: a checkpoint is a set of heads, not a version vector, since the steps of a version vector may lie on several branches. What stands: parents are heads, every step carries a Lamport timestamp, and version vectors are computed for sync, not stored (E18.1, Taiga #1083).
