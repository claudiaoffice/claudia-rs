---
id: D3251
title: "Word values say what the file says, and helpers know what Word makes of it"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: the Word library (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3251 · Word values say what the file says, and helpers know what Word makes of it

The types of `claudia-docx` have a file's own structure: runs, tracked changes, fields, content controls at every level. They
join nothing and drop nothing. What Word makes of them is in helpers of the same crate, so that a mapping needs no knowledge
of Word:

- **The parts are a closed list** (`WordPart`): text, footnotes, endnotes, comments, headers, footers, macros. The compiler asks
  a mapping about each (D3242).
- **`ShownWords` says which words a person sees.** It takes the items of a text in order, as a field can begin in one paragraph
  and end in another. A field's code is never words, and the result of a field in the code of another is given apart. Words that
  stand right in a code are shown: a damaged field must not swallow the rest of a text.
- **`inside` finds the words in something unknown,** however deep: known things whole, text boxes, formulas, letters drawn as a
  picture. What a tracked change took out is not found.
- **Shapes stay `Unread`.** Only the frame of a drawing is declared, so its kind is known: a picture, a chart, a shape. A text
  box is found by `inside`, as shapes nest in many ways.
- **`StyleRules` says whether something looks special,** and whether it is hidden, worked out once for all styles. Until E18.4, everything unknown in the properties of a run or a paragraph is
  its look. A property that only says that something is not so is none, nor is the default style: LibreOffice gives both to every
  plain paragraph.
- **Accepting tracked changes is the mapping's,** which has to count them. The library says what is gone: `is_removed` for rows and
  cells, `joins_the_next` for a paragraph's mark.

**What a person sees.** Ana imports a plain letter written in LibreOffice, and claudia says that everything comes along.

**Notes.** Rejected: values that are already accepted and flattened, since what was left out could then not be reported. Rejected:
declaring all shapes, of which there are three families that nest in each other. Rejected: accessors for each part instead of a
list, as nobody notices one that was forgotten. Second opinion (Fable): asked for the closed list, for finding text boxes at any
depth, and for the check against what LibreOffice writes. Not taken over from it: reading `w:altChunk`, whose words are a whole
document of another format; it is named (`Block::EmbeddedDocument`), and its words do not come in.

Agreed by the owner on 2026-12-27.
