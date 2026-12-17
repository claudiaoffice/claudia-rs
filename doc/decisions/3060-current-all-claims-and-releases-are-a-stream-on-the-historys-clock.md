---
id: D3060
title: "Claims and releases are entries of a stream of their own, on the history's clock"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P1, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3060 · Claims and releases are entries of a stream of their own, on the history's clock

A `LockEntry` is a claim of ranges of ids, or the release of a claim (`LockKind`). It has an id from the lock stream's
own counter on its device (D3024's one kind of id, another counter, numbered without gaps), its author, its time, its
parents (the heads of the branch it was made on) and a Lamport timestamp on the clock steps use: making or receiving an
entry raises that clock, so a step made after a release is stamped after it. The entries of a device are delivered in
order, after the steps they follow, and a release after its claim; a duplicate, or an entry pruned already, is ignored.
A replica keeps a lock version vector of every entry it has taken in, pruned ones included. Each entry is stored before
it is delivered or sent; one made here is delivered at once, never buffered, so one whose store failed was not made.
Entries are never content and are not part of the history (D3032).

**Notes.** Proposal P1 of `e18-1-locks.md` (Taiga #1014). *Why:* the step counters must stay gapless; a release must
follow the result of its lock session; a pending step counts after the release by timestamp, so both must be on one
clock. *Fable:* agreed; asked for gapless delivery with a lock version vector kept forever, and for each claim to be
stored before it is sent; both are built. Code: `lock.rs`, `locks.rs`, `replica/locking.rs`. Agreed with the owner on
2026-12-17 (Taiga #1023).
