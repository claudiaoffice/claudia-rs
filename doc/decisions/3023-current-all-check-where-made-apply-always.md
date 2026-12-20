---
id: D3023
title: "Checking happens where a step is made; applying always succeeds"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3023 · Checking happens where a step is made; applying always succeeds

A command is **checked** only on the device where the step is made, against that replica's state: rights, locks, the domain's rules, and the wording of a refusal. A received step is **applied** by every replica, and applying never fails and gives the same result everywhere. Every rule that spans several values (a frame kept on its slide, at least two members in a group, no loop of style parents) says which of two it is: repaired the same way on every replica when read, or, where a repair would lose someone's work, a branch.

**Notes.** Python fused the two: `apply` changes the model or raises and must leave no trace, so `_refusal` copies the whole model to word one message. Between peers a step that one replica refuses and another applies would split them for good. A step refused by the rights check (D3038) is a third case: stored but never applied, the same on every replica. Grilling of #1008, Q4.

Amended 2026-12-19 with the owner's agreement (Taiga #1115, decisions review; the fix itself agreed 2026-12-18):
every id a step names is created by a step in its parents' past, or by the step itself.
