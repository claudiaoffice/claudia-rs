---
id: D3055
title: "A step names its branch; main is named by the creating step"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: the creating step (#1021); first version with branches (#1013)"
supersedes: []
superseded-by: []
---

# D3055 · A step names its branch; main is named by the creating step

Every step carries `branch`, the id of the first step of the branch it was made on (D3036). Main is the branch the
document's creating step started: "New document" on one device makes the creating step, after nothing, whose `branch`
is its own id; that id names main on every replica, and in the kernel the document. Every other replica starts empty
and receives the creating step first; a step after nothing is delivered only as the creating step of an empty history,
and every other step comes after it. A replica makes no step that would come after nothing: none before the creating
step is here, and none on a branch that has no heads there. A step that starts any other branch names its own id too,
its parents saying where the branch starts. A merge needs no field of its own: it is one step on the branch merged
into, whose parents include the heads of the branch merged. A step may name any id as its branch; nothing checks that
the id started one, so whether a step is valid never depends on state computed from others (a crossed removal's branch
is computed, D3058). `branch` is part of step format 1, which is amended rather than followed by a format 2: it is
unreleased and nothing was stored in it (CHANGELOG).

**Notes.** Agreed with the owner on 2026-12-16 (Taiga #1021). The first version (#1013) deviated from D3036: M1 had no
step that creates a document and several devices started from empty, so main was named by none. The creating step
gives a document a stable name for syncing, invitations and its store, and a place for the first rights of the author
of the creating step (M9). What it holds is the domain's, as every step's primitives are (D3046): for a compose, the
first paragraph break (D3045). The creating step is told by its form, no parents and its own id as branch; a second
one, another document's, waits and never mixes in. Still open: a creating step from a dishonest peer that reaches an
empty replica before the real one names main there; the sync handshake naming the document, and #1030, close that. A
creating step the rights check refuses leaves main with no heads, so nothing can be made on it; M9 lets its author make
it. A merge cannot be told by its parents alone: a step made after a removal, before anyone knew it crossed someone's
work, names the removal as a parent just as a merge of the removal's branch would. Second opinion (Fable) on both
versions; on this one it preferred making the creating step on an empty replica to new constructors, the domain's
primitives to a break the kernel inserts, and a typed error of its own for a replica without a document.
