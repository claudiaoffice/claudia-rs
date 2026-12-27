---
id: D3193
title: "A document has four parts, whose keys come in epochs"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3193 · A document has four parts, whose keys come in epochs

The parts are: **people** (users, names, roles, public keys, devices), **steps** (the text and its history), **chat**,
and the **view** (the text as it is now). Owners and editors have the keys of all four, viewers those of people and
view.

The four keys together are an **epoch**. It is named by the id of the people record (D3197) that began it, never by a
number, and that record holds a hash of each key. A key that doesn't match its hash is dropped. The first epoch begins
with the document. An owner's device begins a new one when

- a user is removed or leaves, or an editor becomes a viewer,
- an invitation is confirmed, withdrawn or void (D3195),
- a password change is confirmed, or the recovery key is made anew (D3194).

Nothing already sealed is sealed again, and a new user gets the keys of every epoch their role may read.

Each user, each open invitation and the recovery key has the epochs' keys in key records of its own: sealed with a
secret from its key slot where the writer has it, and otherwise with HPKE to its public key.

A holder is a set of keys: a user's current ones, an open invitation's or the recovery key's. A writer seals with an
epoch whose holders all still count and that no other such epoch is known to follow (its people record comes after the
other's). Of several, the one with the lowest id is used. An owner's device begins a new one only when there is none.
While there is none, new steps stay on the writer's device. A password change that isn't confirmed yet stops no one from
writing.

**Notes.** A step holds both text and history, so "content" and "history" can't have separate keys, as the paper
(decision 14) has it; the view takes the place of the content for viewers. Two devices could both begin "epoch 5", hence
no numbers. HPKE is used only where nothing else works, since it is what a quantum computer could open later. It doesn't
prove who sealed: without the hash, a removed Ben could send Carol a junk key, and what she then writes nobody could
open (Fable). Without a new epoch at a confirmation, whoever has the code and an old copy could go on reading (Fable).
Agreed with the owner on 2026-12-26.

Superseded in part, 2026-12-27, by D3260: an epoch is usable when its holders are exactly those who count today, not
when all of them still count; and when none is, the writer's own device begins one, so new steps no longer wait on it. The
rest stands.
