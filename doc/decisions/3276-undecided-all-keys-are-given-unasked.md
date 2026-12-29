---
id: D3276
title: "Keys are given unasked, and who is not confirmed yet writes with an epoch that only lacks somebody"
status: undecided
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: step 4, part 1 (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3276 · Keys are given unasked, and who is not confirmed yet writes with an epoch that only lacks somebody

**Nobody asks for keys.** Instead, the device of a confirmed owner or editor looks at every epoch whose keys it has. If somebody who counts today can't
open one:

- *Nobody who is out can have its keys:* it seals them for those who lack them and says so (`EpochShared`).
- *Somebody who is out can:* it begins a new epoch that follows all it has. Whoever gets that one can open the others.

It does so also when it already has a good epoch to write with.

**An epoch that doesn't open one it says to follow** follows it no more, for every device that has its keys and its line. So whoever lacks the older one gets it like any other. Nobody without the keys of any epoch
begins one, once the document has some.

**Who came in and isn't confirmed yet** may write with an epoch that only *lacks* somebody. Whoever is lacking gets the keys later, and nobody reads it who shouldn't.
They still begin and share none. If somebody who is out can have the keys of every epoch they know, they can't type until an owner's or editor's claudia is
online, and the window says why.

**Notes.** *Example.* Ana's laptop gives Ben a new code, and Carol writes with the epoch begun for that. Ana's desktop, not knowing, confirms Dave with another
epoch. Once the two meet, the next device of somebody who may give keys begins a third, and everybody reads everything. Without this rule Dave would never get the first, and his text would stop at
Carol's words. *Why not ask:* whoever lacks keys can't read the record that says which they are, and a locked device can't answer. *Rejected:* that what somebody
unconfirmed writes "stays on their device" (D3264). A step sealed for the wrong epoch can't be sealed again without changing all that
follow it. Changes in part: D3260 and D3264, step 3 and "Whoever came in and isn't confirmed yet". Second opinion on the design: Fable. Design agreed with the owner on 2026-12-29.
