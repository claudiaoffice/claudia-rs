---
id: D3089
title: "The composes window takes an interface of its session, which the device session implements on protocol 4"
status: undecided
applies-to: composes
date: 2026-12-23
round: "E18.2 the web UI opens a document from the Rust core, with history (slice 2)"
supersedes: []
superseded-by: []
---

# D3089 · The composes window takes an interface of its session

1. The components of the composes window, the frame around it and their dialogs name `ComposesWindowSession` or
   `DocumentWindowSession` (`web/app/lib/window-session.ts`), interfaces grouped by what they are for, and never a class.
2. `DeviceComposesSession` implements `ComposesWindowSession` on protocol 4 and uses nothing of protocol 3.
3. The state the components draw (`TextState`) is computed from what the features of the device session keep. Nothing is
   kept twice; the caret in particular is kept once, in `TextView`.
4. `ParagraphPlaces` alone turns the places of the editor (a paragraph's key and UTF-16 units) into the text view's (drawn
   characters) and back.

**Notes.**

*Why.* The components were typed by protocol 3's `TextSession`, so the window as designed could not open on a claudia
device. An interface lets the same components serve both until protocol 3 is removed.

*Rejected.* (a) A subclass of `TextSession` on protocol 4: it would carry protocol 3's replica and queue along.
(b) New components for the device: the designed window would exist twice.

*Follows.* What protocol 3's session has no value for (the bar's words, others' marks, the notes) are optional fields of the
state. They become required when protocol 3 goes.
