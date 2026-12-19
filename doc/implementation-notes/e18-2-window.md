# E18.2 · The window's WebSocket: handshake, dispatch and close codes

Task #1042 of the first P2P cut, after D3005, D3080, D3081, D3092, D3093, D3120 and the design skeleton
(`doc/notes/p2p-cut-design-skeleton.md`, §2.1–§2.5, §3.1, §4 "#1042"). The `window` module of `claudia-server` serves
each browser window's `WebSocket` at `/api/docs/{id}/ws`: protocol 4's `hello` and welcome for the cut, dispatch of the
cut's methods, the document host's events as protocol 4's, and the close codes. It writes D3104–D3106, undecided.

| Item | Where | What it is |
| --- | --- | --- |
| `Windows`, `Windows::open`, the window task | `window.rs` | One task per window: the hello, then its requests and its events until either side closes or the program stops |
| `frames` | `window/frames.rs` | D3005's framing, private: request, answer, refusal, event |
| `Close` | `window/close.rs` | Why a window closes, and its code (D3104) |
| `handshake` | `window/handshake.rs` | The hello read and checked, and why one is refused (D3104, D3105) |
| `welcome` | `window/welcome.rs` | Protocol 4's welcome from the document host's, the version's spelling (D3105) |
| `dispatch` | `window/dispatch.rs` | Each request to its method, refusals, the events while a request waits (D3106) |
| `methods` | `window/methods.rs` | `ping`, `replace_text`, `look`, `presence`, `paragraphs`, `snapshot` |
| `WindowGone`, `WindowChannels`, `AttachedWindow::why_gone` | `host` (`window_event.rs`, `attached_window.rs`) | Why a document host let a window go, told on a channel of the window's own before its events end |
| `WindowId::number` | `host` | The window's number, protocol 4's connection id |
| `AttachedWindow::version_vector_now`, `select`, `event_now` | `host/attached_window.rs` | The version now, the selection, an event without waiting |
| `WindowRequest::VersionVectorNow`, `Select`; `DocumentHost::select`, `selection`, `version_vector` | `host`, `document_host/selections.rs` | The document host's side: it keeps each window's selection, for what the others are shown (#1047, #1061) |
| `AttachedWindow::replace_text`, `shown_text` send at once | `host` | The answer a future that borrows nothing, so that the window reads its events while it waits |
| `axum`'s `ws` feature, `deny.toml`'s three skips | `Cargo.toml`, `deny.toml` | tungstenite 0.29 on rand 0.9, as #1041's note foresaw |
| `HarnessWindow.talk`, `test_window_socket.py` | `tests/e2e/devices` | A Chromium page speaks protocol 4 to a real device |

`window/host_to_protocol.rs` is #1053's (the mapping of ids, events and refusals); this module calls it.

## How it works

- **The route.** `web::router` gives every upgrade of `/api/docs/{id}/ws` to `Windows::open`, which serves it in a task
  of its own, with frames of 16 MiB at most. `Program::serve` turns its shutdown into a `watch` that every window
  task watches, and each closes itself with 1001: `axum`'s graceful shutdown does not wait for a `WebSocket` once it
  is upgraded (found while testing; #1043's hand-over note said it did, corrected there).
- **The hello** must come within 5 s. A `protocol` other than 4, or none, is refused before the rest is read, as
  protocol 3 did (D2162), so that the web can tell a protocol 3 server. `create: true` makes a document
  (`Documents::create`), otherwise the window attaches to the URL's id (`Documents::attach_window`). The welcome comes
  from the document host's (D3113) and the author's name the program read (D3105).
- **A request** is read, dispatched and answered before the next is read (D3106). A method that waits for the document
  host waits in `dispatch::awaiting`, which sends the events that come meanwhile, then every event waiting once the
  answer is there: the document host sends a request's events before its answer, so they are all in the channel by
  then. `look` has no answer of its own; a version read behind it on the same ordered channel stands in for one.
  `replace_text`, `paragraphs`, `snapshot` and `ping` read the version now after their answer.
- **Events.** Each `WindowEvent` goes out through `host_to_protocol`: `text`, `named`, `waiting`, `connected`,
  `other_waited`, `offline_branch`. Only `text` and `named` are sent by the document host in this build.
- **The close.** A document host tells a window why it lets it go before its channel of events closes, on a
  `oneshot` of the window's own (`WindowGone`): it fell behind (1011), a write failed (4513), or the program stops
  (1001). A panic tells nothing, which the window takes for a document host that ended (4512). A window that closes
  itself is read on, for a second at most, until its close is answered.
- **Waits.** Every frame sent to a window has 5 s (`SEND_WAIT`), the close 1 s (`CLOSE_WAIT`): a window that reads
  nothing is taken for gone, so that it holds up neither its task nor the program's stop. The hello has 5 s, a field
  of `Windows` that the tests shorten.

## Decisions

- D3104: the close codes, 1011 for a window that fell behind, no refusal at a hello as the program stops.
- D3105: the hello ignores the password, the welcome's `user` is the device's author, `create` ignores the URL's id,
  and the rest of the welcome for the cut, the version's spelling with it.
- D3106: one request at a time, events before each answer, `look` behind a version read; `not_in_this_build`,
  `unknown_method`, and a malformed frame answered with the `WebSocket` left open.

## New dependencies (coding standards §7)

Both are test-only (`dev-dependencies`), already in the tree through `axum`'s `ws` feature, maintained by their
projects (snapview, rust-lang) with releases this year, and pass `cargo deny`; MIT, or MIT or Apache-2.0, which fit
GPL-3.0.

| Crate | Licence | Why | The alternative |
| --- | --- | --- | --- |
| `tokio-tungstenite` 0.29 | MIT | A WebSocket client for the tests, the one `axum` serves with; `connect` only | A client by hand over a `TcpStream`: the handshake, masking and frames |
| `futures-util` 0.3 | MIT or Apache-2.0 | `SinkExt` and `StreamExt` for that client; `sink` only | The traits' methods called by hand with `poll_fn` |

## Second opinions (Fable)

Given the web's expectations (`intercom`), `closeMessage` and `FINAL_CLOSES`, D3005, `close.rs` and `handshake.rs`:
fell behind with 1011, not 1013 (taken); the close alone at a stopping hello, as the web takes `unavailable` as final
(taken); the password ignored, the device's author as `user`, `create` ignoring the URL's id, a malformed frame
answered with the socket open, `set_locale` not in this build: agreed. It noted that a window truly too slow reconnects
every second for ever, accepted for the cut.

## Agreed with #1053 and #1048

In the shared file `intercom` (not in git), each side's "agreed" line written:

- with #1053: `ErrorCode`/`ProtocolError` in `claudia-protocol`, the envelope private here; `ShownTextNow` #1053's,
  `Select` (the window's selection) this task's; the mapping in `window/host_to_protocol.rs`, `pub(crate)`, ids as
  16 lowercase hexadecimal digits of the opening or `~k`, step and branch ids in D3110's form (D3130); `Version` this
  task's.
- with #1048: the hello and its refusals, the close codes of D3104, `presence` served and `set_locale` not in this
  build, the welcome's `doc` after a create (the web reconnects to it), and how to start a device. #1048 checked the
  handshake end to end from the web.

## Assumptions

- `look`'s `words` is not read: the radius is the device's setting (D3028).
- `presence` takes the first text region as the selection and passes over regions of other kinds; more than 16 regions
  are refused, as protocol 3's `max_regions`.
- `paragraphs` answers `styles` `{}`, `lists` and `schemes` `[]`; `snapshot` answers no proposals and an A4 page with
  margins of an inch (595 276 × 841 890 mpt, 72 000 mpt): composes has none of them yet (M4, M10).
- A version read after a document host ended answers the version the window attached at: the window closes next.
- A window number past `u32::MAX` would be sent as `u32::MAX`, protocol 4's connection id being a `u32`.

## Tests

- `tests/window_handshake.rs`: the welcome; another or no protocol (4426, before the password); a first frame that is
  no hello, or binary (4400); no such document (4404) and no document id (4400); a hello that creates;
  the author's other windows in `people`; a stop closing a welcomed window and one still to say hello (1001); a window
  that closes answered and detached.
- `tests/window_methods.rs`: not in this build, unknown, hello twice; a malformed frame answered and the socket open;
  `ping`; `replace_text`'s text event with its cause before its answer, and a provisional cursor; its refusals
  (spelling, an id not here, a provisional id not known, too long, a missing field); `look` inside the held words, and
  out of them with `named` before its answer; `presence`; `paragraphs` ending the session first; `snapshot`.
- `tests/window_selection.rs`: the document host keeps a selection, forgets it at a detach.
- `AttachedWindow::why_gone`, in the tests where each case happens: a window that fell behind and the stop
  (`tests/document_host.rs`, and told so in `host/tests.rs`), a failed store (`failing_stores/steps.rs`), a panic
  (`failing_stores/panics.rs`).
- `window/tests.rs`, windows served there over a real socket: a failed store (4513), a panic (4512), a document host
  that ends as a hello opens it (4512 as a refusal), `paragraphs` as the document host ends, no hello in time whatever
  the window pings (4408, a wait of 0.2 s, the window reading as it pings and writing nothing after the close), a
  window that reads nothing ending its task after the stop, and another window's events waiting once an edit is
  answered.
- 1011 is tested in its parts, as a window that reads nothing falls behind only once the system's socket buffers
  fill, which Windows does otherwise than Linux (found by CI on Windows): the document host lets a window whose channel
  is full go and tells it so (`host/tests.rs`, `tests/document_host.rs`), `Close::of` makes that 1011, and the same
  path from what the window is told to its close frame is tested over a real socket by 4513 and 1001.
- Unit tests: `frames`, `handshake` (versions, refusals for each way a document is not opened), `welcome` (version,
  colours).
- `tests/e2e/devices/test_window_socket.py`: a Chromium page on a real device creates a document, types, looks, pings,
  is refused `undo`, and the text stays once it closes; a hello of protocol 3 is closed with 4426.

## Found while building

- **`look` answered before its events** (size 2): the first build answered `look` at once, so `named` came after the
  answer; found by its test, fixed with the version read behind it.
- **A window's close not answered** (size 1): the task stopped reading at the window's close, so the browser saw 1006;
  found by the device harness.
- **Two tests on one scratch folder in #1053's branch** (size 1), told to #1053, fixed there.
- **Chromium refuses a page that is not on 127.0.0.1 a socket to it** (Local Network Access): the harness loads a page
  of the device first.
- **A window that reads nothing kept its task alive for good** (size 2), as a send to it waited for ever; found by the
  coordinator's review. Every send and the close now have a wait. It did not hold up the program's stop:
  `axum`'s graceful shutdown does not wait for an upgraded `WebSocket`, against what #1043's hand-over note said.
- **A close not answered before the socket was dropped showed as 1006 on Windows** (size 1): the window task now
  reads on until the window answers its close, within the close's wait; found by CI on Windows.
- **A socket test of 1011 depended on the system's socket buffers** (size 1): on Windows the send gave up first and
  the window saw 1006; found by CI on Windows. 1011 is now tested in its parts.
- **1011 against 4512 or 4513 was told by a 100 ms timer** (size 2), which a loaded machine could get wrong; found by
  the same review. The document host now tells the window why.
- **Typing 32 767 characters takes 9.6 s in a debug build** (not this task's): the kernel's `Session::type_text` finds
  the cursor's slot by a scan per character, so a long insert is quadratic. Told to #1053 and the coordinator; this
  task's test of the limit no longer types it.
- **Taking in another device's steps slows as the text grows** (not this task's): about 140 ms a step at 150 KB, in the
  document host's comparison of each window's text. Told to #1053.

## Left open / not done here (draft Taiga tasks in the final report)

- The welcome's `presence`, and `joined`/`left` when another window of the document comes or goes: the document host
  has no event for them yet (#1047, #1061); `held_by` with them.
- `set_locale` and the other M2 methods, once the owner adds them to the cut.
- A window that keeps falling behind reconnects every second (D3104).
- `look`'s and `presence`'s ids leaving the device as kept ids (#1047, #1054; D3120).

## Mutants excluded

- `AttachedWindow::select` with nothing: the selection is kept for what others are shown, which nothing reads until
  #1047. The selection holds `WindowCharId`s, which may be provisional and are not renamed at `named`: #1047 maps them
  to kept ids before they leave the window.

## What could not be run

- The web does not type through it yet (#1048 checked the hello, the welcome and create; #1055 types): the harness's
  page speaks protocol 4 by hand.
- No document host sends `waiting`, `connected`, `other_waited` or `offline_branch` yet (#1059, #1060, #1063): their
  frames are tested as frames, not sent end to end.

## Interface change

The program serves windows at `/api/docs/{id}/ws` (no more HTTP 501), with protocol 4's handshake, the cut's methods
and the close codes of D3104. No file or step format changes.
