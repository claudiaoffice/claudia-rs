# E18.2 · Lock sessions in the document host

Task #1044 of the first P2P cut, after D3028, D3120 and the design skeleton (`doc/notes/p2p-cut-design-skeleton.md`,
§2.1, §2.2, §2.4–§2.7, §3.1, §3.2). The document host drives the device's lock sessions: one live session per device,
which follows the window that typed last, its timers, the session hand-over at the longest time, and every way a session
ends. It proposes D3076 and D3077 (kernel calls, E18.1's block) and D3102 and D3103 (host rules), undecided until the
owner agrees their text.

| Item | Where | What it is |
| --- | --- | --- |
| `Replica::make_result_keeping_claim` | `claudia-core` | A session's result made with its claim and saved session kept: the first part of a session hand-over (D3076) |
| `Replica::begin_unclaimed_session`, `MakeError::Unclaimed` | `claudia-core` | A session that claims nothing, refused on main (D3077) |
| `Replica::move_session` | `claudia-core` | A live session saved onto another branch with its claim: step 2 of D3120's order when apart (D3077) |
| `Session::deadline` | `claudia-core` | The first second a session is over; `is_over` is now defined by it |
| `TextTyping::hand_session_over` | `claudia-composes` | Result, new claim around the caret, old release; the old session ends as usual when the new claim is refused (D3076) |
| `TextTyping::go_apart`, `come_back`, `branch` | `claudia-composes` | Typing on the offline branch without claims, and back; `From(H)` becomes `Id(first step)` (D3077) |
| `TextTyping::touches_live_session` | `claudia-composes` | Whether another window's edit touches the held characters (skeleton §2.1 step 4) |
| `TextTyping::claim_lost` | `claudia-composes` | Whether the live session's claim no longer holds (D3062) |
| `TextTyping::undo` | `claudia-composes` | Ctrl-Z in the session; ends it with nothing left to undo |
| `Sessions` | `claudia-server::host` (`document_host/sessions.rs`) | The session rules of D3102 |
| `Door`, `WindowCharId`, `ProvisionalId`, `ProvisionalName` | `document_host/sessions/door.rs` | Provisional ids resolved per window, names in runs (D3103) |
| `HostNow`, `HostOutput`, `MadeHere` | `host` | The time each request is told; what a request gave: window events, and steps and lock entries made, in order |
| `TextEdit`, `EditDone`, `EditRefusal`, `Holder` | `host` | Protocol 4's `replace_text` as the host takes it, and its answer |
| `DocumentHost::replace_text`, `look`, `undo`, `tick`, `deadline`, `receive_lock`, `settle`, `device_apart`, `with_settings` | `host` | The core's new calls; `detach` and `close` now take the time |
| `WindowRequest::ReplaceText`, `Look`; `AttachedWindow::replace_text`, `look` | `host` | The windows' new requests, and their senders for #1042 |
| `WindowEvent::Named`, `Waiting` | `host` | The two window events added (below) |

## How it works

- **One live session per device** (D3120, D3102). `Sessions` holds the document's `TextTyping` and the window its live
  session belongs to. An edit of another window is refused with `locked` (holder: the other window) when it touches
  what the session holds: a character it removes, or the character it puts text after; an `after` with no text in
  touches nothing (D3121). Any other edit takes the lock over: the live session ends first, its window gets `named`,
  then the edit is made.
- **The door** (D3120, D3103). Every character a window names is resolved first: a real id is its dot; `~k:n` of the
  live session, for its own window, is local number n; `~k:n` of an ended session of that window is the dot it became,
  until the window names a later session; anything else is `not_found`.
- **Timers.** The core is told `HostNow { wall_seconds }` with every request and reads no clock. `tick` ends an idle
  session, or hands it over at the longest time; `deadline` says when the next tick is due. The task reads the system
  clock and wakes at the deadline, after a second at most.
- **Session hand-over** (D3076). The result is made with the old claim kept, then the new session begins on the radius
  words around the caret (claiming them, its saved session written over the old), then the old claim is released. If
  the new session cannot begin, or the caret's character is hidden behind a claim that won, the old session ends as
  usual: its result is found by its saved id and not made again. #1088's `claims_stored_first` scenario and property
  test hand over in this order now, with the store failing at each write and a crash after.
- **Ends.** At the idle time; at `Detach` of its window; at a `look` of its window out of it (neither a character of the
  locked text nor the one before the stretch); at Ctrl-Z in its window with nothing left to undo in it; when its claim
  lost; when the device goes apart; at `close`, so that the opening closes cleanly.
- **A lost claim** (D3062). Checked after every request that may have made the claim lose: a lock entry received
  (`receive_lock`, for #1060), steps received (the task calls `settle` after each connection's request, as steps may
  deliver lock entries that waited for them), an edit that began a session, and a session hand-over, since a claim can be
  born lost. The window then gets `named`, and `waiting { step }` if the result is pending.
- **Apart** (D3120, D3077). `device_apart` computes H, main's heads plus the last dot of each of this author's steps
  pending on main, and calls `TextTyping::go_apart(From(H))`: an unfinished ending is finished first; the live session
  is saved onto `From(H)` with its claim; it ends there (result on the offline branch, release on main); later sessions
  are on the offline branch and claim nothing. `TextTyping` names the branch by its first step once made.
- **Saving** (Q19). `TextTyping` saves the session before every edit returns, and the host answers only after it; the
  answer goes after the events, on the one channel.
- **What a request gives** (`HostOutput`): the windows' events in order, and the steps and lock entries made here in
  the order made (result, release, claim, step of its own). Steps made here also go to every window as the interim
  `StepsDeliveredInterim`. The task sends the events; `made` goes to no connection yet (#1059, #1060).

## Window events added

Only two, as the brief asks: `WindowEvent::Named { session, names: Vec<ProvisionalName> }`, to the window the session
belonged to (protocol 4's `named`), and `WindowEvent::Waiting { step }` (protocol 4's `waiting`). Results reuse
`StepsDeliveredInterim` until #1053's text events. `Released`, `Held`, `Preview` and `People` are #1047's, #1054's and
#1061's.

## Assumptions

- The text typed in is `Key::of_document("text")` (`document_host.rs`, `TEXT`), as the existing tests use it, until
  #1046 fixes the text's key with the creating step.
- `claudia-server` depends on `claudia-composes` now, as the skeleton's §1 puts `TextTyping` in the document host.
- The settings reach the host through `DocumentHost::with_settings`, called by `documents` right after opening, so
  that `open`'s signature stays as #1043 made it; `open` alone uses the default settings.
- The deadline is on the wall clock in whole seconds, as the kernel's times are; the task wakes after a second at most,
  so a clock set back holds up a session's end by a second, not by the step back. A monotonic clock for the marks and
  the apart grace is #1061's and #1063's.
- Window undo is not in the cut's protocol (skeleton §6): `DocumentHost::undo` is built and tested, and no window
  request sends it.
- An undo in a session clears the time of its last keystroke (the kernel's rule), so the idle time then counts from the
  session's start and the next tick may end it.
- `device_apart` stores nothing: storing that the device is apart, with H, before it (step 1 of D3120's order) is
  #1063's `AuthorPlace`, and so is calling it. Until then nothing in the program calls it.
- A `look` at an id the door cannot resolve changes nothing. A `look` is not saved: it moves no cursor in the session,
  since the next edit names where it types.
- The held characters are read from the session (the character before its stretch to the last of its stretch,
  tombstones included), not from its claim, so that a session that claims nothing, while apart, is refused alike.

## Second opinion (Fable)

Asked before building, on the kernel's shapes and the host's: it chose the split session hand-over (one small kernel
call, the stretch left to the domain), a new method for sessions that claim nothing, and `move_session`; it found that
a claim can be born lost, that `From(H)` must become `Id` on every path that makes a first step, that H holds each pending
step's last dot, that an unfinished ending is finished before a move, that what is made is returned with each call
rather than buffered, that `close` must end the session, and that a `look` of another window must change nothing. All
are taken (D3076, D3077, D3102).

## Tests

- `claudia-core/tests/locks/host_sessions.rs`: the session hand-over's order and no gap at Ben's, the fallback ending made
  once, a crash after the result; moving a session apart and recovering it there; unclaimed sessions refused on main;
  the deadline.
- `claudia-core/tests/claims_stored_first/`: the session hand-over in D3076's order and going apart, with the store
  failing at each write and a crash after; in the property test too.
- `claudia-composes/tests/text/typing/`: `touching.rs`, `lost.rs`, `session_hand_over.rs`, `apart.rs`, `undo.rs`,
  `failing_sessions.rs` (the store failing in a session hand-over, a move and an undo).
- `claudia-server/tests/lock_sessions/`: each transition on a real document host over the document's file, with Ben's
  replica taking in what it makes: begin, idle, longest (25 seconds of typing, Ben holding the claim the whole time),
  the order of a session hand-over, refusal and take-over, Backspace joining a paragraph whose end is held, both ends of two
  paragraphs, `look`, detach, Ctrl-Z, a lost claim (also one delivered by a later step), a claim that loses, apart.
  `saving.rs`: a kill after every answered letter across an idle end (must not break: E18.2), a clean close, and a
  property test of two windows whose kill keeps what a clean close keeps, and whose session never outlives the window
  that typed last.
- `claudia-server/tests/window_typing.rs`: through `Documents` and `AttachedWindow`: an edit answered, a window closed
  ending its session, a `look` out of it with `named`, an edit after the stop.

## Coverage of generic code

`TextTyping`'s calls are generic over the store, and the coverage floor counts, for each function, the lines of its best
single instantiation, not the union of all. So the tests of the sessions' calls run Ana's replica on the composes
tests' failing store, left working where nothing is to fail (`on_failing_store`): one instantiation then runs both the
paths that work and those that fail.

## No interface or format change

Protocol 4, the peer protocol, the document file, the step format and the saved session's format are unchanged (a
saved session already names its branch), so there is no CHANGELOG entry. The kernel's public API gains calls and one
`MakeError` variant.
