---
id: D3089
title: "A document window takes an interface of its session, which the device session implements on protocol 4"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2 the web UI opens a document from the Rust core, with history (slice 2)"
supersedes: []
superseded-by: []
---

# D3089 · A document window takes an interface of its session

1. The components of a document window, the frame around it and their dialogs name the interface they need, and never a
   class. What every document can do is described once, in `DocumentWindowSession` (`web/app/lib/window-session.ts`),
   grouped by what it is for. Each app adds only its own, as `ComposesWindowSession` does.
2. On a claudia device the session of a window implements its interface on protocol 4 and uses nothing of protocol 3.
3. Nothing is kept twice. The state the components draw (`TextState` in composes) is computed from what the features of the
   device session keep. In a text the caret is kept once, in `TextView`.
4. Where a window shows text, `ParagraphPlaces` alone turns the places of the editor (a paragraph's key and UTF-16 units)
   into the text view's (drawn characters) and back. This holds for the text on a slide too.

**Notes.**

*Why.* The components were typed by protocol 3's `TextSession`, so the window as designed could not open on a claudia
device. An interface lets the same components serve both until protocol 3 is removed.

*Rejected.* (a) A subclass of `TextSession` on protocol 4: it would carry protocol 3's replica and queue along.
(b) New components for the device: the designed window would exist twice.

*Follows.* What protocol 3's session has no value for (the bar's words, others' marks, the notes) are optional fields of the
state. They become required when protocol 3 goes.
The views of slides and sheets still take protocol 3's sessions. They move over with E18.6 and E18.7.

Written on 2026-12-23 for composes alone. Agreed by the owner on 2026-12-30, reworded for all three apps.
