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

**Notes.** *Why.* D3123 says a text anchor stays at its character's tombstone, and that nothing is rewritten. The
window cannot keep a place there: it does not hold the tombstone, so it cannot draw the place or count an offset for it.
Keeping the gone id and asking the device where it is would add a request per delete. For a provisional id the device
could not even answer: one typed and deleted again is `not_found` (D3120). What is drawn is the same either way; the
two differ only when the deleted character comes back (an undo), where the device's text anchor would return after it
and the window's stays before it. The device's own text anchors (presence, locks) keep D3123's rule; only the
window's places move.

*Rejected.* Keeping the gone id and drawing the place at the nearest visible character before it, rewriting nothing
(close to D3123, but the window then sends a request after a character it does not hold, and every later lookup has to
walk back again). Moving places per operation, which moves a place wrongly when one change deletes and inserts.

*Cost.* A caret after a character someone else deleted and then revived (undo) is drawn before the revived character,
not after it. Undo is not in the cut (#1023).

*Second opinion (Fable).* Agreed for the cut, decided per batch rather than per operation, and asked that it be put to
the owner, since it departs from D3123's wording, not silently.
