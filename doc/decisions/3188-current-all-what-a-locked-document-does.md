---
id: D3188
title: "A locked document stores and passes on what comes, and judges it when it is unlocked"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3188 · A locked document stores and passes on what comes, and judges it when it is unlocked

While a document is locked, its device stores and passes on opening records, steps, lock entries, people records, views
and slots, without reading them. It checks only the signature of the opening (D3196). Its *have* (D3162) counts what it
stores. Users, roles, order, merging and crash recovery wait for the unlock.

What a device keeps outside the file (D3220) is sealed too: the unfinished typing and the author's name, with a key
derived from the user's own slot. The access key (D3187) stays readable there, since a locked document needs it.

A document is unlocked once for each claudia program and stays so until the program ends or someone chooses "Lock". Its
keys are then wiped from memory. "Lock" closes the document in all windows of the device; unfinished typing is finished
first.

The cover is in the clear, and anyone can change it in a copy. The sealed people part holds it too, and once unlocked,
that one counts.

**Notes.** Amends D3095: recovery runs at the unlock, not as the document opens, so a crashed device's lock lasts until
then, or until it lapses (D3028). A relay needs the same ability later. "Lock" ends the opening, as its key is wiped
too; undo starts anew (D3074). Agreed with the owner on 2026-12-26.
