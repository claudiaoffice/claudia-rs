---
id: D3050
title: "A replica owns its store and stores a step before it delivers it; a store failure means the step did not happen"
status: current
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: storage behind a trait, unencrypted for development (#1015)"
supersedes: []
superseded-by: []
---

# D3050 · A replica owns its store and stores a step before it delivers it; a store failure means the step did not happen

The storage interface of D3035 is the trait `Store` in `claudia-core` (`claudia_core::storage`), which does no I/O
itself: `append` a sealed step, read one by its id, read every step not in a version vector in the order appended, put
and get a blob. `MemoryStore` keeps everything in memory; stores that write files live in crates above the kernel.

`Replica<S: Store = MemoryStore>` owns its store. `Replica::new(device)` keeps steps in memory only;
`Replica::open(device, store, rights)` replays every stored step in the order appended (`History::replay`, checked
by the same rights as when first delivered) and applies the allowed ones. `make` seals and appends the step before
delivering it; `receive` appends each step it frees before delivering it, so the store holds the steps in delivery
order, which replay accepts. Both return `Result`.

A store failure means the step did not happen: a made step is not delivered and its counter is taken by the device's
next step; a received step the store failed on, and the steps after it, are not delivered and wait in the causal
buffer, retried by the next `receive`; the steps delivered before it stay delivered and applied, and the error names
them (`ReceiveError`). A failed `append` leaves nothing a later read sees; the next append takes its place.
Opening fails with `OpenError`, naming the step that cannot be unsealed or replayed (core.md, "Log and replay").

**Notes.** D3035's lock claims (#1014), snapshots with undo units (#1012) and saved lock sessions (#1014) come with the
tasks that make what they hold, as traits of their own or methods of this one. `redact` is left to M9: with opaque
sealed bytes the store keeps only the step's id, and a redacted step needs its header (parents, Lamport timestamp, span)
to replay and a "delivered, not applied" path; which fields stay readable without the content key is open for M9
(core.md). D3035 has since deferred `redact` to M9 as well (Taiga #1032), so this no longer departs from it. Rejected: a
store passed to each call (one could make a step without storing it, or into another store), and in-memory `make` beside
a stored one (an unstored path in the public interface). Second opinion (Fable) proposed the replica owning its store.
Amended 2026-12-17 with the owner, notes only: the note on `redact` no longer says it departs from D3035 and needs the
owner's agreement (E18.1, Taiga #1083).

Changed in part by D3265 (2026-12-29): a received step is stored once the one before it in its opening is, and delivered later if what it
follows is not here.
