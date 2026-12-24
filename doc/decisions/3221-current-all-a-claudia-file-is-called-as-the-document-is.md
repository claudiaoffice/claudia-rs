---
id: D3221
title: "A claudia file is called as the document is, in a form every system accepts"
status: current
applies-to: all
date: 2026-12-23
round: "E18.13 A document is a single file on a device (Taiga #1205, #1209)"
supersedes: []
superseded-by: []
---

# D3221 · A claudia file is called as the document is, in a form every system accepts

The file of a new document takes the document's name (D3097) and the ending `.claudia`:

- Characters that some system refuses (`/ \ : * ? " < > |` and control characters) become `-`.
- Dots and white space around the name go; a name of nothing else gives `Untitled`.
- A name Windows keeps for a device, such as `con` or `NUL.txt`, gets `_` in front.
- At most 110 bytes of the name are kept, no character cut in two.
- A name that is taken gets a number: `Thesis 2.claudia`. Whatever has the name takes it, a folder or a foreign file too, and
  capitals make no difference, on every system.

A file is only ever made under a free name, never over another (D3223). Renaming the document later does not rename its
file, and renaming the file does not rename the document.

**Notes.** The same rules on every system, so that a folder can move between them (Taiga #1188). 110 bytes leave room for a
number, the ending and `.tmp` within the 143 bytes that encrypted home folders on Linux allow. Second opinion: Fable.
