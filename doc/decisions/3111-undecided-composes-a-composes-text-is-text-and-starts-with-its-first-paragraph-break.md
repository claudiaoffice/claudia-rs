---
id: D3111
title: "A compose's text is the document's text \"text\", and creating the document puts its first paragraph break in it"
status: undecided
applies-to: composes
date: 2026-12-19
round: "E18.2 Server shell: create and open a document (#1046)"
supersedes: []
superseded-by: []
---

# D3111 · A compose's text is the document's text "text", and creating the document puts its first paragraph break in it

The text a compose's windows read and type in is the document's sequence of characters named `text`
(`Key::of_document("text")`, D3046). The creating step of a new compose inserts one paragraph break into it, after
nothing (D3045, D3055), so that the text starts with its first paragraph, whose id is the creating step's dot.

**Notes.** The kernel inserts nothing itself (D3055): what a new document holds is the domain's to lower. The key was
left to this task by #1044, which types in `text`; the tests of `claudia-server` and the end-to-end seed `greeting`
use `text` too. *Rejected: `body`*, which the tests of `claudia-core` and `claudia-composes` use: no file the program
writes holds it. Should a compose gain several
texts (headers, footnotes), each gets a key of its own and this one stays the body's. The key lives in one function,
`host::document_host::creating::text`; it moves to `claudia-composes` when a second user outside the document host
needs it. Second opinion (Fable): no objection. Taiga #1046.
