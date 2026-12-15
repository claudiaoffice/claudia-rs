---
id: D3037
title: "The same property set twice at once: the later one wins"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3037 · The same property set twice at once: the later one wins

When two people set the same property at the same moment, online and without a lock, the value with the later Lamport timestamp (then the larger device id) wins on every replica, and the person whose value lost is told. No branch is made. Branches stay for removals, moves and merges of table boxes.

**Notes.** Narrows P2P design, decision 12: an overwritten value is not lost work, since it stays in the history and undo restores it. Most properties have no lock (the P2P design's table of properties). Grilling of #1008, Q23.
