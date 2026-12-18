---
id: D3053
title: "The plain-file store lives in claudia-document-file: a file per step, written atomically, each with its format"
status: current
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: storage behind a trait, unencrypted for development (#1015)"
supersedes: []
superseded-by: []
---

# D3053 · The plain-file store lives in `claudia-document-file`: a file per step, written atomically, each with its format

The unencrypted store of development, `PlainFileStore`, is the first content of the crate `claudia-document-file`,
which the transition plan's crate layout names for the document file (security layer, above the kernel and the
engines); M9's encrypted document file comes beside it, behind the same trait (D3050). It depends on `claudia-core`
only.

A document is a folder: `steps/` holds one file per step, named by its number in the order appended (from 1, twenty
digits); `blobs/` one file per blob, named by its address in hexadecimal. Every file is written to a temporary file
beside it, flushed, renamed into place, and the folder flushed (coding standards §13); a crash leaves the old state or
the new one, whole. Every file starts with four bytes naming its kind, its format version (`FILE_FORMAT`, now 1, two
bytes) and the length of its body (eight bytes); a step's body is its id, then its sealed bytes. Opening reads every
step file once: a file cut short is reported as torn, a newer format is refused and the file left as it is, a gap in
the numbers or a file that is not the store's is refused; temporary files a crash left are deleted. Only the ids stay
in memory; steps are read from disk when asked for. One writer per document.

**Notes.** A file per step keeps each append atomic by rename and each append's cost independent of the history's
length (core.md, "Cost"); one file rewritten per append would grow with it, and one append-only log needs a checksum
and repair of a torn tail. Two flushes per step are slow; this is a store for development, not for measuring. Unix
flushes the folder; elsewhere the rename's durability rests on the file system. Tests write to a folder under the
system's temporary folder, without a new dependency. A name of its own (`claudia-store`) would need a new row in the
crate layout. Second opinion (Fable) agreed.

Superseded in part, 2026-12-17, by D3087 (undecided): gone are the folder of files, one per step, lock entry and blob,
their frame and file format 1, and `PlainFileStore` with them; a document's store is one file of JSON Lines. What
stands: the crate `claudia-document-file` above the kernel, behind the same trait, and every write durable before the
store returns.
