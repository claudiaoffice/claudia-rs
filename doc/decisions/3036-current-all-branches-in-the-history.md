---
id: D3036
title: "Branches in the history; crossed removals computed"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3036 · Branches in the history; crossed removals computed

A branch's id is the `Dot` of its first step; its name for people is derived ("Ben's offline work, 3 Dec"). Its content is everything its heads have seen. Main is the branch the author of the document's first step started. Each person has an active branch per replica, and switching makes no step. A merge is one step whose parents include heads of both branches, and it waits for locks on what it touches (P2P design, decision 21). A branch left behind stays. A removal whose footprint meets a concurrent write or need (D3030) is computed by every replica alike: held out of main and put on a branch whose id comes from the removal's `Dot`. Nobody authors that branch, and both authors are told.

**Notes.** In Python branches were document-wide and named `restore-N` by counting, which collides between peers. P2P design, decisions 13, 14, 20 and 21. Grilling of #1008, Q21 and Q22. Amended 2026-12-17 with the owner, wording only: "the document's creator" became "the author of the document's first step", since the glossary avoids "creator" (E18.1, Taiga #1083).
