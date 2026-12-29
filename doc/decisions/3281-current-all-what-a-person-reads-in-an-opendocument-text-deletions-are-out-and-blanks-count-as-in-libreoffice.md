---
id: D3281
title: "What a person reads in an OpenDocument text: deletions are out wherever they stand, and blanks count as LibreOffice counts them"
status: current
applies-to: all
date: 2026-12-29
round: "E18.10 Import, export, printing: the OpenDocument library (Taiga #1234)"
supersedes: []
superseded-by: []
---

# D3281 · What a person reads in an OpenDocument text: deletions are out wherever they stand, and blanks count as LibreOffice counts them

As for Word (D3251), the values of `claudia-odf` say what the file says, and helpers know what it means.

- **Deleted words are a kind of their own.** `text:tracked-changes` is a block like a paragraph or a table (`Block::TrackedChanges`), wherever it
  stands, so nobody can take the paragraphs in it for text. The number of its regions is the number of changes.
- **Words between two marks of a deletion are out too.** The standard has such marks for insertions only, but LibreOffice takes these words
  for deleted, and joins the paragraphs around them. **Only when the second mark is reached in the same text as the first:** one that
  ends in a note, a comment, a box, another header or something unknown, or never, takes nothing out, as it would swallow the rest of the text.
  Each beginning counts for itself, by its place in the file, also when a name is there twice. To know that, the part is gone through
  once before it is read.
- **Several blanks are one,** across spans and marks that nobody sees, and none at the start of a paragraph. After a tab, the end of a line, a
  note, a drawing or a field a blank counts anew. **One space at the end of a paragraph stays,** though the standard drops it, since LibreOffice
  writes it as it is; the end of a line in the file at that place does not.
- **A frame shows one thing.** It has a chart and a picture of it, or a picture twice: the first form counts, or one with
  paragraphs if there is any, so that no words are lost. All their parts are answered for (`TextFile::shown_in`). A formula is read as a line, as for Word.
- **A look is what differs from a paragraph for which nobody chose anything.** LibreOffice gives plain paragraphs styles that repeat what
  is so anyway; these are none. A style with a name is one, but for `Standard` and `Normal`.
- **Hidden is what the file says was hidden** when it was saved. Conditions are not worked out.
- **What a field shows is what the file has,** and nothing if it says `text:display="none"`. The code of a field is no words.

**What a person sees.** Ben deleted "old" and added "new" with tracked changes. Ana reads "new"; "old" is only in the count of changes.

**Notes.** Rejected: keeping deleted paragraphs as something unknown, since the words in unknown things come in (D3242). Rejected: the standard's
rule for the blank at the end, which drops a space that somebody typed. Second opinion (Fable): asked for `text:display`, for blanks to count anew
after more than tabs, for zero in any unit to be nothing, and for the tracked changes of tables to be left out already now.

Agreed by the owner on 2026-12-29.
