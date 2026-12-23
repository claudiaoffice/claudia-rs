---
id: D3111
title: "A compose's text is the document's text \"body\", and creating the document puts its first paragraph break in it"
status: current
applies-to: composes
date: 2026-12-19
round: "E18.2 Server shell: create and open a document (#1046)"
supersedes: []
superseded-by: []
---

# D3111 · A compose's text is the document's text "body", and creating the document puts its first paragraph break in it

The text a compose's windows read and type in is the document's sequence of characters named `body`
(`Key::of_document("body")`, D3046). The creating step of a new compose inserts one paragraph break into it, after
nothing (D3045, D3055), so that the text starts with its first paragraph, whose id is the creating step's dot.

**Notes.** The kernel inserts nothing itself (D3055): what a new document holds is the domain's to lower. The key was
left to this task by #1044. Should a compose gain several texts (headers, footnotes), each gets a key of its own and
this one stays the body's. The key lives in one place, `host::document_host::creating`; it moves to `claudia-composes`
when a second user outside the document host needs it. Second opinion (Fable): no objection. Taiga #1046.

Amended and agreed by the owner on 2026-12-19 (decisions review): #1046 proposed the key `text`, which `claudia-server`,
its tests and the end-to-end seed used, and rejected `body`, which the tests of `claudia-core` and `claudia-composes`
use. The owner chose `body` ("Use 'body' instead"), while no real document exists yet, as renaming a key later changes
stored steps. The code still keys the text `text` until Taiga #1185.

Extended, 2026-12-23, by D3097: the creating step also sets the document's name.
