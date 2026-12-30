---
id: D3167
title: "Lock entries and acknowledgements between devices: their bodies, when they go, and the replica id"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Syncing locks between devices, for the first P2P cut (Taiga #1060)"
supersedes: []
superseded-by: []
---

# D3167 · Lock entries and acknowledgements between devices: their bodies, when they go, and the replica id

How lock entries and acknowledgements travel (P2P design decision 25, D3162), where D3162 and D3165 leave it to
Taiga #1060:

- **The bodies.** Kind 4, locks: `{ entries: Vec<{ id: Dot, bytes: Vec<u8> }>, floor: Option<Vec<u8>> }`, each entry
  sealed as its store keeps it, as steps are (D3165). Kind 6, acknowledgement: `{ replica: [u8; 8], steps:
  VersionVector, locks: VersionVector }`. An entry's sealed bytes count against the limit of one sealed step, and its
  parents against the limit of a step's (D3163): over either, the frame is "limit"; a body that does not unseal is
  malformed. Either way nothing of its frame is taken in.
- **The replica id** is 8 random bytes drawn once for the document's folder, when it is made or first opened by this
  build, and kept beside the openings list (`replica.toml`). It stays the same across openings, which an opening id does
  not, so that one device's acknowledgements replace each other.
- **Catch-up.** After the last part of steps, the end sends the lock entries the other's have lacks, in the order the
  store keeps them, in locks messages of at most 64 KiB of sealed entries each, as steps go in parts; then every
  acknowledgement it keeps, one message each; then caught up. The have's lock version vector is that of the entries
  delivered here. An entry delivered meanwhile may go out live and in catch-up both; the other passes the second over.
- **Live.** Each entry made here, or delivered here, goes to every subscribed connection but the one that brought it,
  in the order made among the steps. An entry that waited for its steps goes to every connection when they deliver it,
  as which brought it is not kept. Entries that wait count in the connection's buffer share as steps do (D3166), each
  once however often its frame repeats it; steps and lock entries are numbered apart, so the share keeps them apart.
- **Acknowledgements.** An end sends its own after it took in the other's caught up, and after a release was delivered
  here, at most every 5 s; a later one is sent at the next tick. It keeps one of each replica: one that says more
  than the one kept, holding it, replaces it and is passed on, as it came, to every subscribed connection but the
  sender; any other is dropped, as a replica's acknowledgements only grow. At most 1,024 replicas are kept; one of
  another replica beyond them is dropped and logged. Nothing is pruned between devices in the cut (Q9 of the design
  skeleton, the owner, 2026-12-18): no end sends a floor, and one received is logged and passed over.
- **The winner is told.** A step of another author that waited behind a claim of this opening and is let through,
  hidden until the release or come after it (`Pending::After`), is told once to every window as `OtherWaited` (the
  design skeleton's §2.5); its author's name is the presence's, `None` until Taiga #1061.

**Notes.** Proposed by Taiga #1060; agreed by the owner as written on 2026-12-20. A test pins the bytes of kinds 4 and 6
(`connection::wire`'s tests).

*Why the replica id is not the opening.* Every start of the program opens the document anew with a fresh opening id,
so acknowledgements keyed by it would pile up, one per run, and never replace each other. *Why every
acknowledgement, not only the latest of each device we are connected to:* D3162 passes them on as they came, so that a
device learns of one it has never met; the cut prunes nothing, so they cost only their bytes. *Why after caught up:*
the other's caught up is when this end has what the other had, the earliest moment its acknowledgement says something
worth passing on.

Changed in part by D3321 (2026-12-30): no acknowledgements are sent until locks are pruned.
