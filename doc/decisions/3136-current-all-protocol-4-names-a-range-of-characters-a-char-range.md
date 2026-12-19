---
id: D3136
title: "Protocol 4 names a range of characters a CharRange"
status: current
applies-to: all
date: 2026-12-19
round: "E18.3 composes: text, protocol 4's Span (Taiga #1124)"
supersedes: []
superseded-by: []
---

# D3136 · Protocol 4 names a range of characters a CharRange

The characters of a text from one to another, both ends inclusive, are a **character range**: protocol 4's type
`CharRange { from: CharId, to: CharId }` (D3008). A field that holds one is `char_range`, and a field that holds a list
is `char_ranges`.

On protocol 4's wire six JSON field names change: `span` becomes `char_range` in `Proposal`, in `propose`, in a language
mark of the `languages` event and in `PreviewData`; `spans` becomes `char_ranges` in `set_words_language` and in the
`delete` event. `Region`'s key `text` and `replace_text`'s `remove` keep their names. Protocol 4 stays version 4.0: no
core or client speaks it yet, and before its first release the coding standards' §4 allows a breaking change recorded
in the decision log and the changelog (D3006 as amended).

**Notes.** The glossary lists "span" under _avoid_ for Run and for Styled words, and the coding standards (§5) say a
technical word is never a word the glossary avoids. The owner's rule of 2026-12-18 asks for composite words. A
`CharRange` pairs with `CharId`, and the name follows D3126's `delete_range`. The composite keeps it apart from the
kernel's `DotRange` (consecutive dots of one opening), the vocabulary's named range and computes' cell ranges.
`TextRange` was weaker, since the text model's words (`TextChunk`, `TextAnchor`) begin with "Text". `CharStretch` was
rejected, since the glossary defines a run, styled words and a paragraph as "a stretch". The fields take the composite
too, unlike D3135's `series`. The owner pointed out that "range" will be very common in computes, for cell ranges, so a
bare `range` stays free for them. Rust's ranges are half-open, so the type's comment says both ends are inclusive.

D3008 is amended for wording only, and so are D3120, D3123, D3126 and D3135. A step's span in the kernel (D3041) is
another reading of the word and not part of this decision. Second opinion (Fable): recommended `CharRange`, and warned
about the computes' `range`. The owner agreed to the type's name on 2026-12-19, and to composite field names (Taiga
#1124).
