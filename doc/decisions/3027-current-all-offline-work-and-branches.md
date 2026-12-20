---
id: D3027
title: "Offline work becomes a branch only if others went on"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3027 · Offline work becomes a branch only if others went on

Work done on a device with no peer connection becomes a branch only if others made steps it had not seen meanwhile; otherwise it is merged into main, since there is nothing to decide. The kernel provides branch and merge. Whether a branch is offered to people or merged by itself is a policy above the kernel; until the offer exists in the window, the slice merges by itself, as a stand-in.

**Notes.** Clarifies P2P design, decision 13 ("all offline work arrives as a branch") in the glossary's reading of a branch ("if they went on as well meanwhile"). Decision 13 stays the goal; the offer needs mock-ups first (P2P design, "Open work"). Grilling of #1008, Q8 and Q20. Amended 2026-12-17 with the owner, wording only: "joins main" became "stays on main", since the glossary avoids "join", and its merge is taking the steps of one branch into another on purpose, which does not happen here (E18.1, Taiga #1083). "Stays on main as it is" became "is merged into main", since the kernel brings that work into main with one merge step (kernel handbook, chapter 5), the meaning unchanged. Amended 2026-12-18, wording only, with the owner's agreement (Taiga #1050).

Superseded in part, 2026-12-20, by D3180 (the owner's answer in #1099): gone is "until the offer exists in the window, the
slice merges by itself, as a stand-in"; when both wrote, offline work stays an unmerged branch. What stands: the rest.
