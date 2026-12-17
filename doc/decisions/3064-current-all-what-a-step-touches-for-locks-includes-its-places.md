---
id: D3064
title: "What a step touches for locks: its footprint's writes, needs and removals, and its places"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P5, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3064 · What a step touches for locks: its footprint's writes, needs and removals, and its places

A step touches a held id when its footprint (D3030) writes in, needs or removes it, or when one of its places is that
id. `Footprint::places` are the id each insert goes after and the ids each delete or revive names; `Footprint::meets`
answers whether a footprint touches held ranges, `DotRange::overlaps` whether two ranges share an id. An insert at the
very start of a text goes after no id: only a claim of the thing whose text it is holds it. Places are read by locks
only; crossings (D3058) and undo (D3059) read the footprint as before.

**Notes.** Proposal P5 of `e18-1-locks.md`: D3030's "its writes meet held ids" at the grain of characters, without
changing what crossings and undo read. Code: `footprint.rs`, `primitive.rs`. Agreed with the owner on 2026-12-17 (Taiga
#1023).
