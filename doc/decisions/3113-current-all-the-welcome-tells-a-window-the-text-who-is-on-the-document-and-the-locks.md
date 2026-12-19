---
id: D3113
title: "The welcome tells a window main's text as its author reads it, who is on the document, the locks, and whether it is connected"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: create and open a document (#1046)"
supersedes: []
superseded-by: []
---

# D3113 · The welcome tells a window main's text as its author reads it, who is on the document, the locks, and whether it is connected

When a window attaches, its document host answers with the welcome (`Welcome`, in `Attached`), at the document host's
level; the window turns it into protocol 4's welcome (Taiga #1042, #1053):

- `paragraphs`: main's text (D3111) as the device's author reads it, their own steps hidden behind someone's claim
  shown where the release will put them (D3075), in paragraphs of text chunks (D3124). A document with no creating
  step yet has none.
- `present`: who is on the document now. The device's author, with their opening and every window attached, this one
  included. Other devices' authors come with their presence (Taiga #1061).
- `locks`: every claim on main neither released nor lost, with its id, its author and the ids it covers. To a window
  that has just attached, each is someone else's: another device's, or a lock session of one of this device's other
  windows. So the list is not filtered.
- `connected`: whether one of the document's connections has caught up (D3164); `false` until connections are built
  (Taiga #1059, #1063).

The document's id is told by `documents`, which keys the document by it (`AttachedWindow::document`), not by the
document host.

**Notes.** The design skeleton's `Attached` (§3.1) has `text: ShownText`, `place` and the author's name and colour.
`paragraphs` stands in for `text` until the text each window is shown comes (Taiga #1053, Q4), named apart so that
#1053 replaces it without a clash; the place is #1063's, the name and colour #1042's. *Rejected: refusing to welcome a
window to a document with no creating step*: the tests of #1043 open empty stores, and a first replica (Taiga #1062)
welcomes its windows only once caught up, which that task decides. The words follow the glossary: a lock, not "held
words" (the glossary's *avoid* for a lock is "hold"); an author present, as people are users and authors. Second
opinion (Fable): agreed; it pointed out that the claims include this opening's own, which is right for a window that
has just attached. Taiga #1046.

Agreed by the owner on 2026-12-19, as written (decisions review).
