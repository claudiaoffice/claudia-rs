---
id: D3108
title: "What a composes window cannot do yet is shown, and says so when it is used"
status: undecided
applies-to: composes
date: 2026-12-23
round: "E18.2 the web UI opens a document from the Rust core, with history (slice 2)"
supersedes: []
superseded-by: []
---

# D3108 · What a composes window cannot do yet is shown, and says so when it is used

1. Menus, style bar and keys are those of the design, whether or not a command is built. A command that is not built shows
   the notice "This is not in this build yet." and changes nothing. It is not greyed for that reason, and no dialog opens
   that could do nothing.
2. Greying for another reason stays, such as Outdent outside a list.
3. What the window asks for by itself, on opening or drawing, never shows the notice: it gets an empty answer.
4. The two tables in `web/app/lib/protocol-4/not-built.ts` say which members are commands and which are such reads, and
   `BUILT_ACTIONS` says which menu entries are built. What gets built moves out of them.

**Notes.**

*Why.* The story asks for the real window now, with typing and history. The scenario "Ana uses a command that is not built
yet" says what she sees.

*Rejected.* (a) "This is not here yet." on greyed entries (`notYet`): greyed entries look as if they did not fit here.
(b) A `Proxy` answering for whatever is missing: the compiler could no longer say what is missing, and a read the window
makes by itself would show a notice nobody asked for.
