---
id: D3067
title: "The store keeps the lock stream and one saved session"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P8, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3067 · The store keeps the lock stream and one saved session

The `Store` interface (D3035) has `append_lock`, `locks`, `prune_locks(pruned, floor)`, `lock_floor`, `save_session`,
`session` and `clear_session`. Lock entries (`SealedLock`), the floor and the saved session are sealed in step format 1
(D3052). A store keeps one saved session: a device has one lock session at a time. The plain-file store (D3053) keeps
`locks/` (one file per entry, numbered, with the gaps pruning leaves), `lock-floor` and `session`, each written
atomically; a prune writes the floor first and deletes a claim before its releases.

**Notes.** Proposal P8 of `e18-1-locks.md`. The saved session was called the draft until the renames of #1022. Code:
`storage.rs`, `storage/memory.rs`, `storage/sealed.rs`, `claudia-document-file`. Agreed with the owner on 2026-12-17
(Taiga #1023).

Superseded in part, 2026-12-17, by D3087 (undecided) and D3088: gone is the plain-file store's `locks/`, `lock-floor`
and `session`; the lock entries and the floor are lines of the document's file, and the saved session is a file beside
it. What stands: the trait's methods, one saved session, and the sealing.
