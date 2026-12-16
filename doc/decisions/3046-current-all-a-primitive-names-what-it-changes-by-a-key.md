---
id: D3046
title: "A primitive names what it changes by a key: a property of a thing or of the document"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: registers, position keys, parents, row and column ids (#1011)"
supersedes: []
superseded-by: []
---

# D3046 · A primitive names what it changes by a key: a property of a thing or of the document

Every merge primitive names the sequence or register it changes by a `Key`: a property, a string the kernel never reads,
and the thing it belongs to, by its dot, or the document itself. A replica's `Content` keeps a map from keys per kind:
texts (`Sequence<char>`), id lists such as a table's rows and columns (`Sequence<()>`, the same sequence with elements
that are only their dots), and registers. The kind is the primitive's, so a text and a register with one key are two
different things and can never collide, whatever order steps arrive in. A sequence or register is there, empty, until
something is written to it; no step creates one. The primitives are four: insert characters, insert ids, delete (from
the text or id list of the key, whichever has the dots), and set a register.

**Notes.** Strings rather than numbers the domain assigns: no registry to keep stable between versions, and the codec
(M2) may intern them. A sequence or register made by its first write keeps applying total (D3023): there is no "not
here". Rejected: one map of sequences and registers whose kind the first write decides (two first writes of different
kinds at once would split replicas), and a second sequence type for rows and columns. Cells, keyed by a row id and a
column id, need two dots: the key widens in M7. Second opinion (Fable) agreed. Amended 2026-12-16 with the owner,
wording only: "container" became "sequence or register", since the glossary's container is an object (Taiga #1022).