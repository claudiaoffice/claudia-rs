---
id: D3030
title: "One footprint per operation is the kernel's conflict vocabulary"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3030 · One footprint per operation is the kernel's conflict vocabulary

The kernel computes, for every operation, the ids it **writes** and the ids it **needs** to exist. That one footprint answers four questions: does an undo conflict with someone else's step; is a step pending behind a lock (its writes meet the held ids); did a removal cross someone's work (it meets a concurrent write or need); do two locks overlap.

**Notes.** Python had two systems: regions for locks and proposals, footprints for undo (D2261). D2261's footprints worked: they replaced about 70 pairwise lists, of which an audit found about 30 incomplete. With primitives (D3022) the kernel can compute footprints itself. Grilling of #1008, Q12.
