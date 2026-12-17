# 11 · Paragraphs

## The problem

A compose document is paragraphs, and a paragraph carries things: a style, comments, a lock. Those need an id that
stays put while people type. The text of chapter 2 is one flat sequence of characters, though. Where is a paragraph in
it, and what is its id?

Then the edge cases, which concurrent editing makes common:

- Ana's new compose has one empty paragraph. Ben types "x" at the very head of the text, before anything. Which
  paragraph is "x" in?
- Ana deletes the whole first paragraph while Ben types into it. Where does Ben's text belong now?
- Ana undoes the step that created the document. Is there still a paragraph?

## What the kernel does

### A paragraph break is a character

A **paragraph break** is the character U+2029 (PARAGRAPH SEPARATOR) in the text's sequence, named by its dot like any
other character (D3045). Here it is written `¶`. A paragraph is its break and the characters after it, up to the next
break: the break stands at the **start** of its paragraph, and its dot is the paragraph's id.

Enter inserts a break. Worked through (`enter_inserts_a_paragraph_break_whose_dot_is_the_new_paragraph` in
`tests/text.rs`):

```
text   ¶  o  n  e  t  w  o            one paragraph, id A1
dots   A1 A2 A3 A4 A5 A6 A7

Enter after "one" (after A4): step A8 inserts ¶

text   ¶  o  n  e  ¶  t  w  o         two paragraphs: A1 "one", A8 "two"
dots   A1 A2 A3 A4 A8 A5 A6 A7
```

The paragraph "two" has the new id `A8`; "one" keeps `A1`, with its style and comments.

### Joining two paragraphs deletes a break

Backspace at the start of a paragraph, or Delete at the end of the one before, joins them: it deletes the second
paragraph's break, which stays as a tombstone (D3034, D3045). What was keyed to that paragraph (its style, a property
Ben set at the same moment) stays on the tombstone, in the history, and undoing the join brings the break back with all
of it (`joining_paragraphs_deletes_a_break_and_keeps_it_as_a_tombstone`; chapter 6 for why this is no crossing).

The joined paragraph keeps the first paragraph's properties, since its break is the first one.

### A new compose holds one break

The creating step of a compose inserts the first break into its body (D3055). The app puts it there, not the kernel:
the kernel knows no app's keys (chapter 5). A new document therefore holds one empty paragraph.

### Whose paragraph: the reading rule

`Sequence::paragraph_of(dot)` answers which paragraph a character belongs to (D3073):

> A character belongs to the paragraph of the nearest **visible** break at or before it. Characters before the first
> visible break belong to the first visible break's paragraph. In a text where no break is visible, every character
> belongs to the first break of the sequence, a tombstone. A text that never held a break has no paragraphs.

A deleted character belongs to the paragraph where it stands. The rule only reads the sequence: the kernel changes
nothing and refuses nothing for it, so every replica that holds the same characters gives each one the same
paragraph.

Worked through on the three problems, each a test in `tests/paragraphs.rs`. In each, Ana created the compose, so its
first break is `A1`.

**Typing at the head** (`characters_inserted_at_the_head_belong_to_the_first_paragraph`):

1. Ana types "ab" after the break (`A2`–`A3`), stamped 2.
2. At the same moment Ben inserts "x" at the very start of the text (`after: none`), stamped 2.
3. An insert at the start goes in front of every chunk there with a smaller stamp (chapter 2). The break's chunk is
   stamped 1 (the creating step), so Ben's "x" lands before it: "x¶ab".
4. "x" stands before the first visible break, so it belongs to `A1`'s paragraph, like "ab".

**The first paragraph deleted while someone types in it**
(`text_typed_into_a_first_paragraph_deleted_at_once_belongs_to_the_next`):

```
text   ¶  a  b  ¶  c  d
dots   A1 A2 A3 A4 A5 A6
```

1. Ana deletes `A1`–`A3`, the first paragraph and its break.
2. At the same moment Ben types "x" after the "a" (`A2`).
3. Both end with "x¶cd". The first break is a tombstone; "x" stands before the first visible break, `A4`, so it
   belongs to `A4`'s paragraph. Ben's text went on into the next paragraph, as it does after joining.

**No break visible** (`when_no_break_is_visible_the_text_belongs_to_the_first_break`):

1. Ana undoes the creating step. It is on her undo stack like any step (chapter 7), so the undo deletes the first
   break.
2. At the same moment Ben types "hi" after the break.
3. Both show "hi", with no visible break. Every character belongs to `A1`, a tombstone. The paragraph keeps its id,
   and its style and comments with it.

### Enter at the very start

The rule fits how the app should place a new break when Enter is pressed at the start of a paragraph: **before** that
paragraph's break, so the new, empty paragraph comes above and the text keeps its paragraph's id. For the first
paragraph that means at the head of the text (`enter_at_the_start_with_the_new_break_before_the_first_keeps_the_texts_paragraph`):

```
before   ¶  a  b          "ab" in paragraph A1
         A1 A2 A3

Enter at the start: insert ¶ at the head (step A4)

after    ¶  ¶  a  b       an empty paragraph A4 above; "ab" still in A1
         A4 A1 A2 A3
```

Backspace at the very start of the first paragraph does nothing. Typing at the start of a paragraph goes after its
break (`after: Some(break)`); `after: none` is only for Enter at the start of the first paragraph, so the head stays
empty in ordinary use. These are the app's to build (E18.3).

## Why this way

**A paragraph as an element of its own.** A second kind of element in the sequence would need a second type for little
gain. A break that is a character keeps the sequence all characters, and a U+2029 pasted or sent by another device
means exactly what it is (D3045).

**A break at the end of its paragraph**, as Word keeps its paragraph mark. The owner approved the break at the start
(D3045), together with the creating step of a compose inserting the first one.

**An invariant the kernel enforces:** "the text always starts with a break", refusing steps that delete the first break
or insert before it. Which break is first depends on what each replica has seen, and a refusal must be the same on
every replica. The insert at the head is exactly what Enter at the start needs, and undo deletes the first break anyway
(D3073).

**The first break of the sequence always counting, visible or not.** Then Ben's "x", typed into a first paragraph
deleted at once, would form a paragraph whose break is gone, instead of going on into the next paragraph as it does
after joining (D3073).

**No paragraph at all when no break is visible.** The text is still shown as one paragraph and needs an id. And "the
nearest break, deleted or not" would give one visible paragraph several ids (D3073).

**Enter at the start putting the new break after the first.** The text would move into the new paragraph and lose its
id and style (D3073).

**What it costs.** Characters at the head, before the first break, fall into the new paragraph when Enter at the start
puts its break before them. At the start of a later paragraph, a concurrent append to the end of the paragraph above
shares the new break's anchor and, with the smaller stamp, lands after it, in the new empty paragraph. And when no
break is visible, the first break of the sequence may be an undone Enter's rather than the creating step's (D3073).

## Decisions and tests

- D3034: joining paragraphs deletes a break, kept as a tombstone; no crossing.
- D3045: the paragraph break is U+2029 in the text's sequence, at the start of its paragraph.
- D3055: the creating step of a compose holds the first break; the app puts it there.
- D3073: characters before the first visible break belong to its paragraph: a rule of reading.
- Tests: `tests/paragraphs.rs` (each case above, and a property test that every character has one paragraph on both
  replicas after any typing and deleting), `tests/text.rs` (Enter, joining).
- Still open: reading a character's paragraph in one step per tree level instead of a walk (Taiga #1075, M3).
