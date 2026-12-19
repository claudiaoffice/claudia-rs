---
id: D3008
title: "One anchor type for "where", the same in every app"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 1: the rules"
supersedes: []
superseded-by: []
---

# D3008 · One anchor type for "where", the same in every app

The 30 methods that take positions (`offset`, `start`/`end`, `row`/`col`, `row0`…`col1`, `at`, `index`, `count`) and
the 15 whose description implies one (both listed in `doc/transition/4-rust-port-methods.md`) take an anchor instead:

```
Anchor    = { text:  { after: CharId } }                           // right after a character
          | { cell:  { sheet: SheetId, row: RowId, column: ColumnId } }
          | { slide: { slide: SlideId, x: Length, y: Length } }    // a place on a slide
CharRange = { from: CharId, to: CharId }                           // a stretch of text, both ends inclusive
Cells     = { sheet: SheetId, rows: [RowId, RowId], columns: [ColumnId, ColumnId] }   // a block of cells
```

A paragraph marker is a character too (P2P design, decision 9), so the start of a paragraph is right after its marker,
and a text anchor needs nothing else. A count becomes the ids it counts (`insert_rows` after a row id, with how many;
`delete_rows` with the row ids). Where a reader needs numbers to draw a viewport (`cells` of the rows on screen), it may
still ask by number, but the answer carries the ids of the rows and columns it covers, and nothing a client sends back
is a number.

**Notes.** One type for "where" is what lets one method serve every app (D3009), and it is what the web keeps anyway once
the screen's offsets stay local (transition plan, "Changes for id-based commands"). Numbers in reads only, never in commands: agreed with the owner (2026-12-15). Rule R4 of `doc/protocol/protocol-4.md`; agreed with the owner, 2026-12-15.

Amended 2026-12-19 with the owner's agreement (Taiga #1124), wording only: protocol 4's `Span` became `CharRange`, a
character range, since the glossary avoids "span" (D3136).
