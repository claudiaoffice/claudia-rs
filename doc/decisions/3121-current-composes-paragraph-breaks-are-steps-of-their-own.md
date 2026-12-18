---
id: D3121
title: "A lock session holds words of the caret's paragraph only; an edit of a paragraph break is a step of its own"
status: current
applies-to: composes
date: 2026-12-17
round: "E18.3 composes: text, how typing in the browser maps onto a lock session (#1050)"
supersedes: []
superseded-by: []
---

# D3121 · A lock session holds words of the caret's paragraph only; an edit of a paragraph break is a step of its own

**The stretch.** A lock session's stretch is the n words on each side of the caret (the radius, D3028), cut to the text
of the caret's paragraph. So the character before the stretch, which the session also holds (D3068), is a character of
that paragraph or its own break. The lock never reaches beyond the caret's paragraph, and a session never holds a
paragraph break inside its stretch.

**Edits of a paragraph break.** An edit that puts in or takes away a paragraph break (U+2029, D3045) is not typed into
a session. The document host ends the live session, then makes the edit as one step of its own. It is checked for held
parts where it is made (D3065), so it is refused with `locked` where another device or another window holds a part it
touches. The edits are:

- *Enter* puts a break after the caret, and the caret goes after the new break.
- *Enter at a paragraph's very start* puts the new break before the paragraph's break (D3073):
  `replace_text { after: <the character before that break>, text: " " }`, at the head of the text for the first
  paragraph (D3122). The caret stays after the paragraph's break, so the text keeps its paragraph's id and style, and
  the new, empty paragraph is above.
- *Backspace at a paragraph's start* removes its break, which joins it to the paragraph above (D3034). At the start of
  the first paragraph it does nothing (D3073).
- *Delete at a paragraph's end* removes the next paragraph's break.
- *A selection across a break*, deleted or typed over, is removed in one step together with what is typed in its place.

Typing that follows goes on in a new session in the caret's paragraph. So no paragraph id is ever provisional (D3120),
and no preview holds a break, new or removed.

**Notes.** *Why.* It follows the owner's answer in the grilling of 2026-12-17 (Q9 of
`doc/specs/p2p-cut/one-device.feature`): the lock never reaches beyond the caret's paragraph. The end of one paragraph
and the start of the next can then be typed in at once, and Backspace at a paragraph's start may join it to a
paragraph whose end someone else holds. A session that held the break of its paragraph and the character before it,
as the first version of this decision said, held the last character of the paragraph above. Then neither of those
scenarios was possible. Agreed with the owner on 2026-12-18 (Taiga #1050).

A provisional paragraph id would have to be renamed in everything keyed by a paragraph: its layout, style, list item,
presence and the paragraph list itself. Re-keying a paragraph lays it out again, which may flicker (Fable). A preview
with breaks in it spans paragraphs.

*Costs.*

- A step per edit of a break: typing three paragraphs makes at least five steps, where sessions alone would make one
  per pause.
- An Enter typed and deleted again leaves a tombstone break, where a character typed and deleted inside a session leaves
  nothing. The owner accepted this (Q8 of the grilling of 2026-12-18).
- Enter at a paragraph's very start puts its break after the last character of the paragraph above. While another
  device or window holds the end of that paragraph, that Enter is refused, though the caret is not in the held words.
  This is D3073's cost of sharing that anchor, seen as a refusal. The owner accepted it for the cut, with no scenario
  (Q7); removing the refusal is Taiga #1105.
- An insert at the very head of the text goes after no character, so no claim holds it (`Footprint::meets`). Enter at
  the start of the first paragraph, a step at the head, is therefore never refused, even where a peer types at the head
  at the same time. The two breaks then merge in D3033's order. The owner agreed that no claim holds the head in the
  cut (Q4); Taiga #1089 is open for after it.

*Rejected.*

- Enter typed into the session like any character: new paragraphs with provisional ids, renamed at the release.
- Enter typed into the session, with the session ending right after it (this decision's first version): a session
  holding its paragraph's break needs the character before that break, in the paragraph above.
- A stretch of words across paragraphs.
- Fable's `add_paragraph_before { paragraph }` for Enter at a paragraph's start: `replace_text` with `after: null` at
  the head (D3122) says the same in the one typing method.

*Spike.* `spikes/typing-session/` makes Enter, Enter at a paragraph's start, Backspace at a start, Delete at an end
and a selection typed over across a break each as a step of its own, and keeps every session within one paragraph.

*What this asks of the next tasks.*

- The edits (#1052) lower an edit of a break into the end of the session and one step. They pick the stretch from
  `Sequence::paragraph_of`.
- The host's sessions (#1044) make that step after the session's result, and claim again when typing goes on.
- The web (#1055) draws such an edit at once, like any other (D3120), and refuses it before drawing where it shows the
  touched character as held.
