---
id: D3109
title: "The history says what a step did as a typed description, and the window puts it into words"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2 the web UI opens a document from the Rust core, with history (slice 3)"
supersedes: []
superseded-by: []
---

# D3109 · The history says what a step did as a typed description, and the window puts it into words

1. In protocol 4, a `LogEntry` and a `command` event carry `description`, a tagged type: `created`, `typed { words }`,
   `deleted { words }`, `replaced { deleted, typed }`, `new_paragraph`, `joined_paragraphs`, `merged` and `other`. It takes
   the place of `label` and `summary`, and `LogEntry` loses `kind`.
2. The words are at most 40 characters from the start, with `cut` where there were more. A paragraph break among them reads
   as a space.
3. The device reads the description from the step and the characters of the text, deleted ones included, each time it is
   asked. Nothing is stored for it.
4. The window says it in the person's language: `typed “Hello world”`.
5. `author` is null for a person whose name is not known here (D3130). Before, null meant claudia.
6. An app adds its own kinds as its steps come to the Rust core.

**Notes.**

*Why.* That the protocol carries typed descriptions with at most 40 characters of words, and not English sentences, was
agreed with the owner for this story on 2026-12-23. The names of the kinds, and points 3 and 5, were not discussed. A
sentence from the device would have the language of the device, and a second window may have another. It follows D3011: a
declared type for every answer.

*Rejected.* (a) `label` and `summary` as in protocol 3: finished English sentences. (b) The step's primitives: the window
holds no tombstones, so it cannot say which words were deleted. (c) Storing the description in the step: it would be in the
file and on every device for good, and says nothing the step does not.

*Second opinion (Fable).* Agreed, and asked for `cut` as a field of its own instead of an ellipsis in the text.

*Limits.* Words put in at several places by one step are told one after the other. An undo is `other` until undo is built.

Agreed by the owner on 2026-12-23, as written.
