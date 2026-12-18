---
id: D3033
title: "Concurrent inserts at one place keep the spike's order"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3033 · Concurrent inserts at one place keep the spike's order

Step chunks inserted at the same place by different devices are ordered by Lamport timestamp, then by device id, as in the spike and Articulated (RGA on runs, which the kernel calls step chunks). A property test checks that two step chunks inserted at one place never interleave letter by letter.

**Notes.** Fugue interleaves less when someone types backwards; lock sessions mostly prevent that case anyway. Grilling of #1008, Q16. Amended 2026-12-16 with the owner, wording only: "runs" became "chunks", since the glossary's run is a stretch of a paragraph by one author (Taiga #1022). Amended 2026-12-18 with the owner, wording only: "chunks" became "step chunks", since the text model has text chunks of its own (Taiga #1051).
