---
id: D3243
title: "The six file libraries are licensed MIT or Apache-2.0"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: refinement (Taiga #995)"
supersedes: []
superseded-by: []
---

# D3243 · The six file libraries are licensed MIT or Apache-2.0

`claudia-office-package`, `claudia-ooxml`, `claudia-docx`, `claudia-xlsx`, `claudia-pptx` and `claudia-odf` declare
`MIT OR Apache-2.0`, so that others can use them. Every other crate stays GPL-3.0-or-later (D3004).

- They live in this repository and are published on crates.io once docx and odt have proven themselves.
- They depend on no crate of ours outside the six, and on none under the GPL or another licence that would bind
  their users.
- Code from the Python core, which is under the GPL, goes into them only with its copyright holders' consent, and the
  patch says so.

**Notes.** Supersedes D3004 in part: its sentence that every crate of the workspace is GPL-3.0-or-later. Its list of
allowed dependency licences stands. "MIT or Apache-2.0" is usual for Rust libraries. Closed products may then use them too,
and a published version cannot be taken back. Rejected: the GPL, under which only projects with a compatible licence
could use them.

Agreed by the owner on 2026-12-27.
