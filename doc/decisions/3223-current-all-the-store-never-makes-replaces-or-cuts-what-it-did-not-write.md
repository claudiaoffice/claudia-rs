---
id: D3223
title: "The store makes a file only under a free name, and never writes over or cuts off what it did not write"
status: current
applies-to: all
date: 2026-12-23
round: "E18.13 A document is a single file on a device (Taiga #1205, #1209)"
supersedes: []
superseded-by: []
---

# D3223 · The store makes a file only under a free name, and never writes over or cuts off what it did not write

A person can touch a claudia file at any time, so the store (`JsonLinesStore`) takes nothing for granted:

- **Making** a file is a call of its own, which fails when the name is taken. **Opening** a missing file fails: it never
  makes one, or a deleted document would come back empty.
- **Before each write** the store checks that the file is as long as it left it and still ends in its last bytes; on Linux and
  macOS also that the name still leads to the same file. If not, it writes nothing, cuts nothing off, and refuses with
  `Error::Changed`. The document then closes, as after any failed write (D3093).
- **Compacting** a file (D3087) keeps who may read it, and replaces the file a link leads to, not the link.

**Notes.** The check leaves a moment in which a file can still change before the write; what is written then can be lost with
the file. Amended by D3230: Windows is asked too whether the name still leads to the same file, and a window says when the file of
its document goes away.
Agreed by the owner with `doc/notes/e18-13-architecture.md` on 2026-12-23.
