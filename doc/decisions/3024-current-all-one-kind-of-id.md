---
id: D3024
title: "One kind of id: a device id and a counter"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3024 · One kind of id: a device id and a counter

Every id in a document is a `Dot`, a device id plus a counter: the id of the operation that made the thing. That holds for characters, paragraph breaks, objects, rows and columns, styles, lists, schemes, branches, checkpoints and chat messages. The device id is a random 64-bit number, made per device **and** document. The randomness is passed into the kernel, which makes none of its own. No slugs, no `max+1`, no random ids checked against those in use; names and "B7" are only how things are shown (D3007).

**Notes.** The Python core made ids in at least eight ways, all assuming one numbering authority, and CODE-56 was an id given out twice. A device id per document keeps a device from being followed from one document to the next. P2P design, decision 5. Grilling of #1008, Q5. Amended 2026-12-16 with the owner, wording only: "paragraph markers" became "paragraph breaks" (Taiga #1022).

Superseded in part, 2026-12-17, by D3074: gone is "made per device **and** document"; the id is drawn anew every time
a replica is opened and never used again, and is called the opening id (`OpeningId`). What stands: one kind of id, a
random 64-bit number and a counter, its randomness passed in, and that a device cannot be followed from one document to
the next.

Superseded in part, 2026-12-23, by D3200: gone is that a device cannot be followed from one document to the next; it
has one device id, in the sealed part of each document, which the document's users can read. What stands: one kind of
id, a random 64-bit number and a counter, its randomness passed in, and that the ids in dots give nothing to follow.
