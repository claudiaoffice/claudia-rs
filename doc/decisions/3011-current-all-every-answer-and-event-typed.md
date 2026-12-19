---
id: D3011
title: "Every answer and every event has a declared type"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 1: the rules"
supersedes: []
superseded-by: []
---

# D3011 · Every answer and every event has a declared type

Every method declares the type of its `result`, and every event the type of its `data`; nothing is "the app's own
words". Events are a closed set of tagged types (`{"event": "text", "data": {...}}` has one shape, known in advance).
Text events are id operations already placed by the core: insert a text chunk after a visible character, delete id
ranges, insert or delete a paragraph break (transition plan, "Changes for id-based commands"); the client mirrors
visible text and holds no tombstones.

An event caused by a request of this connection carries `cause`, the request's `id`, so a client recognises its own
edits without comparing offsets.

**Notes.** 278 of 286 answers and 56 of 60 events have no declared shape in protocol 3, and the web casts what it cannot
check (about 40 casts, 81 `request<T>` calls asserting their own type). With one typed source, both sides are generated
from it and cannot drift. The request `id` is enough as `cause`; no token of the client's own (agreed with the owner, 2026-12-15). Rule R7 of `doc/protocol/protocol-4.md`; agreed with the owner, 2026-12-15.

Amended 2026-12-19 with the owner's agreement (Taiga #1113), wording only: protocol 4's run became the text chunk,
and the paragraph marker the paragraph break (D3135).
