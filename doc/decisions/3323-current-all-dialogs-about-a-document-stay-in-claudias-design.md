---
id: D3323
title: "The system draws windows, menus and file dialogs; dialogs about a document stay in claudia's design"
status: current
applies-to: all
date: 2026-12-30
round: "E18.12 The Linux desktop client (Taiga #997)"
supersedes: []
superseded-by: []
---

# D3323 · The system draws windows, menus and file dialogs; dialogs about a document stay in claudia's design

| Drawn by the system, on Linux by GNOME | Drawn by the page, as in the browser |
| --- | --- |
| The window, its header bar, the menu bar | The document, its toolbar and panels |
| Choosing a file, saving one | Share, Send, Export, Styles and every other dialog about a document |
| Starting, not being able to start, running on | Context menus |

**Notes.**

*Why.* The glossary draws the line already: a *native dialog* is the system's, a *modal dialog* and a *floating panel* have claudia's design. Dialogs about a document
are the same in both clients, and are built once.

*Rejected.* Native dialogs for Share, Export and the others: each would be built once for the browser and once more for every system.

The design is in `doc/notes/e18-12-architecture.md`. Agreed by the owner on 2026-12-30.
