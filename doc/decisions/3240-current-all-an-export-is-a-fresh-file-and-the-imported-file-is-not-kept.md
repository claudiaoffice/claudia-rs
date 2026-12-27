---
id: D3240
title: "An export is always a fresh file, and the imported file is not kept"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: refinement (Taiga #995)"
supersedes: []
superseded-by: []
---

# D3240 · An export is always a fresh file, and the imported file is not kept

An import reads a file of another program into a new document, and claudia then forgets the file. An export writes a new
file from the document as it is. Nothing is patched into an old file, and a document holds no copy of the file it came
from.

What claudia cannot hold is therefore gone from the document. Ana imports a Word report with a macro, Ben corrects a
typo, and she exports it as docx: the macro is not in the new file. She was told so when she imported it (D3242).

An import is one entry in the history, under the name of who imported, with its loss report. It is not undone.

**Notes.** Takes the place of the Python core's D439 (the imported file is kept, sealed), D441 (a download patches the
kept file) and D438's kept baseline; none of them was brought over. There, every format needed a second writer that
patched, with bugs of its own, and a kept file gave everyone on the document its old authors and tracked changes. The
owner had wanted kept files for round trips without errors (2026-11-14) and gave that up for one writer per format and
a report that can be trusted. Rejected: keeping the file only for reference, which leaves its old authors in every replica.

An import is one step at first, so one over 4 MiB without its pictures (D3163) is refused with a message. How an import
of several steps stays one entry is open until large workbooks need it.

Agreed by the owner on 2026-12-27.
