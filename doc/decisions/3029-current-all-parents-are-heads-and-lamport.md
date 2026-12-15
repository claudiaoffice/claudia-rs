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

**Notes.** P2P design, decision 6. Hashes over ciphertext come with the Merkle roots of the cryptography paper (decision 19), not through the parents. Grilling of #1008, Q11.
