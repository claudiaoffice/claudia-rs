---
id: D3285
title: "Where one text in two formats is told of differently, each file is believed"
status: current
applies-to: composes
date: 2026-12-29
round: "E18.10 Import, export, printing: the mapping of OpenDocument texts (Taiga #1234)"
supersedes: []
superseded-by: []
---

# D3285 · Where one text in two formats is told of differently, each file is believed

A text that LibreOffice saves as a Word file and as an OpenDocument text gives the same words and the same kinds of losses. That holds for everything the
scenario names: headings, bold words, lists, tables, text boxes, comments, headers, footers, links, page numbers, and for notes and tracked
changes too. **LibreOffice itself does not write the same into both files, though.** Then claudia says what is in the file at hand, and not what the other
one would have said.

| The thing | OpenDocument text | Word file from LibreOffice |
| --- | --- | --- |
| A date or a name that changes no more | no loss | text that updates itself: it is written as a field |
| A field that asks for words | form field | text that updates itself: it is written as `FILLIN` or `ASK` |
| A page that begins with another kind of page | the layout of the pages | nothing: a section that begins on a new page is harmless in D3252 |
| A plain paragraph in a file that came from Word | no loss | the look of the words: LibreOffice repeats the style's spacing on each paragraph |
| A table that floats | a table in a text box, after its paragraph | a table, before it |
| A place to fill in | `<Your town>` | `Your town` |
| A hidden section, a drawing in a footer | as it is | LibreOffice shows the section, and keeps the drawing in the Word file only |

**What a person sees.** Ben writes a letter in LibreOffice with the date put in by the program, which is fixed unless he says otherwise. As `.odt` claudia
says that everything comes along; as `.docx` it says that the date comes in as it reads now.

**Notes.** Rejected: calling a fixed date a loss in both, since a plain letter would then have one. The second, third and fourth line could become the
same by a change to the Word mapping, which is not part of this. Counts differ more often than kinds: a Word file has a header for each section, an
OpenDocument text one for each kind of page.

Agreed by the owner on 2026-12-29.
