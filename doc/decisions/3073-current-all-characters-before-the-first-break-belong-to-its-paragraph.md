---
id: D3073
title: "Characters before the first visible paragraph break belong to its paragraph: a rule of reading"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: characters before the first paragraph break (#1027)"
supersedes: []
superseded-by: []
---

# D3073 · Characters before the first visible paragraph break belong to its paragraph: a rule of reading

A character belongs to the paragraph of the nearest visible paragraph break at or before it (D3045); a deleted character
belongs to the paragraph where it stands. Characters before the first visible break belong to the first visible break's
paragraph. In a text where no break is visible, every character belongs to the first break of the sequence, a
tombstone, so the paragraph keeps its id and what hangs on it (its style, its comments). A text that never held a break
has no paragraphs. The rule only reads the sequence: the kernel changes nothing and refuses nothing for it, so every
replica that holds the same characters gives each one the same paragraph. `Sequence::paragraph_of` answers it.

**Notes.** Agreed with the owner on 2026-12-17 (Taiga #1027). Amends the open question of D3045, "what the characters
before the first visible break belong to". It also answers whether a text always starts with a break: no; the creating
step's break is the domain's (D3055), and the kernel does not keep it there. Reading a character's paragraph in one step
per level stays open (Taiga #1075).

What it means for E18.3 (theirs to decide): the rule fits Enter at the very start of a paragraph putting the new break
before that paragraph's break, at the head of the text for the first paragraph, so that the new, empty paragraph comes
above and the text keeps its paragraph's id and style; and Backspace at the very start of the first paragraph doing
nothing.

Such characters arise in four ways, each a test in `tests/paragraphs.rs`: an insert at the head of the text, which goes
before the first break since its key is greater (D3033); the first break deleted while text after it stands, as when a
paragraph is deleted whole while someone types in it, or Backspace deletes an empty first paragraph's break; an undo of
the creating step, which is on its author's undo stack and deletes the first break; Enter at the start of the first
paragraph, whose break goes to the head.

Rejected: an invariant the kernel enforces, refusing steps that delete the first break or insert before it. Which break
is first depends on what each replica has seen, a refusal must be the same on every replica, the insert at the head is
exactly what Enter at the start needs, and undo deletes the first break anyway. Also rejected: the first break of the
sequence always counting, visible or not; then text typed into a first paragraph deleted at once would form a
paragraph whose break is gone, instead of going on into the next one, as it does after joining (D3034). With no break
visible, "none" was rejected because the text is shown as one paragraph and needs an id; "the nearest break, deleted or
not" because one paragraph needs one id. Enter at the start with the new break after the first was rejected: the text
would move to the new paragraph and lose its id and style.

Costs: characters at the head before the first break fall into the new paragraph when Enter at the start puts its
break before them. At the start of a later paragraph, a concurrent append to the end of the paragraph above shares the
new break's anchor and, with the smaller key, lands after it, in the new empty paragraph. When no break is visible, the
first break of the sequence may be an undone Enter's rather than the creating step's. Second opinion (Fable) agreed on
the reading rule, the fallback and the new break before the first.
