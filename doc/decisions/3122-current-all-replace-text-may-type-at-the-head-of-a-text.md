---
id: D3122
title: "replace_text may put text at the head of a text: after is a character id or null"
status: current
applies-to: all
date: 2026-12-17
round: "E18.3 composes: text, how typing in the browser maps onto a lock session (#1050)"
supersedes: []
superseded-by: []
---

# D3122 · replace_text may put text at the head of a text: after is a character id or null

Protocol 4's `replace_text` takes `after: CharId | null`: null puts the text at the head of the text, before its first
character. Its answer's `cursor` is null when no text was put in and `after` was null. The kernel's insert already takes
"after nothing" (`Primitive::Insert { after: None }`); only the protocol cannot say it.

**Notes.** *Why.* D3073 makes Enter at the very start of the first paragraph put the new break at the head of the text,
before the first break, so that the text keeps its paragraph's id and style. It is a step of its own, like every edit of
a break (D3121). With `after: CharId` alone that cannot be sent; no claim holds the head (D3121's costs). The spike
(`spikes/typing-session/`) sends `after: null` for it. *Rejected:* `add_paragraph_before { paragraph }` (Fable's
suggestion), a second method for what `replace_text` says with one more value, against M3 answer 2 of protocol 4
(`replace_text` stays one method). *Cost:* a nullable field in the generated types; a client must not send null where it
means "the start of a paragraph", which is after its break. For #1053. Agreed with the owner on 2026-12-18 (Taiga
#1050).

Superseded in part, 2026-12-30, by D3302: `null` is gone; the head of a text is `{ head: TextId }`. That `replace_text` may put
text at the head of a text stands. The code follows with Taiga #1257.
