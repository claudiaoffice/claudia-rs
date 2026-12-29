---
id: D3090
title: "A document host puts its opening on the list of openings not closed cleanly before it opens the store"
status: current
applies-to: all
date: 2026-12-18
round: "E18.2 Server shell: the document host (#1043)"
supersedes: []
superseded-by: []
---

# D3090 · A document host puts its opening on the list of openings not closed cleanly before it opens the store

Every document host, as it starts, opens the document's folder (which draws a new opening id, D3074), puts that
opening on the list of openings not closed cleanly, on the disk, and only then opens the store and the replica. If the
store or the replica cannot be opened, the opening comes off the list again, as it made nothing. It comes off at a
clean close only: no write to the store failed in the opening, and every claim the opening made has a release
(D3074, Taiga #1088). A panic or a crash leaves it on the list. Crash recovery (Taiga #1045) runs between opening the
replica and serving the first window, on the openings listed other than this one.

**Notes.** D3074, D3086 and the architecture note say the opening is added "before its first claim"; this is the
stricter reading, before any write, so that no write of this opening can come before its entry on the list.

*Rejected: adding the opening just before its first write.* Every path that writes (typing, recovery, steps from
another device, creating a document) would need the gate, and they are added by other tasks (#1044, #1045, #1046,
#1053): one forgotten gate leaves a claim that nobody releases for up to the longest time (D3028). Adding it at the
start costs two small synced writes per opening, and a document host that only read and then crashed leaves an entry
whose recovery releases nothing and makes no dot. Moving to the lazy form later is a local change in the opening
sequence. Second opinion (Fable): agreed, and added taking the opening off again when opening fails, so that a damaged
file opened again and again does not grow the list.

Agreed by the owner on 2026-12-19, as written (decisions review, D3090–D3093 together: "Agree all four").

Changed in part by D3267 (2026-12-29): the opening goes on the list as somebody signs in, before it makes anything. As the document
opens, only a mark is set that it is open.
