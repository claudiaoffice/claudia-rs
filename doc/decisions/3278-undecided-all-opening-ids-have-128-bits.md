---
id: D3278
title: "An opening's id has 128 bits, and so a document's id has 32 digits before the `-`"
status: undecided
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: step 4, part 2 (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3278 · An opening's id has 128 bits, and so a document's id has 32 digits before the `-`

An opening's id becomes the first half of its public key's hash (D3196). With 64 bits, somebody with much computing power could look for a key
that has another opening's id. So it has 128 everywhere, before it is made from a key. Until then the host draws it (D3074).

| Where | How it is written |
| --- | --- |
| A document's id, its address and its folder | 32 lowercase hexadecimal digits, `-`, and the counter: `3f9a0c1d2e4b5a6978b0c1d2e3f40516-1` |
| The document's file, the program's own files, what a window is sent | The same 32 digits |
| Inside a step, and between devices | 16 bytes |

**What is made before doesn't open.** The document's file is format 4, and claudia says of one in format 3 that an older version made it. The protocol
between devices is 1.1. In both, parts 3 and 4 change more, and they are merged together with this part, so people see one new format and one new
protocol. The formats of a step, a saved session, a people record and a view count one up as well.

**Places stay.** `places.toml` names the documents two devices share. Those with the shorter ids are passed over as it is read. Otherwise claudia
wouldn't start after the update.

**A user's id keeps its 64 bits** and 16 digits. It is the start of a hash too, but the people records say which key belongs to it, and whoever comes second with one that is
taken doesn't count (D3205).

**Notes.** *Example.* The address of "Thesis" gets 16 characters longer. Nobody types it: people open a document by its name. *Size:* each id inside a step
takes 16 bytes where it mostly took 10. *Rejected:* base32 for a shorter address, for the reasons in D3110: the id is searched for in files and logs, where it is written the same
way. Changes in part: D3074, D3087, D3110, D3272. Design agreed with the owner on 2026-12-29 (`doc/notes/e18-9-sealed-file.md`).
