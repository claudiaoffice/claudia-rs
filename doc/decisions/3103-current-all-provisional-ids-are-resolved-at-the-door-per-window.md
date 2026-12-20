---
id: D3103
title: "Provisional ids are resolved at the document host's door, per window, and named in runs"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 M2: lock sessions in the document host (#1044)"
supersedes: []
superseded-by: []
---

# D3103 · Provisional ids are resolved at the document host's door, per window, and named in runs

The document host counts the lock sessions of its opening (k of `~k:n`, D3120) and resolves every character a window
names before anything else, at its provisional id door (`ProvisionalIdDoor`,
`host/document_host/sessions/provisional_id_door.rs`):

- a real id is its dot;
- `~k:n` of the live session, named by the window it belongs to, is the session's local number n;
- `~k:n` of a session of that window that ended is the dot it became, until the window names an id of a later session;
- any other is `not_found`: another window's provisional id, one typed and deleted again, one never made.

Resolving changes nothing: the names of a window's earlier sessions are forgotten only once a request naming a later
one is taken in (an edit made, or a `look`), so that an edit refused forgets no names.

When a session ends, its window gets `WindowEvent::Named { session, names }`, the names as runs (`ProvisionalName {
from, to, count }`, protocol 4's `named` entries): consecutive local numbers that became consecutive dots of one
opening. A window that detaches is forgotten with its names. The answer's caret is named the same way.

**Notes.** D3120 says what the provisional id door does; this decision says how long the names are kept and where. Keeping every
ended session of a window until it names a later one is what D3120 asks; with one edit on its way at a time, the list
holds one or two sessions. `WindowCharId`, `ProvisionalId` and `ProvisionalName` are the skeleton's names (§3.1).

Agreed by the owner on 2026-12-19, as written (decisions review).
