---
id: D3121
title: "Enter ends the lock session, and a session holds words of one paragraph with its break"
status: undecided
applies-to: composes
date: 2026-12-17
round: "E18.3 composes: text, how typing in the browser maps onto a lock session (#1050)"
supersedes: []
superseded-by: []
---

# D3121 · Enter ends the lock session, and a session holds words of one paragraph with its break

**Enter** types a paragraph break (U+2029, D3045) into the lock session, and the session ends right after the request
that typed it. Its result is made and released, so the new paragraph's id is real at once and no paragraph id is ever
provisional (D3120). The next keystroke claims anew, in the new paragraph.

**The stretch.** A session's stretch is the n words on each side of the caret (the radius, D3028), cut to the caret's
paragraph, with that paragraph's break. So the session also holds the character before the break, the last of the
paragraph above (D3068). Enter and Backspace at the paragraph's start then stay inside it.

**At a paragraph's start:**

- *Enter* puts the new break before the paragraph's break (D3073), typed after the character before that break:
  `replace_text { after: <the character before the break>, text: " " }`. The caret stays after the paragraph's
  break, so the text keeps its paragraph's id and style, and the new, empty paragraph is above.
- *Backspace* removes the paragraph's break, a kept character of the session:
  `replace_text { after: <the character before it>, remove: { from: <break>, to: <break> }, text: "" }`. That joins the
  paragraph to the one above (D3034). At the start of the first paragraph it does nothing (D3073).

**A selection** across paragraphs claims the paragraphs it touches.

**Notes.** *Why end at Enter.* A provisional paragraph id would have to be renamed in everything keyed by a paragraph:
its layout, style, list item, presence and the paragraph list itself. Re-keying a paragraph lays it out again, which may
flicker (Fable). Ending at Enter also means a preview never holds a new break. It may lack its own break, when
Backspace joined the paragraph to the one above. *Why one paragraph.* The preview of a stretch stays in one paragraph.
Words alone can end a stretch just before a paragraph's break: Enter at that paragraph's start then falls outside the
stretch, which the spike first did, and a stretch at the head of the text was empty and claimed nothing.

*Costs.*

- A step per paragraph typed.
- An Enter typed and deleted again leaves a tombstone break, where a character typed and deleted inside a session
  leaves nothing.
- An insert at the very head of the text goes after no character, so no claim holds it (`Footprint::meets`). Enter at
  the start of the first paragraph is therefore not kept from a peer who types at the head at the same time. The two
  breaks then merge in D3033's order.

*Rejected.*

- Enter typed into the session like any character: new paragraphs with provisional ids, renamed at the release.
- A stretch of words across paragraphs.
- Fable's `add_paragraph_before { paragraph }` for Enter at a paragraph's start: `replace_text` with `after: null` at
  the head (D3122) says the same in the one typing method.

*Spike.* `spikes/typing-session/` does all four cases at a paragraph's start: Enter and Backspace there, both at the
first paragraph too. What this asks of the edits (#1052) and the host's sessions (#1044): ending at a break, the
paragraph-bound stretch from `Sequence::paragraph_of`, and claiming again when a selection leaves the stretch.
