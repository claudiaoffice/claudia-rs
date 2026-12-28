---
id: D3180
title: "Offline work stays an unmerged branch when both devices wrote while apart"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Offline and back, for the first P2P cut (Taiga #1063)"
supersedes: []
superseded-by: []
---

# D3180 · Offline work stays an unmerged branch when both devices wrote while apart

When two devices meet again and only one of them wrote while apart, its offline branch is merged into main, one merge
step, as D3027 says. When both wrote, nothing is merged by itself: each device stays on its own branch, its main as it
made it, and its windows are told that the other also wrote (protocol 4's `offline_branch`). The branch stays apart until
the person is offered it (Taiga #1066); merging in part is Taiga #1101. Both devices still hold the same steps; only the
branch each author works on differs.

**Notes.** The owner's answer in #1099 (2026-12-17), which replaces the stand-in of D3027 that merged by itself. Why:
the stand-in's merge of "Ana deletes a sentence while Ben, offline, types *hard* into it" leaves only "hard"; the owner
rejected that result (#1099, Q17). Kept apart, Ana's main stays as she made it, and Ben's work is kept and visible on his
branch. The whole offline merge waiting for a lock (Q18) no longer arises in the cut, since nothing is merged by itself
when both wrote. Supersedes D3027 in part: gone is "until the offer exists in the window, the slice merges by itself, as
a stand-in"; what stands is the rest. Taiga #1063.

Amended by D3228 (Taiga #1211, 2026-12-24): at its first meeting, a document that was never apart is told of the other's work too.

Amended by D3218 (Taiga #1246, 2026-12-28; undecided until the owner has read it): after the last place that has the document was removed, its author writes on main.
If the other side was not apart either when they meet again, both texts come together there, and whoever removed the place is told.
