---
id: D3108
title: "What a document window cannot do yet says so when it is used, and the menus follow the context as designed"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2 the web UI opens a document from the Rust core, with history (slice 2)"
supersedes: []
superseded-by: []
---

# D3108 · What a document window cannot do yet says so when it is used, and the menus follow the context as designed

1. The menus follow the context by the rules of the menu definition (`fits` in `web/app/lib/menus.generated.ts`, judged in
   `web/app/lib/fits/`). Whether a command is built never hides or greys an entry.
2. Someone who chooses an entry that is not built, or uses its key or button, gets the notice "This is not in this build
   yet.", and nothing changes. No dialog opens that could do nothing.
3. What the window asks for by itself, on opening or drawing, never shows the notice: it gets an empty answer.
4. Each shared module of a window's session says which commands it does, so a command that gets built works in every app
   that has it.

**Notes.**

*Why.* The story asks for the real window now, with typing and history. The scenario "Ana uses a command that is not built
yet" says what she sees.

*Rejected.* (a) "This is not here yet." on greyed entries (`notYet`): greyed entries look as if they did not fit here.
(b) A `Proxy` answering for whatever is missing: the compiler could no longer say what is missing, and a read the window
makes by itself would show a notice nobody asked for. (c) Leaving out what is not built: the designed
menus could not be seen while claudia is being built.

*Today.* Each module names its menu actions in `actions` (`WindowFeature`, since #1255), and the tables in `not-built.ts` and
`composes-not-built.ts` (`web/app/lib/protocol-4/`) say which members are commands and which are reads. Undo is an exception to
point 1: composes always offers it, so that it can say that it is not built. That ends when Undo is built.

Written on 2026-12-23 for composes alone. Agreed by the owner on 2026-12-30, reworded for all three apps: the owner wants the
menus that follow the context, which come from the Python version, kept as they are.
