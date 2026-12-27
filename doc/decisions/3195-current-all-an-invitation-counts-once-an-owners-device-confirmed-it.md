---
id: D3195
title: "An invitation counts once an owner's device has confirmed who accepted it"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3195 · An invitation counts once an owner's device has confirmed who accepted it

Ana's device makes a people record with Ben's name, his role and public keys made for this invitation. Ben's name and
the one-time code (8 letters and digits, 40 random bits) open a slot that holds the invitation's keys.

Ben's device makes his own keys and slot, and a record "accepted", signed with the invitation's key, that names his
public keys. He can read and write at once. An owner's device that sees the record **confirms** it: its record names
this one acceptance, deletes the invitation's slot and begins a new epoch. Other devices apply Ben's steps from then on.

- **An owner's device that has seen two acceptances before confirming one** makes a record that the invitation is void.
  Neither counts, and Ana is told that the code was used twice.
- **Once one is confirmed**, every other acceptance is refused, whenever it comes and whatever it names, and Ana is told.
- **Two owner's devices that confirm different acceptances** make the invitation void. A void record also beats a
  confirmation that didn't know of it.
- **A new code** withdraws the invitation before it and begins a new epoch. The most recent code always counts: it also beats a
  confirmation of the older one that didn't know of it. Whoever came in with the older code is out again and can copy their text.
- **A new epoch** is sealed for open invitations too.

**Notes.** "The first one counts" can't be told apart on devices that haven't met, and "the lower id counts" could be
forced by whoever caught the code (Fable). Only owners' devices decide: otherwise someone who finds the old code a year
later could take a confirmed Ben and all his work out again (Fable). An old copy of the file keeps the old slot: with it
and the code, everything written until the confirmation can be read. Trying all codes would take one strong graphics
card a hundred years or more (Fable's estimate, not measured). Agreed with the owner on 2026-12-26.

Amended 2026-12-27 with the owner's agreement (Taiga #1204): what counts when a new code on one of Ana's devices crosses the
confirmation of the older one on another. The owner: "always the most recent one counts".
