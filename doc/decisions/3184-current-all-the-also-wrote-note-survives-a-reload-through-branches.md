---
id: D3184
title: "The also-wrote note survives a reload through branches, and says kind main for work on main"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Offline and back, for the first P2P cut (Taiga #1063)"
supersedes: []
superseded-by: []
---

# D3184 · The also-wrote note survives a reload through branches, and says kind main for work on main

A window asks `branches` after each welcome. The device answers main, `main`, active unless the author works on a branch
of their own; that branch, labelled with the author's name, active; then each branch another device wrote while apart, as
the place keeps it (D3183), labelled with their name or "another device", not active. The window notes each listed branch
that is not active and not its own `main`, of kind offline or main, once by id, as it notes `offline_branch`.

When the other device wrote on main, which this device's author is not on, the note's branch is of kind main, by main's
own id (the creating step's dot), so that it is never taken for the window's `main`; otherwise it is of kind offline. Where
it forked and its last step stay null, as D3130 has them.

**Notes.** The owner's answers of 2026-12-20 in the project thread of Taiga #1063, to #1048's comment (the note is lost at
a reload, as a fresh welcome does not carry it) and #1053's (D3130 covered only an offline branch; skeleton §2.6, last
row). Rejected: the welcome carrying the others' branches (a protocol minor version for what `branches` gives); kind
offline always (the id is main's while the kind says offline, which misleads #1066). `branches` was already in protocol
4's table; no schema changes. Taiga #1063.
