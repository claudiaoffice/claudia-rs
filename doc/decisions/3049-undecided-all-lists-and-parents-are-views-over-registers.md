---
id: D3049
title: "Lists and parents are views over registers; a loop is broken at the parent set last"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: registers, position keys, parents, row and column ids (#1011)"
supersedes: []
superseded-by: []
---

# D3049 · Lists and parents are views over registers; a loop is broken at the parent set last

A thing's place in an ordered list is a register of the thing holding a position key, and its parent (an object's
holder, a style's parent) a register of the thing holding the parent's id. The kernel keeps no list or tree of its own;
`Registers` reads them: `ordered(property)` gives the things whose register `property` holds a position key, by key
and then dot; `children(holder, parent, position)` those of them whose parent is `holder`; and `parent(thing,
property)` reads a parent with loops broken. Every thing has one parent register, so a chain of parents ends or runs
into one loop. On a loop, the thing whose parent was set last (by the stamp of the winning set, then by the thing's
dot, since one step can close a loop) reads as having none; a thing that only leads into a loop keeps its parent. So
following parents always ends, the same on every replica. A parent naming a thing never seen is read as it is.

**Notes.** This narrows D3022, which lists "set a position key" and "set a parent" as primitives of their own: both
are a set of a register whose value is a position key or an id. Two storage kinds (sequences and registers) keep
applying and convergence small, and a concurrent reparent and reorder of one thing cannot leave it at a place in a
list it is not in. The list view scans the registers of one property; an index per holder comes when a measurement
asks for it. The loop is repaired when read (D3023); #1013 makes it a branch. Second opinion (Fable) agreed.
