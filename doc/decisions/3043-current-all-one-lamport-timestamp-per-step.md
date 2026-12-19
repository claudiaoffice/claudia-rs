---
id: D3043
title: "One Lamport timestamp per step, not per dot"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: ids, steps and the causal buffer (#1009)"
supersedes: []
superseded-by: []
---

# D3043 · One Lamport timestamp per step, not per dot

A step has one Lamport timestamp, however many dots it uses: one more than the greatest timestamp its replica has
delivered. Steps are ordered by timestamp, then by device id (`Stamp`), an order every replica agrees on and in which
every step comes after its parents. Received timestamps are taken as they are, not checked.

**Notes.** The spike gave each character of a run a timestamp of its own (`lamport += size`), but read only the first
character's: step chunks are ordered as units (D3033). #1010 confirms this when it ports the spike's id list. A step
from a peer whose timestamp is not above its parents' breaks no replica's convergence, since every replica uses the same
value; checking it is M9's, with signatures. Amended 2026-12-18 with the owner, wording only: "chunks" became "step
chunks", since the text model has text chunks of its own (Taiga #1051).
