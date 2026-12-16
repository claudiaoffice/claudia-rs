---
id: D3055
title: "A step names its branch; main is named by none"
status: undecided
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: branches, offline work, restores, crossed removals (#1013)"
supersedes: []
superseded-by: []
---

# D3055 · A step names its branch; main is named by none

Every step carries `branch`, the branch it was made on (D3036): none for main, and otherwise the id of the branch's
first step, which is the step's own id when it starts a branch (its parents then say where the branch starts). A
merge needs no field of its own: it is one step on the branch merged into, whose parents include the heads of the
branch merged. A step may name any id as its branch; nothing checks that the id started one, so whether a step is
valid never depends on state computed from others (a crossed removal's branch is computed, D3058). The field is part
of step format 1, which is amended rather than followed by a format 2: it is unreleased and nothing was stored in it
(CHANGELOG).

**Notes.** Deviates from D3036, "main is the branch the document's creator started": M1 has no step that creates a
document, and several devices start from empty, so main has no first step to be named by. When the domain brings the
creating step, main can be named by it with no change to other branches. A merge cannot be told by its parents
alone: a step made after a removal, before anyone knew it crossed someone's work, names the removal as a parent just
as a merge of the removal's branch would. Second opinion (Fable) agreed; it suggested amending format 1.
