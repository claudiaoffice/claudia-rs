---
id: D3300
title: "The core goes by what is in a document, never by its app"
status: current
applies-to: all
date: 2026-12-30
round: "E18.15 Text, tables and slides on one device (Taiga #1253)"
supersedes: []
superseded-by: []
---

# D3300 · The core goes by what is in a document, never by its app

1. A document is made of pieces: a text body, a slide or a sheet. Today every document holds the pieces of one app only.
2. All code belongs to exactly one of three kinds:

   | Kind | Examples |
   | --- | --- |
   | For every document | opening, syncing, sharing, people, history, the window frame, the File menu |
   | A shared part | text, styles, objects, tables |
   | One kind of piece | sections and pages; slides and layouts; sheets and formulas |

3. The core goes by what is in a document and never asks for its app. The app matters only when a document is created, listed
   and first opened.
4. Each shared part is a crate of its own.

**Notes.**

*Why.* The move to the Rust core had tied the document list, the welcome of a window and the document host to composes. What
all three apps have is to be built once. It also leaves room for documents that mix text, slides and sheets, an idea of the
owner's for later, without building anything for it now.

*Rejected.* (a) A document belongs to one app for good and the core may ask which: shared functions would keep growing special
cases for each app. (b) A document host for each app: the three would share everything but their names. (c) One crate for
everything shared.

*Follows.* Text moves out of `claudia-composes` into a crate of its own (Taiga #1257). "Piece" and "shared part" are working
words: the glossary uses "part" for the sealed parts of a document. Proper names are agreed with the owner before they are in
code. The design is in `doc/notes/three-apps-architecture.md`.

Agreed by the owner on 2026-12-30; point 4 already on 2026-12-19 (Taiga #1146).
