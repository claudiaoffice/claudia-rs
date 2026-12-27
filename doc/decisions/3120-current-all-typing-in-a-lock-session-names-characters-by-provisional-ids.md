---
id: D3120
title: "Characters typed in a lock session get provisional ids from the core, renamed once at the release"
status: current
applies-to: all
date: 2026-12-17
round: "E18.3 composes: text, how typing in the browser maps onto a lock session (#1050)"
supersedes: []
superseded-by: []
---

# D3120 · Characters typed in a lock session get provisional ids from the core, renamed once at the release

While a lock session (D3028) is live, the core names every character typed in it by a **provisional id**: a `CharId` in
an id series of the session's own, `["~k", n]`, where `k` counts the sessions of the opening and `n` the characters
typed in the session, in the order typed. Protocol 4's text methods keep their shapes. The typing window sends
`replace_text { after, remove?, text }` naming real or provisional ids. The answer's `cursor` may be provisional, and
the window's text events carry provisional text chunks. Nobody else ever sees a provisional id. Other windows and peers
see the claim and the preview while the session lives, and the result's text events after it.

When the session ends, the typing window gets one new event, `named { series, ids }`: which real id each provisional id
that survived became. The window renames them wherever it holds them (its text chunks, caret, selection), and nothing it
draws changes. The core resolves a provisional id at the door of every method:

- one of the live session is a place in its locked text;
- one of a session that ended is the real id it became, kept until the window names an id of a later session;
- one typed and deleted again, or one the core never made, is refused with `not_found`.

A method other than `replace_text` and `look` that names the live session's text ends the session first.

**What the window draws.** Letters show at once and never wait for the device. The window draws the text it holds
with every edit not answered yet applied on top, in order: typed characters without ids, removed characters hidden, a
new paragraph break, and the caret where those edits leave it. Edits go out one at a time. Each goes when the one
before is answered and names its places by the ids the answers gave, so what is typed meanwhile is queued and drawn
at once. The window never predicts an id. A pause past the idle time changes nothing it draws: the release only
renames, and the window draws no mark on its own words.

**Refusals.** The window refuses an edit at a place it already shows as held by someone else, without drawing
anything, and says why next to the caret. "Someone else" is another device or another window of its own device. The
core refuses an edit, with `locked`, only in a race, when the claim reached the window after the keystroke was drawn.
The window then takes away that edit's letters and those queued behind it at that place, and says why.

**One lock per device.** A device holds one lock at a time, and it follows the window that typed last. Another window's
edit inside the held words is refused with `locked`: the claim is the device's own, so the document host refuses it,
not the kernel. An edit elsewhere takes the lock over. The host ends the first window's session, which gets `named`,
and begins the second's. A window that is closed or reloaded ends its session at once: the result is made and the
claim released. Provisional ids belong to the window whose session typed them; the device's other windows see the
preview, as peers do. The lock never reaches beyond the caret's paragraph (D3121).

**Saving.** The document host saves the session (`save_session`, D3068) after each edit it takes in and before it
answers. So every letter the window has an answer for survives a kill of the device. With one edit on its way at a
time, a letter is answered within two round trips and two store writes of being drawn: the edit ahead of it, then its
own. That is well under the half second the owner allows.

**The longest time.** The host hands the session straight over (D3028). It makes the result, claims the same words
around the caret for a new session, and only then releases the old claim, so the marks others draw have no gap. The
window gets `named` and types on into the new session; nothing it draws changes, and no letter is lost or doubled.

**A lost lock.** When the device learns that its session's claim lost to another device's (D3062), the host ends the
session at once. The result is made as always (D3068), so the window still gets `named`, and its characters have real
ids. The result is pending behind the winner, so the window also gets `waiting { step }` (D3012) and draws those words
marked as waiting; nobody else sees them until `released`. From then on the window shows the winner's mark, so a letter
typed there is refused before it is drawn.

**Apart.** When the device counts itself apart (its windows show the "Not connected" bar), the document host ends the
live session at once, in the same turn and before it takes in another edit. Nothing changes on screen: no stutter, and
no letter lost, doubled or held back.

- *The result* is made on the device's offline branch, `Branch::From(H)`, and starts that branch (D3027, D3057). H is
  main's heads at that moment together with the device's own steps pending on main, such as the result of a lost lock
  (above). Those words stay shown on the offline branch, without their waiting mark. A session that changed nothing
  makes no step, and the branch starts with the next step made while apart.
- *The claim* covers main, so it is released on main (D3061). The window gets `named` as always, and no `waiting`.
- *The next letter* begins a session on the offline branch, and so does every session while apart. These sessions claim
  nothing. The host tells `begin_session` so, since only the host knows that the device is apart: the kernel cannot
  tell that from a slow link, and D3061 alone frees only a branch not started yet. The kernel refuses "claim nothing"
  on main.
- *On meeting* (D3027), the result counts as offline work, like everything typed while apart. It goes to main if only
  this device wrote, and stays on the branch if both wrote.

The order survives a kill:

1. The host stores that the device is apart, and H.
2. The kernel saves the session with its branch set to `From(H)`, keeping its claim.
3. The kernel ends the session as always: the result, the release, then the saved session is cleared.

A kill before step 2 makes the result on main when the device starts again, as after any kill. A kill after it makes
the result on the offline branch, since `recover` ends a saved session onto the branch it names. An edit taken in
before the device counted itself apart is in the result. One taken in after is the next letter: it names the ended
session's provisional ids, resolved by the door rule, and `named` reaches the window before its answer.

#1050's example, on the text "¶Hi " (`¶` the paragraph break A1, then A2–A4; `A8` is the dot of Ana's opening `A`
with the counter 8, on the wire `["<A>", 8]`):

```
Ana types "hello"
  → replace_text { after: A4, text: "h" }          session ~1 begins: claims "Hi " and the break A1 (D3068)
  ← insert { after: A4, chunk: { series: "~1", start: 1, text: "h" } } · answer cursor ~1:1
  → replace_text { after: ~1:1, text: "ello" }     typed while "h" was on its way: one request
  ← insert ~1:2–~1:5 "ello" · answer cursor ~1:5
she pauses; idle release: one step A5, insert "hello" after A4 (A5–A9), then the release
  ← named { series: "~1", ids: [{ from: 1, to: A5, count: 5 }] }   the caret is after A9 now; the text is as it was
  other windows and peers: insert { after: A4, chunk: A5 "hello" }
she types " world": session ~2 claims "Hi hello" and A1; " world" is ~2:1–~2:6
she selects "lo w" (A8, A9, ~2:1, ~2:2) and presses Backspace
  → replace_text { after: A7, remove: { from: A8, to: ~2:2 }, text: "" }
  ← delete { char_ranges: [{ from: A8, to: ~2:2 }] } · answer cursor A7
idle release: one step A10, insert "orld" after A9 (A10–A13), delete A8–A9; ~2:1 and ~2:2 never get ids
  ← named { series: "~2", ids: [{ from: 3, to: A10, count: 4 }] }
text "¶Hi helorld"
```

The space was on its way when the idle release came. Its request names ~1:5, which the core resolves to A9; it begins
session ~2 and answers. `named` for ~1 left before that answer on the one ordered channel, so the window renamed first.
Had session ~2 ended before the selection, the selection would be A8–A11, all real: session ~3, one delete.

**Notes.** *The problem.* Protocol 4 types by character id (`replace_text`, §3f), but characters typed in a session
have no ids until it ends (`Session::type_text`; D3028, D3068). From the second keystroke on there is nothing to type
after and nothing to answer with.

*The options*, each on the example:

- **A. Provisional ids**, as above. Chosen.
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
- D3013's counting holds per id series. Each insert event carries the characters of one request, with consecutive
  counters. Typing inside them splits a provisional text chunk, as a peer's insert splits a real one.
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
  may show the session's provisional text chunks instead.
- Before the typing window's `look` and presence regions leave the device, they are mapped to kept ids.
- One edit is on its way at a time. On one device the round trip is short, and what is typed meanwhile is drawn at
  once.
- The saved session is written once per edit, a synced write per keystroke batch. If the store is too slow for that,
  the half second after a keystroke is the bound to keep.

*What it changes.*

- **Protocol 4** (§3e–§3g, for #1053, #1054):
  - a paragraph on provisional ids;
  - the event `named { series: string; ids: { from: number; to: CharId; count: number }[] }`, to the typing window only;
  - `not_found` for a provisional id the core cannot resolve;
  - `PreviewData` gains `after: CharId | null`, the character before the stretch, since an inclusive `char_range` cannot
    be empty, and `caret: number`, how many characters of `text` come before the claimant's caret;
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
  - a hand-over at the longest time that claims the new session before it releases the old one (`end_session` today
    releases at once);
  - a way for the host to learn that the live session's claim lost (on receiving a lock entry), to end it at once;
  - the stretch's ids, for the preview's character range;
  - what a session undo or redo changed, since the window needs events for it;
  - for a device apart: a call that sets a live session's branch to `From(heads)` and saves it, before it is ended;
    and `begin_session` told to claim nothing, refused on main.
- **The text model and its edits** (`claudia-composes`, for #1051, #1052):
  - the model reads text chunks from the history's characters only; provisional text chunks live in the document host
    and the typing window;
  - the edits pick the stretch of a session, its words around the caret in one paragraph (D3121);
  - they also lower a `replace_text` that leaves the live session into the end of the session and a new claim.
- **The web** (`text-session.ts`, `paragraphs.ts`; for #1048, #1055):
  - a place is "after a `CharId`", or the head, not (paragraph, offset);
  - `pending` and `sending` become a queue of edits not answered yet, each drawn at once and without ids: typing,
    Backspace, Delete, Enter, caret moves. An edit stays on its way until its answer, even after its events came: the
    spike's first bug was a client that let it go at the event, so that two requests ran at once;
  - an edit at a place the window shows as held by someone else is refused before it is drawn;
  - `IDLE_FLUSH_MS` and the send at a word's end go: they would hold letters back past the half second a kill may
    take, and the session makes one step anyway;
  - after a refusal (`locked`) the edits queued at that place are taken back;
  - `follow` and `followPos` mostly go, since ids stay valid;
  - `applyEvent` takes protocol 4's id operations;
  - a new `rename(named)`, with a check at each release that the drawn text did not change, and a fresh `paragraphs`
    if it did.

- **Offline branches** (#1063, with #1044):
  - "both wrote" cannot be `went_on(offline, Main)` when both wrote apart: main did not move, so each would think only
    it wrote. The test is whether the history holds a step, on any branch, that the offline branch does not hold
    (Fable's finding);
  - a result of a lost lock, pending on main when the device counts itself apart, is no head of main, so H must add
    the device's own pending steps, or `From(H)` would not show those words. #1063 tests that they stay shown on the
    offline branch, without their waiting mark;
  - the host ends a live session on the offline branch before it decides and merges on meeting, so that its result
    does not land on the branch after the merge;
  - a short break makes the open session's words a branch if someone else wrote meanwhile.

*Paragraph breaks* (Enter, Backspace at a paragraph's start, Delete at its end): D3121 and D3122. *Presence and
previews.* Others never see a provisional id. The core sends the preview after each keystroke: `char_range` over the
stretch's kept ids, `after`, `text` (`Session::preview`) and `caret`. The lock region is what the claim holds. The store
keeps one saved session (D3067), which fits one lock per device.

*The owner's scenarios* (the grilling of 2026-12-17, `doc/specs/p2p-cut/`). The rules above answer its questions: Q8
and Q5 in what the window draws, Q3 in refusals, Q1 and Q7 in one lock per device, Q19 in saving, Q6 in the longest
time, Q12 in a lost lock. D3121 answers Q9. The rule for a device apart is the owner's, from the grilling of
2026-12-18 (Q5), after the offline rule of Taiga #1099.

*Second opinion (Fable).* Fable was given the sources and the five options, not this answer. It first picked B, as
cheapest to reverse: no change to the kernel or the saved session, additive in the protocol. It objected to A's id
series, the kernel change, ids leaking into other methods, and the names' lifetime. On the answers above it changed to
A, since counted in the web client A is cheaper to reverse, on three conditions, all taken here:

- the client never predicts an id: a release or a longest-time hand-over can fall between two keystrokes;
- an unknown provisional id is refused with a typed error;
- provisional ids are a type of their own.

It also found the gap in `PreviewData`, that Enter at a paragraph's start is not a keystroke at offset 0 (D3121), and
the longest-time hand-over during continuous typing as the case to test.

For the rule for a device apart, Fable was asked on which branch the result goes, and whether sessions while apart
claim. It found that a result made on main would go against "stays on the branch if both wrote": every replica applies
it to main, and main keeps the text from before the break in the owner's scenario. A branch can still be merged
later, but a step on main cannot be taken back, so the offline branch is also cheaper to reverse. On claims, letting
sessions on a started offline branch claim as D3061 says would go against the owner's words. It would also write a
claim and a release per session, which travel on meeting. The host telling the kernel leaves nothing behind. The
order that survives a kill is Fable's.

*Spike.* `spikes/typing-session/` runs A on the real kernel, with one window in a browser:

- type, pause until the release, type on, and select across a release;
- edits of paragraph breaks as steps of their own (D3121);
- the hand-over at the longest time, at once and without waiting for a keystroke.

A latency setting puts a keystroke on its way during a release. At each release the page checks that the text and the
caret stayed where they were. Longest-time hand-overs during continuous typing changed neither the drawn text nor the
caret, in about 300 renders over two runs.

It leaves out:

- a second window, refusals and a lost lock;
- killing the device;
- drawing an edit other than typing before its answer (on one device it waits a local round trip).

Its README says what else it leaves out, and it has no device apart.

Agreed with the owner on 2026-12-18 (Taiga #1050), with its three conditions; the rule for a device apart was added at
the owner's request.

Amended 2026-12-19 with the owner's agreement (Taiga #1115, decisions review; the fix itself agreed 2026-12-18):
the lost-lock paragraph gains that the result
names only characters its branch holds, so what was typed after a character hidden behind the winner's claim goes after
the kept character before it, and after the release stands before that character ("worldyx", not "worldxy").

Amended 2026-12-19 with the owner's agreement (Taiga #1113), wording only: a session's run became its id series, and
protocol 4's runs became text chunks, so the event is `named { series, ids }` (D3135).

Amended 2026-12-19 with the owner's agreement (Taiga #1124), wording only: protocol 4's `Span` became `CharRange`, so
the delete event says `char_ranges` and the preview `char_range`, and the lock region is what the claim holds, not its
span (D3136).

Proposed amendment, 2026-12-19 (Taiga #1044), rejected by the owner on 2026-12-19 (decisions review): in the Apart
section and in "What it changes", "`begin_session` told to claim nothing" was to become a call of its own,
`begin_unclaimed_session`. The owner: "begin_session should get its flag … begin_session and begin_unclaimed_session
should really fold into begin_session." So the text above stands: one `begin_session`, told whether to claim (see D3077).
The code change is Taiga #1184.

Amended in part, 2026-12-20, by D3182 (the owner's answer to the design skeleton's Q3, 2026-12-18): "both wrote" is
decided on the two first haves of the connection, not on the history at the other's `caught up`. What stands: the rest.

Amended 2026-12-20 with the owner's agreement (Taiga #1200, the owner's choice of the two ways the task named): the
lost-lock paragraph gains that a keystroke already on its way when the session ended, which names a character of the
result now pending (by its provisional id or by its dot) or deletes one, is refused with `locked`, held by the claim
the result waits for as the branch reports it (D3063), never with `not_found`; the window takes it back as in the race
above. So is an edit of another window of the device that names such a character. Rejected: taking the keystroke as a
step on top of the pending result, waiting behind the same claim (#1116), since D3063 lets nothing be built on a hidden
step until the release.

Amended in part, 2026-12-27, by D3207: "both wrote" is no longer decided on the two first haves, as D3182 said, but on the steps that
came from another device after the last one this device had as it went apart. What stands: the rest.
