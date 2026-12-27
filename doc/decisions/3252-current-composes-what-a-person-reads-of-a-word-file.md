---
id: D3252
title: "What a person reads about a Word file before it is imported"
status: current
applies-to: composes
date: 2026-12-27
round: "E18.10 Import, export, printing: the mapping of Word files (Taiga #1233, #1236)"
supersedes: []
superseded-by: []
---

# D3252 · What a person reads about a Word file before it is imported

D3242 says that everything in a file is mapped, reported or named as harmless. This says which is which for Word. The table of
names is `meanings.rs` in `claudia-composes-office`; what `claudia-docx` knows by itself is asked for field by field beside it.

**What a person sees.** Ana picks an application form. claudia says that 3 comments, a header and a picture won't come along, and
that the look of the words, a table and 2 form fields come along changed. She reads things she knows, each once, and no name from
the file. For a plain letter from Word or LibreOffice she reads that everything comes along.

| Kind | Effect | When | Count |
| --- | --- | --- | --- |
| Comment | gone | each comment | each |
| Header or footer | gone | it has words, or a thing such as a logo; an empty one is none | each |
| Macro | gone | the file has macros | 1 |
| Picture | gone | each picture; its size, its place and the file behind it belong to it | each |
| **Drawing** | gone | lines, arrows, shapes without words; diagrams (SmartArt) with their words | each drawing |
| **Chart** | gone | with the words in it | each |
| **Embedded file** | gone | a workbook or another file inside, with the picture of it | each |
| **Digital signature** | gone | the file is signed | 1 |
| Look of the words | changed | words that look other than plain ones: bold, headings, lists with their numbers | one line, no count |
| **Page layout** | changed | page and column breaks, several columns, pages wider than high, borders and line numbers | one line, no count |
| Tracked change | changed | comes in as if accepted | those next to each other of one kind, author and time are one |
| Table | changed | its words come in row by row; an empty cell leaves no line | each |
| Form field | changed | fields of old forms, choices, dates, boxes to tick (☒ or ☐), places still to be filled in | each |
| Form field | gone | a button or box that a program draws (ActiveX) | each |
| Text box | changed | its words follow the paragraph it belongs to; letters drawn as a picture too | each |
| **Link** | changed | its words come in, where it leads does not | each |
| **Updating field** | changed | a table of contents, a date, a page number: comes in as it reads now | each, with all that is in it |
| **Updating field** | gone | the same, when the file has no words for it | each |
| **Formula** | changed | comes in as a line: `(a+b)/2`, `x^2`, `√2` | each |
| **Symbol** | changed | a sign of a font such as Wingdings that no character is known for: reads `�` | each sign |
| **Hidden text** | changed | comes in and can be read | each stretch |
| Footnote | changed | foot- and endnotes, at the end of the text in the order it refers to them | each |
| Something unknown | gone, or changed if it had words | whatever is in no table | each |

Bold kinds are new.

**Harmless, and why:**

- *Nobody sees it:* bookmarks, revision numbers, the marks around smart tags and data of other programs, notes that nothing refers
  to any more, parts that nothing leads to.
- *It belongs to something reported:* the columns of a table, the frame of a drawing, more about comments.
- *It is about the file, not in the text:* title, author, statistics, labels, the small picture of the first page.
- *It is for programs:* settings, where Word last broke the pages, spelling marks, who may edit which words, templates.
- *It is how all of the text looks when nobody says more:* the default font, margins, page size, line grid, unused styles.

**The hard ones:**

- **Signs of a font** read as what they show where that is known: Greek and the common signs of Symbol, the faces, boxes, ticks and
  arrows of Wingdings. Any other is `�`, so that a reader sees a gap: `5 �m`, never `5 m`. A character with such a number in a
  plain text is one somebody typed, and stays.
- **Hidden words come in.** Dropping them would lose words; the report says that they can be read now, and not which they are.
- **A page break** ends a line only between words of one paragraph. Alone in its paragraph it would leave two empty lines.
- **A content control** around ordinary words is none that anybody sees, and is no loss.
- **Words above others** that say how they are read (ruby) follow in brackets.
- **Inside something reported nothing is counted again:** the links in a table of contents, a logo in a header.

**Notes.** Measured on 283 Word files of LibreOffice and Apache POI: without the table 277 reports say "something unknown", with it
6 at first and 3 now, each with elements where Word has none. Codes are kept in documents for ever (D3247), so the kinds are
few: one can be split later, two can never become one. Rejected: a kind of its own for diagrams, and for the numbers of lists,
since the agreed scenario tells of a list in the one line about looks. Rejected: reporting every content control, which each
Word template has by the dozen. Second opinion (Fable): asked for fractions that do not read as one number, for sign fonts by their
name instead of by any look, for `�`, and for plain content controls to be harmless.

What this loses without saying so more clearly than "the look": the numbers in front of lines ("see 3.2"), and the difference between
struck and other words, or 10² and 102. It is in `doc/open-points.md`.

Agreed by the owner on 2026-12-27.
