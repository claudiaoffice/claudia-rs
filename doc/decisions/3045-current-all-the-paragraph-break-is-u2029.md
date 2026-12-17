---
id: D3045
title: "The paragraph break is the character U+2029 in the text's sequence"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: text sequence (#1010)"
supersedes: []
superseded-by: []
---

# D3045 · The paragraph break is the character U+2029 in the text's sequence

A paragraph break (P2P design, decision 9; "paragraph marker" there) is the character U+2029, PARAGRAPH SEPARATOR, in
the character sequence, named by its dot like any other character. A paragraph is its break and the characters after it
up to the next break, so the break stands at the start of its paragraph and its dot is the paragraph's id. Enter inserts
a break; joining two paragraphs deletes the second one's break, which stays as a tombstone (D3034).

**Notes.** A character rather than a kind of element keeps the sequence all `char`s and needs no second type until one
is needed: row and column ids (#1011) may make the sequence generic then. A U+2029 pasted or sent by a peer is a
paragraph break, which is what it means. Still open, for M3 and the owner: whether a text always starts with a break,
what the characters before the first visible break belong to, and reading a character's paragraph in one step per level
(a third count in the tree's nodes). Second opinion (Fable) agreed to fix only the break now. Amended 2026-12-16 with
the owner, wording only: "paragraph marker" became "paragraph break", since the glossary's marker is a list item's
bullet or number (Taiga #1022); the owner approved the break at the start of its paragraph, and the creating step
inserts the first one (Taiga #1021).
Its open question on characters before the first visible break is answered by D3073 (2026-12-17, Taiga #1027).
