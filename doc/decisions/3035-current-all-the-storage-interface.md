---
id: D3035
title: "The storage interface"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3035 · The storage interface

Storage holds: sealed step bytes (D3025), appended and keyed by `Dot`, read back by id or as everything not in a given version vector; the stream of lock claims (D3032), appended and pruned; snapshots, which carry their undo units and are caches only; content-addressed blobs; the saved lock sessions (D3028). A step is durable before anyone is told of it. Storage also offers `redact`: remove the content and content key of the named steps, keeping the fact that they happened. M1 builds an in-memory store and a plain-file store, both unencrypted.

**Notes.** Durable before acknowledged is D2010 to D2015, which worked. The Python store (`core/store.py:88-112`) is the seed; it lacked reads by version vector, blobs, claims and a redaction that does not rewrite everything. Redaction is the one word for it (glossary); its signed step comes in M9 (P2P design, decision 27). Grilling of #1008, Q18. Amended 2026-12-16 with the owner: `redact` is deferred to M9, with sealing and the signed redaction step, since until then there is no content key to throw away and the sealed format has no split between envelope and content (Taiga #1032); "saved working copies" became "saved lock sessions" (D3028).
