---
id: D3198
title: "Viewers get a view of the current text, made by an editor's device"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3198 · Viewers get a view of the current text, made by an editor's device

A **view** is the text as it is now, without anything deleted, without ids of deleted characters and without history. An
unlocked device of an owner or editor makes it, names the version vector it was made from, seals it with the view's key
and signs it. It makes one when the last is out of date and at least 10 seconds old, after a short random wait so that
not all devices do.

- A view that covers another replaces it, and the older one is deleted. Of two that don't cover each other, the one with
  the larger sum of counters counts, then the one with the lower id.
- A view counts only while its signer is an owner or a confirmed editor.
- An editor's device that finds a view naming steps that don't exist, or a text that differs from its own at the same
  version vector, makes a new one and tells its user.

A viewer's device holds people, view and slots, never steps.

**Notes.** The owner chose this on 2026-12-24: a viewer mustn't get what was deleted, and a step keeps deleted words for
good. The cost: with no owner or editor online and unlocked, viewers see nothing new. A dishonest editor can show
viewers a false text, also again and again, until they are removed; the viewer can't tell. An honest editor's device
notices and tells its user. Agreed with the owner on 2026-12-26.

Superseded in part, 2026-12-27, by D3261: a device whose user was an editor before keeps the steps it has. That a viewer
who was never an editor gets none stands.

Superseded in part, 2026-12-28, by D3269: a view also names the lock entries and people records its device knew, and which of two views
counts goes by the people records first, then the sum of counters, then the id.
