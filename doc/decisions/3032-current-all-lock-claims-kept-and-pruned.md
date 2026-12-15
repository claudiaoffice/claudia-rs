---
id: D3032
title: "Lock claims are kept in a stream of their own and pruned"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3032 · Lock claims are kept in a stream of their own and pruned

Lock claims and releases are stored durably in each replica, in a stream of their own beside the history, signed and causally ordered, and never counted as content. A claim and its release are pruned once every member device has acknowledged a version that contains the release, unless they made some step pending; those stay for good.

**Notes.** A pending step counts as made after the release, ordered by the release's Lamport timestamp (P2P design, decision 25). For a register that decides the winning value, so a replica that joins later and replays the history must still know the claim and the release. D17 (locks are never stored in the log) holds: the stream is not the history. Rejected: keeping every claim forever (thousands over a document's life), and writing each pending step's effective order into the history (replicas could write different ones). Grilling of #1008, Q14 and Q14b.
