---
id: D3304
title: "Every command but typing takes one way through the document host"
status: current
applies-to: all
date: 2026-12-30
round: "E18.15 Text, tables and slides on one device (Taiga #1253)"
supersedes: []
superseded-by: []
---

# D3304 · Every command but typing takes one way through the document host

1. A command that changes a document goes one way through the document host, whichever app or part it belongs to: the host
   checks the person's rights and whether someone else holds what the command touches, stores the change as a step, and tells
   the windows, the history and the other devices.
2. What is special about a command is one function, its *lowering function*. It turns the content of the document into the
   primitives of the step, or refuses with a reason. It lives in the crate of the part or app it belongs to.
3. A command first ends the typing going on in its window's document, so that it sees every word typed. An edit of a paragraph
   break does so already (D3121).
4. Typing keeps its own way, since its preview shows others each letter before a step is stored (D3120).
5. The way is built with the first command that needs it, probably a style (E18.4) or *New Slide* (E18.6).

**Notes.**

*Why.* Today only typing changes a document. Each further command would need its own way through about six places, and that
again for each app.

*Rejected.* (a) Building it in E18.15: with no command to run, it would be code nobody uses. (b) A way for each command, as
typing has.

*Cost.* A command chosen while typing splits the typing in the history, and gives up the claim for a moment, so that someone
else can take the spot.

*Open.* A command that adds a thing and sets its properties in one step has to know the new thing's id beforehand, which
`Replica` does not tell yet. The open point "Adding a command takes too many places" stays until the way is built.

Agreed by the owner on 2026-12-30.
