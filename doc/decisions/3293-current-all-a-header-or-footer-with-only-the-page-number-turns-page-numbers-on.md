---
id: D3293
title: "A header or footer with only the number of the page turns page numbers on"
status: current
applies-to: all
date: 2026-12-30
round: "E18.10 Import, export, printing: slice N (Taiga #1239)"
supersedes: []
superseded-by: []
---

# D3293 · A header or footer with only the number of the page turns page numbers on

**What a person sees.** Ben's letter has "3" at the right edge of each page. Ana reads that the page numbers will look different, and her document
has "3 / 5" in the middle. Ben's draft says "Draft, page 3" instead. Ana reads that a footer won't come along, and has no page numbers.

1. **Only the number** means: a field with the number of the page, perhaps one with the number of all pages, and beside them no letter or digit,
   no picture, no line and nothing unknown. Signs may be there ("– 3 –", "3/5"), and a table or a box around it.
   "Page 3" and "3 of 5" have words, so they are lost footers as before.
2. **One such header or footer on any page of the text is enough.** That holds for a number on top, for one that the first page lacks, for one on left
   pages only, and for one that begins in a later section.
3. **"The page numbers" are told of as changed unless every page has them just as claudia writes them:** at the bottom, in the middle, "1 / 3", 9 points,
   grey, counted from 1 on in ordinary digits. So a file that claudia made comes back without a word, also after LibreOffice saved it.
4. **Headers and footers that nobody sees count for nothing here:** Word's for the first page and for left pages if they are not switched on, and
   OpenDocument's that are switched off or belong to a kind of page that the text never comes to. *With words in them* they are told of as before.
5. An export writes the numbers as fields, so that Word and LibreOffice count for themselves.

**Notes.** A new kind of loss, `page-number`, changed, without a count. Rejected: knowing "Page 3 of 5" by its words, which needs a list for each language and
guesses wrong with "Part 3 of 5". Rejected: numbers only if all pages have one, since a title page without one is usual.

Second opinion (Fable): the same. It would also leave out words in headers that nobody sees; that changes what is told today, and is in
`doc/open-points.md`.

Agreed by the owner on 2026-12-30.
