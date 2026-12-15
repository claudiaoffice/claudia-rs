# Protocol 4: the protocol between the core and its clients

**Status: draft, part 1 of 3, for the owner's review.** Protocol 4 is what the Rust core speaks to the web UI and the
desktop shells. It is protocol 3 of the Python server (`doc/transition/3-claudia-protocol-3.json`, frozen at 52af93e)
changed where the peer-to-peer design (`doc/transition/1-claudia-local-first-p2p-redesign.md`) requires it, and typed
throughout. The Python server never speaks it (transition plan, principle 2).

| Part                       | What                                                                                      | State   |
| -------------------------- | ----------------------------------------------------------------------------------------- | ------- |
| 1. The rules               | What changes for every method; each rule becomes a decision once agreed                   | here    |
| 2. Every method            | Each of the 286 methods of protocol 3: kept, changed or dropped, and by which rule        | next    |
| 3. The methods of M2, M3   | Parameters, answers and events of the 48 methods the vertical slice needs, typed in full | after   |

The methods of M4 to M10 get their types in the rethink of their milestone, when the module behind them is rebuilt.
This document is a design for review, not a second source of types: the Rust types of the protocol crate implement it,
derive its JSON Schema, and the web's TypeScript is generated from that schema (E18.0, "One source for the protocol's
types").

Out of scope, each with its own version and document: the protocol between peers (M9), the administration routes of a
shared server (M11), and the contract between the page and the desktop shells
(`clients/contract/shell-contract.v1.schema.json` in the source).

## Part 1: the rules

### R1 · What stays as it is

The framing of protocol 3 stays: JSON text frames over one WebSocket per open document.

```
client → core   {"id": 7, "method": "<name>", "params": {...}}
core → client   {"id": 7, "ok": true, "result": {...}}
                {"id": 7, "ok": false, "error": {"code": "<code>", "message": "...", ...}}
core → client   {"event": "<name>", "data": {...}}
```

Every request gets exactly one answer with its `id`; events a request causes are sent before its answer. A method has a
name in `snake_case`, an effect (read, view, command, print, history, shared, people, private, D2026) and the
role it needs. The connection begins with `hello`, as now (credentials in a frame, never in the URL), and the close
codes 4400–4513 keep their meaning.

**Why.** None of it is tied to a server or to positions, the web's link layer is built on it, and changing it would
cost the web work for nothing.

### R2 · The version is 4, and the handshake says what each side speaks

`hello` carries `"protocol": 4`; the welcome answers with the version it chose and `supported`, the versions the core
speaks. A core that does not speak the client's version closes with 4426 before it looks at credentials (as D2162,
D2163). Within protocol 4, additions that an older client may ignore (a new method, a new optional field, a new event)
raise the minor version (4.1, 4.2); anything else is a new major version, with a changelog entry and a decision
(CONTRIBUTING, rule 5).

**Why.** The web and the core are released together for now, but the desktop shells and later third-party clients are
not; the minor version lets them say what they can use without a new major version for every addition.

### R3 · Things are named by ids the core makes, and ids are opaque strings

Every thing a command addresses has an id that the core gave it when it was made: characters, paragraph markers, the
rows and columns of sheets and tables, objects, slides, sheets, layouts, styles, lists, names, bibliography entries,
fields. On the wire an id is a string. A client keeps ids and sends them back; it never makes one, never compares one
except for equality, and never computes with one.

Where a place in an ordered list is needed (a new slide after another, a sheet before another), the client names the
neighbour (`after: <id>` or `after: null` for the first place). The core makes the position key (P2P design,
decision 8); position keys never travel to the client.

**Why.** A position moves when somebody else edits; an id does not, so two edits made at once can both apply (P2P
design, decision 8). Keeping ids opaque leaves their form to the kernel (M1), so the protocol does not change when the
kernel stores them differently (runs, device id and counter).

### R4 · One anchor type for "where", the same in every app

The 30 methods that take positions (`offset`, `start`/`end`, `row`/`col`, `row0`…`col1`, `at`, `index`, `count`) and
the 15 whose description implies one (both listed in `doc/transition/4-rust-port-methods.md`) take an anchor instead:

```
Anchor = { text:  { after: CharId } }                              // right after a character
       | { cell:  { sheet: SheetId, row: RowId, column: ColumnId } }
       | { slide: { slide: SlideId, x: Length, y: Length } }       // a place on a slide
Span   = { from: CharId, to: CharId }                              // a stretch of text, both ends inclusive
Cells  = { sheet: SheetId, rows: [RowId, RowId], columns: [ColumnId, ColumnId] }   // a block of cells
```

A paragraph marker is a character too (P2P design, decision 9), so the start of a paragraph is right after its marker,
and a text anchor needs nothing else. A count becomes the ids it counts (`insert_rows` after a row id, with how many;
`delete_rows` with the row ids). Where a reader needs numbers to draw a viewport (`cells` of the rows on screen), it may
still ask by number, but the answer carries the ids of the rows and columns it covers, and nothing a client sends back
is a number.

**Why.** One type for "where" is what lets one method serve every app (R5), and it is what the web keeps anyway once
the screen's offsets stay local (transition plan, "Changes for id-based commands").

### R5 · One shape per method

The 15 methods whose parameters differ per app (`add_object`, `add_image`, `add_container`, `move_object`,
`resize_object`, `rotate_object`, `remove_object`, `objects`, `slide`, `print_setup`, `export_office`, `search_find`,
`search_preview`, `search_replace`, `write_words`) get one set of parameters, with an `Anchor` where the apps differed in
where. A parameter an app has no use for is refused there with `bad_request`, not given a meaning of its own.

**Why.** The web and the AI tools no longer need to know which app they talk to before they can call a method
(transition plan, "One name, several shapes").

### R6 · No `base`; a version instead of a revision, and no `stale`

`base`, which 144 methods take so the server can refuse an edit against an old view, goes: an id stays valid however
the document changed around it. A command's answer carries the `version` of the document after it: an opaque string
(the kernel's version vector, M1) that clients compare only for equality and send back only where a method asks for
one (`peek_revision`, replay). `revision` (`"main:12"`) and the `stale` error go. The restore consensus goes with them
(`propose_restore`, `propose_switch`, `answer_restore`, `withdraw_restore`, `restore_policy`, `set_restore_policy`, the
events `restore_proposed` and `restore_resolved`): restoring a checkpoint starts a personal branch (P2P design, decision
20).

**Why.** `base` and `stale` existed because commands named positions; with ids they protect nothing (transition plan,
"`base` sent twice"). A number per line cannot order steps made on several devices; a version vector can.

### R7 · Every answer and every event has a declared type

Every method declares the type of its `result`, and every event the type of its `data`; nothing is "the app's own
words". Events are a closed set of tagged types (`{"event": "text", "data": {...}}` has one shape, known in advance).
Text events are id operations already placed by the core: insert a run after a visible character, delete id ranges,
insert or delete a paragraph marker (transition plan, "Changes for id-based commands"); the client mirrors visible text
and holds no tombstones.

An event caused by a request of this connection carries `cause`, the request's `id`, so a client recognises its own
edits without comparing offsets.

**Why.** 278 of 286 answers and 56 of 60 events have no declared shape in protocol 3, and the web casts what it cannot
check (about 40 casts, 81 `request<T>` calls asserting their own type). With one typed source, both sides are generated
from it and cannot drift.

### R8 · Errors: one goes, the rest stay; waiting is not an error

The error codes of protocol 3 stay with their meaning, except `stale` (R6). A step that touches a part somebody holds
and that was made without knowing the lock (P2P design, decision 25) is not refused: it is accepted, its answer says
`waiting: true`, and two new events say when it waited and when it was let through (`waiting`, `released`). An offline
branch that is offered for merging on reconnect arrives as the event `offline_branch` (P2P design, decision 13). How
the web shows these three needs mock-ups first (P2P design, "Open work"); the protocol only carries them.

**Why.** `locked` stays for what the author's own program knows is held (refused before it is sent); waiting covers the
crossing that no copy could have known about. Both are in the P2P design; the protocol has to be able to say them.

### Open questions for the review

1. **`cause` or a separate token.** R7 echoes the request `id` in the events it caused. The web could instead send a
   token of its own. The `id` is enough and costs nothing; is there a case where one request's events must be told
   apart?
2. **Numbers in viewport reads.** R4 lets `cells` and similar reads ask by row and column number. The alternative, ids
   only, means the client must hold the row order of a whole sheet before it can scroll. Numbers in reads only, never in
   commands: agreed?
3. **Minor versions.** R2 introduces 4.1, 4.2 for additions. Protocol 3 had only whole numbers. Worth it now, or only
   once a client is released apart from the core?
