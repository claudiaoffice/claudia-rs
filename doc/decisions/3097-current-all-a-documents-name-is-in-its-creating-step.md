---
id: D3097
title: "A document's name is a register its creating step sets"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2: starting claudia and creating a text"
supersedes: []
superseded-by: []
---

# D3097 · A document's name is a register its creating step sets

What a person types as the document's name on the front page goes with protocol 4's `hello { create: true }` as
`name`. The creating step sets it as the register `name` of the document, after the first paragraph break, so that the
name travels with the document. The welcome gives it as `name`, empty when the document has none, beside its id in
`doc`.

White space around a name is dropped. An empty name sets nothing. One longer than 200 characters is refused with
`bad_request` (4400), and nothing is created; the same holds for the author's name (D3098).

Names need not be unique: the id says which document is meant (D3110). The front page lists names, and asks the person
to choose from the list when more than one document has the name they typed.

**Notes.** Agreed with the owner on 2026-12-23. *Rejected:* a name beside the document on each device: each device
would call it differently. The creating step's first dot is still the document's id, as a register uses no dot
(D3048). Once undo is served to windows (it is not yet), it must not take the creating step back, or the name would go
with it. Second opinion (Fable): agreed. Adds to D3111.

Changed in part by D3277 (2026-12-30): the name is in the document's cover, no longer in its creating step. A first copy shows the name it was offered with until somebody signs in.
