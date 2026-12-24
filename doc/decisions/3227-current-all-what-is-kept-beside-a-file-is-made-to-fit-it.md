---
id: D3227
title: "What this device keeps beside a document's file is made to fit the file as it opens"
status: current
applies-to: all
date: 2026-12-23
round: "E18.13 A document is a single file on a device (Taiga #1205, #1210)"
supersedes: []
superseded-by: []
---

# D3227 · What this device keeps beside a document's file is made to fit the file as it opens

A person can put yesterday's backup back, so what is kept beside the file can be newer than the file. `file.toml` gains
`last_step`, the last step in the file, written at each opening and closing, also when the file was changed meanwhile. As the
document opens, before crash recovery (D3095):

- **The file went back in time** when it lacks `last_step`. Unfinished typing is then removed: it was typed after the backup was
  made.
- **Unfinished typing** whose claim is not in the file, or that names what the file lacks, is removed too, whatever `last_step`
  says. Typing in a format this version does not read stays (D3095).
- **The replica id** is drawn anew when the file went back, and after every opening that was not closed cleanly, as `last_step`
  may then be older than the file was: the old id vouched for steps the file may no longer have.
- **The author's place** that names a branch the file does not know becomes main, not apart, `has_met`. Notes of others' branches
  the file does not know go.
- **Claims of this device's author made in another opening**, with no release, are released as the document opens, and
  whenever such a claim comes from another device. No opening types in them any more.

**Notes.** Amends D3095, where typing that names what its branch lacks stayed saved: it would never fit. The author id is this
device's alone in a document (D3082) and one opening runs at a time, so an earlier opening's claim is always dead; of two
releases of a claim every device counts the same one (D3070). *Limit:* a file replaced by another device's copy that has
`last_step` but lacks another step this device had is not noticed while claudia does not run; matters before locks are pruned
between devices (`doc/open-points.md`). Follows `doc/notes/e18-13-architecture.md`, agreed by the owner on 2026-12-23.

Amended by D3228 (Taiga #1211, 2026-12-24): `file.toml` keeps `last_lock`, the last lock entry, beside `last_step`.
