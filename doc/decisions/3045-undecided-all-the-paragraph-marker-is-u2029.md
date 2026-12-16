---
id: D3045
title: "The paragraph marker is the character U+2029 in the text's sequence"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: text sequence (#1010)"
supersedes: []
superseded-by: []
---

# D3045 · The paragraph marker is the character U+2029 in the text's sequence

A paragraph marker (P2P design, decision 9) is the character U+2029, PARAGRAPH SEPARATOR, in the character sequence,
named by its dot like any other character. A paragraph is its marker and the characters after it up to the next
marker, so the marker stands at the start of its paragraph and its dot is the paragraph's id. Enter inserts a marker;
joining two paragraphs deletes the second one's marker, which stays as a tombstone (D3034).

**Notes.** A character rather than a kind of element keeps the sequence one run of `char`s and needs no second type
until one is needed: row and column ids (#1011) may make the sequence generic then. A U+2029 pasted or sent by a peer
is a paragraph break, which is what it means. Still open, for M3 and the owner: whether a text always starts with a
marker, what the characters before the first visible marker belong to, and reading a character's paragraph in one
step per level (a third count in the tree's nodes). Second opinion (Fable) agreed to fix only the marker now.
