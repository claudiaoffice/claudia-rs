---
id: D3224
title: "What a create or a fetch that did not finish left is removed at the next start"
status: current
applies-to: all
date: 2026-12-23
round: "E18.13 A document is a single file on a device (Taiga #1205, #1209)"
supersedes: []
superseded-by: []
---

# D3224 · What a create or a fetch that did not finish left is removed at the next start

A crash can leave a claudia file with no step in it. `file.toml` names the file before it is made, so the next start can
tell such a file from a person's. For each document's folder in the data folder, before any document opens:

- The claudia file it names is removed if it holds no step. One with no byte in it is removed only if the document was never
  opened: otherwise it may be a copy a person is just putting back. A file with a step, one that cannot be read, and one that no
  document's folder names are never removed.
- The folder is removed too if the document was never opened and its file is not there, or if its file held no step and the
  opening that was to make the creating step is on the list of openings not closed cleanly. Every other folder stays: the
  document was here before, and its file may only be elsewhere for now. A folder also stays if it holds unfinished typing, or
  if another document's folder names the same file, as then the name was used twice and it cannot be told by which.

A create that fails while claudia runs cleans up the same way; a file it cannot remove keeps its folder, which leads the next
start to it.

**Notes.** Carries out Taiga #1126 and supersedes D3112 in part: a create that did not finish is no longer refused until
somebody removes it by hand. Agreed by the owner with `doc/notes/e18-13-architecture.md` on 2026-12-23.
