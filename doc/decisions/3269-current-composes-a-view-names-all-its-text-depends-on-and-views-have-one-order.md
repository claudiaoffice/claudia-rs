---
id: D3269
title: "A view names steps, lock entries and people records, and any two views have one order"
status: current
applies-to: composes
date: 2026-12-28
round: "E18.9 Only the people I choose can read my document: step 3, track B (Taiga #1230)"
supersedes: []
superseded-by: []
---

# D3269 · A view names steps, lock entries and people records, and any two views have one order

D3198 says that a view names the version vector it was made from. The same steps can give two texts: a claim hides steps (D3032), and
a people record says whose steps count (D3197). So a view names **three things**: how far its device had the steps, how far the claims and
releases, and which people records it knew. Devices that know the same three have the same text, and only then may one say that
another's view is false.

**Which of two views counts:** the one that knew more people records; then the one with the larger sum of counters, of steps and lock
entries; then the one with the lower id. One that covers another always wins by this, so D3198's first rule needs no check of its own.

**What is in it** (`ComposeView`): the visible characters of the body on main, with their ids, and the three things. No names, no history,
nothing deleted. When no paragraph break is visible, the one paragraph has no id, as the document would name it by a deleted break (D3073).
The bytes are a version and the encoding of D3052. Reading refuses characters named twice or not among the steps.

**Notes.** *Example.* Dora's device has Ben's steps up to 30 and makes a view. Ana removes Ben, knowing only step 9, and makes one. By D3198
Dora's covers Ana's, and Carla would go on reading what Ben wrote after the cut-off, until Dora is online again. *What still shows:* ids
are missing where something was deleted, so one can see that there was something and about how much, but not what. The version vector can
name the counter of a deleted character, if that was the last thing its opening made. *Rejected:* "the one that knew all the people
records of the other, and more, wins, else the sum", as three views could then each win over the next in a circle. *Left for #1230:* a view
that names steps nobody made wins over honest ones until its maker is removed. The rule can't mend that. An honest device needs a
way to say that this view is false. Supersedes D3198 in part. Second opinion: Fable. Agreed with the owner on
2026-12-28.
