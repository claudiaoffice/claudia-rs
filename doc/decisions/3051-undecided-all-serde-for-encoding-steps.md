---
id: D3051
title: "serde, with derive, for encoding steps"
status: undecided
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: storage behind a trait, unencrypted for development (#1015)"
supersedes: []
superseded-by: []
---

# D3051 · serde, with derive, for encoding steps

`claudia-core` depends on `serde` with its `derive` feature. A step and everything in it (dots, device and author
ids, primitives, keys, values, position keys) derive `Serialize` and `Deserialize`, so that a format crate encodes
them without code of our own per type.

**Notes.** The owner allowed `serde` for this. Licence MIT or Apache-2.0; maintained (1.0.230); already in the lock
file through `claudia-protocol` (D3014), so it adds no crate. The alternative, a hand-written encoder per type, is
code to keep in step with every field. serde does no I/O, so the kernel stays pure (CONTRIBUTING rule 7).
