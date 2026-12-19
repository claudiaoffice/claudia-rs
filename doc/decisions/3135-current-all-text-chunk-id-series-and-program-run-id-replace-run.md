---
id: D3135
title: "Text chunk, id series and program run id: run keeps only the glossary's reading"
status: current
applies-to: all
date: 2026-12-19
round: "E18.3 composes: text, the four readings of \"run\" (Taiga #1113)"
supersedes: []
superseded-by: []
---

# D3135 · Text chunk, id series and program run id: run keeps only the glossary's reading

"Run" means only what the glossary says: a stretch of a paragraph written by one author. The three technical readings
it had get words of their own.

- **Text chunk.** What protocol 4 sends for consecutive visible characters of one opening with consecutive counters is a
  `TextChunk`, the text model's word (D3124). A paragraph holds `chunks`, and the insert event carries a `chunk`.
  Several text chunks can make one run, since an author's run may span openings.
- **Id series.** A character id's first part is its **id series**: `CharId = [series, counter]`. A real character's
  series is the opening id of its dot (D3074), and a provisional id's is a lock session's `~k` (D3120). A text chunk
  names it in `series`, and D3120's event is `named { series, ids }`. Clients keep it opaque and count only within
  one series (D3013).
- **Program run id.** The random number a connection's hello carries, drawn per run of the program and document
  (D3161), is the **program run id** (`ProgramRunId`). The hello's field is `program_run`.

On protocol 4's wire three JSON field names change: `TextParagraph.runs` is `chunks`, the insert event's `run` is
`chunk`, and a chunk's `run` is `series`. Protocol 4 stays version 4.0: no core or client speaks it yet, and before its
first release the coding standards' §4 allows a breaking change recorded in the decision log and the changelog (D3006 as
amended). The peer protocol is positional (postcard, D3160), so the hello's renamed field changes no byte.

**Notes.** The coding standards (§5) say that a technical word is never a glossary word used for another concept, and
the owner's rule of 2026-12-18 asks for composite words. A text chunk is finer than a run: one opening has one author,
but an author has many openings. `opening` was rejected for the id series because a provisional id's `~k` names a lock
session, and the part stays opaque to clients (D3013). "Counter scope" and `origin` were weighed too. The owner said a
field inside a structured type takes its context from the type, so a field `series` needs no composite; the word in
the vocabulary does. "End id" was rejected for the program run id, since one id covers several connections. The layout
library's "glyph run" and "right-to-left run" stay as they are: they are typography's composite words.

The current decisions that used the old words are amended for wording only: D3007, D3011, D3013, D3083, D3120, D3124,
D3161, D3162. D3006 says that its rule applies from protocol 4's first release. Protocol 4's range of characters, whose
name used a word the glossary avoids, was a task of its own (D3136). Second opinion (Fable): recommended these names,
and found which renames reach the wire. The owner agreed to the names and the version on 2026-12-19 (Taiga #1113).

Amended 2026-12-19 with the owner's agreement (Taiga #1124), wording only: protocol 4's range of characters is
`CharRange` now (D3136).
