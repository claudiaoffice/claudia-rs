---
id: D3131
title: "The window moves a place off a character others deleted, to the nearest one before it that stays"
status: undecided
applies-to: composes
date: 2026-12-19
round: "E18.3 composes: text, the web's text view on protocol 4 (#1055)"
supersedes: []
superseded-by: []
---

# D3131 · The window moves a place off a character others deleted, to the nearest one before it that stays

The composes window holds no tombstones (protocol 4 §3e: a paragraph's visible characters only). When a `text` event
deletes a character that one of the window's places is right after (its caret, its selection's other end, or the
`after` of an edit not answered yet), the window moves that place to the nearest character before it, in the text as it
was, that the change leaves standing, or to the head of the text. It decides this once per `text` event, after all its
operations, so a change that deletes and puts in at once never moves a place wrongly. A removal not answered yet
shrinks to its first and last characters that still stand; one left with nothing to remove and no text is dropped.

**Notes.** *Why.* D3123 says a text anchor stays at its character's tombstone, that nothing is rewritten, and that the
nearest visible character before it is never stored in the text anchor. The window stores that character instead: it
holds no tombstones, so it can neither draw a place at one nor tell where a later insert stands against one. The device's
own text anchors (presence, locks) keep D3123's rule; only the window's places move. For an edit's `after`, the device
does the same move itself when it types into a session (`visible_after` in `claudia-composes`' typing), so only the caret
and the selection's other end differ from D3123, and `look` then tells the others the place the window draws.

*Where the two differ.*

- *The deleted character comes back* (an undo revives it under its own id): D3123's caret is right after it again; the
  window's stays before it.
- *Someone replaces the character before the caret.* The caret is at the end of "Hi ", after the space; Ben selects the
  space and types Z. His edit removes the space and puts Z after "i", and Z, newer than the space, stands before its
  tombstone (the kernel's order: a newer insert at one place comes first). D3123's caret, after the tombstone, is after
  Z: "Hi Z|". The window's caret moved to "i" and is before Z: "Hi|Z". Had Z been typed after the space by someone who
  had not seen the delete, it would stand after the tombstone, and both carets would be before it; the window gets the
  same event, an insert after "i", in both cases, so it cannot tell them apart.

*The options.*

- **A. Move the place** to the nearest character before it that stays, as above. Every place is a character the
  window draws, so drawing, `look` and `replace_text` need nothing more. Nothing is on the wire or stored: it is the
  window's memory only.
- **B. Keep the gone id with the place** (`{ id, shownAfter }`): draw the place at `shownAfter`, the nearest visible
  character before, and send `id` in `look` and `replace_text`, which the device resolves at the tombstone (D3123).
  When an insert brings `id` back (an undo), the place snaps back after it. `shownAfter` itself must be moved when its
  character goes, so B holds all of A's code, and a provisional id typed and deleted again is `not_found` (D3120), so
  those fall back to A anyway. About 50–80 lines and their tests, in every function that takes a place as drawn. B
  still does not follow D3123 in the replace case: from "insert after i" the window cannot tell on which side of the
  remembered tombstone Z stands. That needs protocol 4 to name the insert's true neighbour, or the device to answer
  where the caret is, or a request per such insert.

*Rejected.* Moving places per operation of a `text` event, which moves a place wrongly when one change deletes and
inserts.

*Cost.* In both cases above the window's caret ends before a character where D3123 would put it after: an undo that
revives the character before the caret (undo is not in the cut, #1023), and a replacement of the character before the
caret by someone else (it is in the cut: two windows, or two devices). The person sees the caret on the other side of
the new character and moves it.

*Second opinion (Fable).* For the cut, A, with these corrections, which are taken: the two differ in the replace case
too, not only on an undo, and the reason against keeping the gone id is the insert that cannot be placed against a
remembered tombstone and the provisional ids that are `not_found`, not the request after a character the window does
not hold (the device resolves those). A is cheaper to reverse: it lives in the window's memory only, and B's
`{ id, shownAfter }` can be added on top of it later. Following D3123 exactly (the snap-back, and a protocol answer for
the replace case) is deferred work, linked to #1023. The owner chooses (the coordinator, 2026-12-19).
