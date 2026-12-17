---
id: D3120
title: "Characters typed in a lock session get provisional ids from the core, renamed once at the release"
status: undecided
applies-to: all
date: 2026-12-17
round: "E18.3 composes: text, how typing in the browser maps onto a lock session (#1050)"
supersedes: []
superseded-by: []
---

# D3120 · Characters typed in a lock session get provisional ids from the core, renamed once at the release

While a lock session (D3028) is live, the core names every character typed in it by a **provisional id**: a `CharId`
of a run of the session's own, `["~k", n]`, where `k` counts the sessions of the opening and `n` the characters typed
in the session, in the order typed. Protocol 4's text methods keep their shapes. The typing window sends
`replace_text { after, remove?, text }` naming real or provisional ids. The answer's `cursor` may be provisional, and the
window's text events carry provisional runs. Nobody else ever sees a provisional id. Other windows and peers see the
claim and the preview while the session lives, and the result's text events after it.

When the session ends, the typing window gets one new event, `named { run, ids }`: which real id each provisional id
that survived became. The window renames them wherever it holds them (its runs, caret, selection), and nothing it draws
changes. The core resolves a provisional id at the door of every method:

- one of the live session is a place in its locked text;
- one of a session that ended is the real id it became, kept until the window names an id of a later session;
- one typed and deleted again, or one the core never made, is refused with `not_found`.

A method other than `replace_text` and `look` that names the live session's text ends the session first. The window
never predicts an id. It sends one typing request at a time and draws what is typed meanwhile at the caret, without
ids. That text goes out after the cursor the last answer gave.

#1050's example, on the text "¶Hi " (`¶` the paragraph break A1, then A2–A4; `A8` is the dot of Ana's opening `A`
with the counter 8, on the wire `["<A>", 8]`):

```
Ana types "hello"
  → replace_text { after: A4, text: "h" }          session ~1 begins: claims "¶Hi " (D3068)
  ← insert { after: A4, run: { run: "~1", start: 1, text: "h" } } · answer cursor ~1:1
  → replace_text { after: ~1:1, text: "ello" }     typed while "h" was on its way: one request
  ← insert ~1:2–~1:5 "ello" · answer cursor ~1:5
she pauses; idle release: one step A5, insert "hello" after A4 (A5–A9), then the release
  ← named { run: "~1", ids: [{ from: 1, to: A5, count: 5 }] }   the caret is after A9 now; the text is as it was
  other windows and peers: insert { after: A4, run: A5 "hello" }
she types " world": session ~2, claims "¶Hi hello"; " world" is ~2:1–~2:6
she selects "lo w" (A8, A9, ~2:1, ~2:2) and presses Backspace
  → replace_text { after: A7, remove: { from: A8, to: ~2:2 }, text: "" }
  ← delete { spans: [{ from: A8, to: ~2:2 }] } · answer cursor A7
idle release: one step A10, insert "orld" after A9 (A10–A13), delete A8–A9; ~2:1 and ~2:2 never get ids
  ← named { run: "~2", ids: [{ from: 3, to: A10, count: 4 }] }
text "¶Hi helorld"
```

The space was on its way when the idle release came. Its request names ~1:5, which the core resolves to A9; it begins
session ~2 and answers. `named` for ~1 left before that answer on the one ordered channel, so the window renamed first.
Had session ~2 ended before the selection, the selection would be A8–A11, all real: session ~3, one delete.

**Notes.** *The problem.* Protocol 4 types by character id (`replace_text`, §3f), but characters typed in a session
have no ids until it ends (`Session::type_text`; D3028, D3068). From the second keystroke on there is nothing to type
after and nothing to answer with.

*The options*, each on the example:

- **A. Provisional ids**, as above. Recommended.
- **B. Places relative to the session.** A place inside a live session is `{ session, offset }`, counted in visible
  characters from the start of its stretch. `after` and `remove` take that form too, the answer adds the session and its
  stretch, and at the release an event gives the stretch's characters with their ids. "ello" goes after
  `{ session: 1, offset: 5 }`. Deleting "lo w" while ~2 lives is `remove: { session: 2, from: 7, to: 10 }`, which names
  Ana's "lo" by offset though it has ids. The kernel needs nothing new. But every place the client holds has two kinds,
  one character has two addresses, and the client shifts offsets itself on every edit before them.
- **C. Keystrokes at the session's caret.** New methods `type`, `backspace`, `delete` and `move_caret` mirror
  `Session`, and the caret lives in the core. "hello" is `type "h"`, `type "ello"`. Deleting "lo w" is caret moves and
  a delete. A click inside " world" names a place without an id, so it needs A or B anyway. It reopens M3 answer 2
  (`replace_text` stays one method), and every arrow key has to be sent.
- **D. Final ids at once.** The session gives "h" the dot A5 as it is typed, and the result's inserts name their dots.
  This is unsound. An opening's counters go on without gaps, and the result's id is taken when the session ends. The
  " w" typed and deleted again would use dots that D3028 says never exist. A session recovered after a crash is made in
  the next opening (D3074), so every id given out before the crash would be wrong. It also changes the step format.
- **E. The browser keeps the locked text** and sends the result at the end, as today's web keeps the word being typed
  (`pending` in `web/app/lib/text-session.ts`): "hello" stays in the browser until the pause. This is against D3028:
  the session is saved on the device as it goes, others see a preview from the first keystroke, and a closed tab would
  lose the typing. Once the browser sends each keystroke, it is A, B or C.

*Why A.*

- The client keeps one kind of place, the `CharId`.
- D3013's counting holds per run. Each insert event carries the characters of one request, with consecutive counters.
  Typing inside them splits a provisional run, as a peer's insert splits a real one.
- Protocol 4's method shapes and M3 answer 2 stay.
- Nothing outside the typing window changes: not the step format, the history, the lock stream or the wire between
  devices.

It is the cheapest to reverse where the cost lies. All it changes is local to one device: one event and a rule in
protocol 4, and one field in the saved session. The web text view is the largest code built on the choice, and with A
it holds ids only. Going from A to B later adds a second kind of place there; going from B to A would remove one.
Counted in the kernel and the protocol alone, B is cheaper (Fable's first count, below).

*Costs.*

- Protocol 4 §3g says "every anchor stays valid". That holds for real ids only: a provisional one is renamed once.
  Every holder in the typing window must see the rename: the caret, the selection, typing not answered yet, and caches
  keyed by ids such as layout and spelling. A stale provisional id looks valid. So provisional ids get a type of their
  own in the generated TypeScript, and the rename is one function in `paragraphs.ts`.
- The kernel's session gives its new characters a local number, which changes the saved session's format. That format
  is local to the device. A saved session of an older format stays for a version that reads it, as `recover` already
  does.
- The document host keeps the names of the last ended session per window: one entry per chunk.
- `paragraphs` or `snapshot`, asked by the typing window during a session, ends the session first in the cut. Later it
  may show the session's provisional runs instead.
- Before the typing window's `look` and presence regions leave the device, they are mapped to kept ids.
- A window that closes ends its session.
- One typing request is on its way at a time. On one device the round trip is short, and what is typed meanwhile is
  drawn at once.

*What it changes.*

- **Protocol 4** (§3e–§3g, for #1053, #1054):
  - a paragraph on provisional ids;
  - the event `named { run: string; ids: { from: number; to: CharId; count: number }[] }`, to the typing window only;
  - `not_found` for a provisional id the core cannot resolve;
  - `PreviewData` gains `after: CharId | null`, the character before the stretch, since an inclusive `span` cannot be
    empty, and `caret: number`, how many characters of `text` come before the claimant's caret;
  - `replace_text`'s `after` may be null (D3122).

  The ephemeral kind `typing` gets no use from this; #1054 types or drops it.
- **The kernel's `Session`** (for #1044, #1052):
  - `Slot::New` gets a local number, from a counter never used twice in a session (a redo brings old numbers back);
  - places named by id: put the cursor after a kept or new character, or the character before the stretch, with
    false when it is outside, so that the host ends the session and claims again;
  - `remove(from, to, time)` as one undo unit;
  - `type_text` returns the first local number;
  - `end_session` returns with its step the names, `(local, Dot)` for each new character in the order they stand: the
    k-th takes the step's counter plus k, as `Primitive::Insert` names them;
  - the stretch's ids, for the preview's span;
  - what a session undo or redo changed, since the window needs events for it.
- **The text model and its edits** (`claudia-composes`, for #1051, #1052):
  - the model reads runs from the history's characters only; provisional runs live in the document host and the typing
    window;
  - the edits pick the stretch of a session, its words around the caret in one paragraph (D3121);
  - they also lower a `replace_text` that leaves the live session into the end of the session and a new claim.
- **The web** (`text-session.ts`, `paragraphs.ts`; for #1048, #1055):
  - a place is "after a `CharId`", or the head, not (paragraph, offset);
  - `pending` and `sending` stay, as typing not answered yet, drawn without ids. The typing stays on its way until its
    answer, even after its insert event came: the spike's one bug was a client that let it go at the event, so that two
    requests ran at once;
  - `IDLE_FLUSH_MS` and the send at a word's end go: the session makes one step;
  - `follow` and `followPos` mostly go, since ids stay valid;
  - `applyEvent` takes protocol 4's id operations;
  - a new `rename(named)`, with a check at each release that the drawn text did not change, and a fresh `paragraphs`
    if it did.

*Enter and Backspace* at a paragraph's start: D3121 and D3122. *Presence and previews.* Others never see a
provisional id. The core sends the preview after each keystroke: `span` over the stretch's kept ids, `after`, `text`
(`Session::preview`) and `caret`. The lock region is the claim's span. Other windows of the same device count as
others. One window per device types (the store keeps one saved session, D3067).

*Second opinion (Fable).* Fable was given the sources and the five options, not this answer. It first picked B, as
cheapest to reverse: no change to the kernel or the saved session, additive in the protocol. It objected to A's runs,
the kernel change, ids leaking into other methods, and the names' lifetime. On the answers above it changed to A, since
counted in the web client A is cheaper to reverse, on three conditions, all taken here:

- the client never predicts an id: a release or a longest-time hand-over can fall between two keystrokes;
- an unknown provisional id is refused with a typed error;
- provisional ids are a type of their own.

It also found the gap in `PreviewData`, that Enter at a paragraph's start is not a keystroke at offset 0 (D3121), and
the longest-time hand-over during continuous typing as the case to test.

*Spike.* `spikes/typing-session/` runs A on the real kernel, with one window in a browser: type, pause until the
release, type on, select across a release, Enter and Backspace at a paragraph's start. A latency setting puts a
keystroke on its way during a release. At each release the page checks that the text and the caret stayed where they
were. Two longest-time hand-overs during continuous typing changed neither the drawn text nor the caret in about 200
renders. Its README says what it leaves out.
