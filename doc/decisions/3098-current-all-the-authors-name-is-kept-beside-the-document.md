---
id: D3098
title: "The author's name in a document is the one they typed creating it, kept beside the document"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2: starting claudia and creating a text"
supersedes: []
superseded-by: []
---

# D3098 · The author's name in a document is the one they typed creating it, kept beside the document

The `user` of a `hello { create: true }` is the author's name in the new document. It is kept in the document's
folder, as `name` in `author.toml` beside the author id (D3082), and not in the document. The welcome, the author's
own windows and the presence other devices are sent use it. A document with no such name (one from another device, or
one created with an empty name) uses `--author-name`, else the settings' `author_name` (D3085).

A `hello` that opens a document does not change the name: every window of a device is its author's (D3086).

**Notes.** Agreed with the owner on 2026-12-23. A name written into the document could never be taken out of its
history, so how others learn it while its author is away is left to Taiga #1081. An older program refuses an
`author.toml` with a `name`; none is released. Second opinion (Fable), who found that dropping the setting would leave
a device nameless until its author types. Supersedes D3105 in part.

Superseded in part, 2026-12-26, by D3197: a document keeps its users' names in its people records, for good. That the
author's name is the one they typed creating the document stands.
