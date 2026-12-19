# E18.3 · Text methods and events: id operations placed by the core

Task #1053 of the first P2P cut, after D3011, D3120, D3122 and the design skeleton (`doc/notes/p2p-cut-design-skeleton.md`,
§3.1, §4 "#1053", Q4, Q7, Q8). The document host keeps the text each window holds, and after every request and every
step taken in compares it with what the window should show: the differences are the window's text event. Protocol 4
gains the shapes the cut needs. It writes D3127–D3130, which the owner agreed on 2026-12-19, with an amendment of
D3164.

| Item | Where | What it is |
| --- | --- | --- |
| `TextEventBatch`, `TextEvent` with `after: CharId \| null` | `claudia-protocol` | The `text` event: one change, its operations in order, its cause once (D3127, D3122) |
| `NamedEvent`, `ProvisionalSeries`, `ProvisionalName` | `claudia-protocol` | `named { series, ids }` (D3120) |
| `ReplaceText.after`, `Written.cursor` nullable | `claudia-protocol` | The head of the text (D3122) |
| `PreviewData.after`, `caret` | `claudia-protocol` | The preview's place and caret, the caret in scalar values (D3120, D3123) |
| `ConnectedEvent { connected, apart }`, `Welcome.connected`, `apart` | `claudia-protocol` | The indicator and the bar, never both true (D3164, D3129) |
| `OtherWaitedEvent`; `WaitingEvent`'s region and holder nullable | `claudia-protocol` | The winner's note (skeleton §2.5); waiting not knowing its holder yet (D3130) |
| `ErrorCode`, `ProtocolError` | `claudia-protocol` (`errors.rs`) | Typed error codes, `not_in_this_build` new (D3128) |
| `ShownText`, `ShownParagraph`, `ShownChunk`, `ShownTextOperation` | `host` (`document_host/shown_text.rs`) | The text a window holds, and one operation of a text event |
| `compare`, `ShownChar` | `document_host/shown_text/compare.rs` | What a window holds against what it should show, as operations |
| `WindowsShown`, `DocumentHost::refresh` | `document_host/windows_shown.rs` | Each window's text, and its text event after each change |
| `RequestToken`; `WindowEvent::Text`, `Connected`, `OtherWaited`, `OtherWroteApart` | `host` (`window_event.rs`) | The host's events for protocol 4's; the interim `StepsDeliveredInterim` is gone |
| `WindowRequest::ShownTextNow`, `AttachedWindow::shown_text`, `DocumentHost::shown_text_now` | `host` | `paragraphs` and `snapshot`: the live session ends first |
| `WindowRequest::ReplaceText.token`, `DocumentHost::replace_text(window, token, …)` | `host` | The request echoed as the cause (D3011) |
| `Welcome.text: ShownText` | `host` | Replaces `paragraphs`, as D3113 foresaw |
| `DocumentHost::receive` returns `HostOutput` | `host` | The text events of the steps delivered |
| `window::host_to_protocol` | `claudia-server` | The host's words as protocol 4's and back, pure functions `window` calls (#1042) |
| `program::DotText` | `claudia-server` | A dot's one string, for a document's id and protocol 4's step and branch ids (D3110, D3130) |

## How it works

- **What a window should show** (Q4, D3075). The text of the author's branch as the author reads it
  (`Replica::author_branch_view`), their own steps behind someone's claim shown, every character by its real id. For
  the window of the live session, its locked text (`Session::locked_text`, kept characters by dot, typed ones by
  provisional id) stands in place of the stretch's kept characters, right after the character before the stretch, as
  #1117's comment on this task says. Every window of the device is the author's, so each reads the author's view.
- **The window's order.** A window rebuilds its text from paragraphs, each break before its characters, so the host
  holds each window's characters, and builds what it should show, in that order: characters standing before the first
  visible break in the history come right after it (D3073), and a text with no visible break starts with the break
  that names its paragraph, a tombstone. A text that never held a break shows nothing, as composes reads it.
- **The comparison** (`compare`). A character keeps its id and its place among the others in every text (D3033), so
  what a window holds and what it should show differ in the characters one has and the other has not. Characters
  gone are one `Delete` first, a range for each stretch they stand in, in the window's text. Then each new character
  goes after the character before it in what it should show, which the window holds by then: consecutive ids of one
  series make one chunk, and a paragraph break is an operation of its own. A character found in another order is
  taken out and put back, which no text of the cut makes, so that a window never ends elsewhere than it should. One
  pass over each text.
- **When** (`refresh`). After every request of a window and every step or lock entry taken in: `replace_text`,
  `look`, `undo`, `tick`, `detach`, `settle`, `receive_lock`, `receive`, `device_apart` and `shown_text_now`. Each
  window gets at most one `Text` per request, after the request's other events. A window just attached holds what the
  welcome told it.
- **`named` is a rename** (D3120, Q4). Before comparing, the renames a request's `Named` events tell are applied to
  what that window holds, so a release sends the typing window `named` and no text event, and the other windows the
  result's characters by their real ids.
- **Own edits by their token** (D3011, D3127). `replace_text` carries the window's `RequestToken`, the request id's
  JSON text, so `7` and `"7"` stay apart; the window that asked gets it as the `Text`'s cause, every other window
  none.
- **Every source is the same path.** Own typing, another window's session ending, another device's step, a step
  pending behind the device's own claim released at its release, a lost claim (the result pending behind the winner,
  shown to the author's windows by the author's view), going apart (the result on the offline branch), a window that
  leaves, and the text read now. A merge and a branch switch (#1063) change what the author's branch is, which the
  same comparison then shows.
- **Enter at a paragraph's start** (Q8). No caret flag: the event is a `ParagraphBreak` after the character before
  the paragraph's break, and the answer's caret the new break; the window keeps its own caret (D3125, #1055).

## Protocol 4

Protocol 4 stays 4.0, as nobody speaks it yet (D3006 as amended); the changelog has the line. The schema and the
generated TypeScript follow the Rust types (`cargo xtask protocol`, `npm run protocol`). `protocol-4.md` §3b, §3d,
§3e, §3f and §3g say the same in TypeScript's notation.

## Decisions

- **D3127** (current): the `text` event is one change, `{ cause?, operations: TextEvent[] }`; breaking, unreleased.
- **D3128** (current): typed error codes, protocol 3's but `stale`, and `not_in_this_build`. Asked by #1042.
- **D3129** (current): `connected` and `apart` side by side; the bar follows `apart`, so a device that never met
  another shows none (Q1). Amends D3164's sentence on the bar, with the owner's agreement. Asked by #1048.
- **D3130** (current): step and branch ids are D3110's dot string, `waiting`'s region and holder may be null, and the
  other's branch in `offline_branch` has no fork point or head. Asked by #1042; the coordinator found a first spelling,
  `hex:decimal`, a second string for a dot, and it became D3110's.

## Second opinions (Fable)

- **Protocol shapes** (before landing them): chose the batch (D3127) over a `cause` on every operation, as a
  replacement's delete and insert must not show apart and an uncaused change has no answer to end it; asked that it
  be a decision; asked for the caret's unit, `named` before the answer, no version on text events, and a typed error.
  All taken.
- **The window seam** (#1042's three questions): typed error codes in `claudia-protocol`, the envelope private in
  `window`, `not_in_this_build` justified; the mapping a child of `window` owned by this task, both directions. Taken.
- **`connected` for a lone device** (#1048's question): three states, so two booleans (D3129). Taken.
- **The four remaining mappings** (#1042's request): the dot spelling with the whole counter, main by its creating
  step, `held_by` nullable rather than a placeholder name, the region nullable until #1047, `forked_from` and `head`
  null. Taken, the spelling then changed to D3110's.

## Agreed with #1042 and #1048

In the shared file `intercom` (not in git), each with the other's "agreed" line: the shapes above; `ShownTextNow` built
here, `Presence` by #1042; the mapping in `window/host_to_protocol.rs`, its items `pub(crate)`, with #1042's id spelling
for characters; `RequestToken` as the request id's JSON text; #1048 shows the bar on `apart` and dispatches `named`.

## Assumptions

- A paragraph is sent with the style `body` (`PARAGRAPH_STYLE`) until composes has paragraph styles (M4).
- A text chunk's `author` is null: the text a window is shown does not carry who wrote each chunk yet.
- A `locked` refusal by another person has no `held_by` until their name comes with their presence (#1061).
- The cost is a copy of the text per window and a pass per change, as Q4 accepted; M2's load test measures it.

## Tests

- `shown_text/compare/tests.rs`: each kind of operation, and a property test (must not break: E18.3) that a window
  applying the operations to any text drawn from a fixed order shows what it should.
- `windows_shown/tests.rs`: renames, and the text in paragraphs, characters before the first break included.
- `window/host_to_protocol/tests.rs`: ids both ways and every other spelling refused, the edit, the token, the text
  event, `named`, paragraphs, the cursor, each refusal's code, the step and branch ids, `waiting`, `connected`, the notes.
- `tests/lock_sessions/text_events.rs`, with `window_mirror.rs`, a window kept as the browser keeps it: own typing with
  its cause and provisional ids, renamed at the release (must not break: E18.3); another window at the release;
  another device's step beside a live session; a step pending behind the claim, shown at the release; a lost lock in
  the typing window and another window of the author; going apart; Enter at a paragraph's start and at the head; a
  replacement as one event; the text shown now; a typing window that leaves; an emoji as one character.
- The existing tests that waited for the interim event now check the text event.

## Found while building

- **Two tests on one scratch folder** (size 1): this task's tests named their folders as `lost_and_apart`'s did, and
  clashed when `cargo test` ran them on threads; nextest, one process per test, did not show it. Found by #1042.
- **A commit that did not build its tests** (size 1): a chained check passed on `head`'s exit status; fixed in the next
  commit.
- **`hex:decimal` for a dot** (size 1): a second string for a dot beside D3110's; found by the coordinator.
- **From the code review** (sizes 1): a window not attached was shown an empty text, not none; the characters kept
  were chosen greedily, so one character placed differently could re-send most of the text (now a longest run in
  the same order); the author's text was read once per window per change (now once per change); a provisional series
  took leading zeros. Fixed, with tests. Left as found: a counter past 32 bits saturates on the wire (Taiga draft).
- **The welcome and the events in two orders** (size 2): the host held a window's characters in the history's order,
  the window in the paragraphs' order; a break put in at the head, or after characters standing before the first
  break, then landed elsewhere in the window. Found by the coordinator's independent review; fixed, with a test of
  each state and both breaks. From the same review: chunks built in one pass (a large insert was quadratic), the
  property test now moves and renames characters, a `look` or tick that made nothing skips the comparison, and a
  counter clamped to 32 bits is logged.
- **A slow comparison on a large text** (size 2): 150 steps of 1 KB from another device took 198 s in a debug build,
  the comparison about 0.5 s a step at 60 KB. Found by #1042's timing. The characters both texts start and end with
  are now passed over by id before the comparison: 9.8 s in all, the comparison about 6 ms a step at 150 KB, the rest
  of the step linear (reading the author's text, building each window's). M2's load test measures it.
- **From `cargo mutants`** (size 1): a text with no break left, and provisional chunks of two sessions, had no test;
  both have one now. `<` against `<=` in the longest run is equivalent, as a character stands once in a text, and is
  excluded in `.cargo/mutants.toml` with that reason.

## Left open / not done here (draft Taiga tasks in the final report)

- `waiting`'s region and holder (#1047, #1061); a `locked` refusal's `held_by` (#1061).
- The note when the other's branch after both wrote is main: `kind` `main` or `offline` (#1063).
- Paragraph styles and chunk authors in the text a window is shown.
- `Presence`'s and `look`'s ids leaving the device mapped to kept ids (#1047, #1054).
- A character's counter past `u32::MAX` saturates in protocol 4's `CharId` (`host_to_protocol::counter`).
- `cause` covers everything a request changed in its window, the end of a session it took the lock over from
  included (`refresh`'s doc); #1055 matches its queue of edits by answer, not by event.

## What could not be run

- No browser applies these events yet (#1048, #1055); the window mirror in the tests stands in for it.
- No second device: another device's steps are made by a replica in the test and taken in as a connection would.
- A merge and a branch switch are not built (#1063); going apart is.

## Interface change

Protocol 4 (above, and the changelog). The host's `WindowEvent::StepsDeliveredInterim` is gone, `DocumentHost::receive`
returns `HostOutput`, and `replace_text` takes a token. No file or step format changes.
