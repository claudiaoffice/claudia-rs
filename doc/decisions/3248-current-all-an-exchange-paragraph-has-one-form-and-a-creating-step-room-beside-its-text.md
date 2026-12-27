---
id: D3248
title: "A paragraph as a plain value has one form, and a creating step keeps room beside its text"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: building the Word import (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3248 · A paragraph as a plain value has one form, and a creating step keeps room beside its text

**Which characters.** An `ExchangeParagraph` brings its text into one form when it is made, so that what an import made and an
export reads back are equal:

| In the text | Becomes |
| --- | --- |
| A line feed, carriage return, both together, vertical tab, form feed, U+0085, U+2028, U+2029 | One `\n`, a line break inside the paragraph |
| Other control characters but the tab; U+FFFE and U+FFFF | Nothing |
| Everything else, the tab, soft hyphens, joiners and marks of direction among it | Itself, and never composed anew |

One paragraph of a file stays one paragraph: a U+2029 (D3045) inside it does not make a second. What is left out is
harmless in the sense of D3242: nobody can see it, and an office file cannot hold most of it. That a form feed was a page break is for
the mapping to report.

**How long.** A text goes into its creating step if it has at most 4 MiB less 64 KiB as UTF-8, its paragraph breaks
included (`EXCHANGE_TEXT_LIMIT`). A longer one is refused with `TextTooLong` before anything is made. The 64 KiB are for all
else in the step: the document's name, the record of D3247, and the step's own fields and sealing. So a person learns that a file is too long
when they pick it, not after they typed a name and a password.

**Notes.** Agreed by the owner on 2026-12-27. A line break inside a paragraph is new in a compose on Rust: in the window every
line break typed or pasted makes a paragraph. The layout library draws it as a new line.

*Rejected.* Splitting a paragraph at a U+2029 or a line break, as pasting does: a heading of two lines would become two
headings. Checking the whole step once the name is known: the person would be refused at the last moment. Second opinion
(Fable): agreed with both; it would have had the host pass the limit in, but one constant gives one answer. A test makes the largest
creating step in a kernel replica: what is beside the text takes less than half of the 64 KiB.
