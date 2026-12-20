# E18.3 · Typing and preview events with their text

Task #1054 of the first P2P cut, after D3120, D3123 and the design skeleton (`doc/notes/p2p-cut-design-skeleton.md`,
§2.1–§2.3, §4 "#1054"). While one window of the device types in a lock session, the device's other windows see the
session's text live as a preview, outside the history, and the real text once the session ends. It writes D3133,
undecided: protocol 4 sends a window its previews as one set. Built on #1045's branch (`e18-2-crash-recovery`), with
D3094's one `HostOutput` per command.

| Item | Where | What it is |
| --- | --- | --- |
| `PreviewsEvent { items }`, `Preview` | `claudia-protocol` (`previews.rs`) | Protocol 4's `previews`: every preview the window is to show now (D3133) |
| `PreviewData`, `Ephemeral::Preview` | `claudia-protocol` | Gone: replaced by `previews` (D3133) |
| `WindowEvent::Previews(Vec<TypingPreview>)`, `TypingPreview`, `PreviewId` | `host` (`window_event.rs`) | The host's preview, and the set a window is sent |
| `Previews` (`offer`, `own`, `welcome`, `retire`, `refresh`, `forget`) | `document_host/previews.rs` | The newest preview per id by its number, and the set each window was sent |
| `LiveText.session`, `LiveText.cursor`; `ProvisionalIdDoor::live_session` | `document_host/sessions` | k of the live session and its caret, for the preview |
| `Welcome.previews` | `host` (`document_host/welcome.rs`) | The previews of a window attached while a session lives |
| `previews_event` | `window/host_to_protocol.rs` | `TypingPreview` as protocol 4's `Preview` |
| the first `previews` after the welcome | `window.rs` | Sent only when the welcome has previews |

## How it works

- **The preview** (D3120). Built from the live session as the sessions already read it for the typing window
  (`LiveText`, Taiga #1117): `after` is `Session::before_stretch`; `char_range` the first and last of
  `Session::stretch_ids`, which include the kept characters the session deleted, since the other windows still hold
  them until the release; `text` the locked text, which is `Session::preview`; `caret` `Session::cursor`, a count of
  characters, so Unicode scalar values (D3123). Characters typed and deleted again are not in the locked text, so
  they never reach another window.
- **Numbers.** `Previews` keeps the newest preview per id with a number that grows. The device's own session is
  numbered on each time its preview changes; a new session starts again at 1 under a new id `~k`. `offer` keeps a
  preview only if its number is greater than the one kept, so one arriving late is ignored. That is the door #1061's
  peer previews (`Preview { claim, number, body }`, D3162) come in by. The number is not on the wire: the window's
  WebSocket is ordered (D3133).
- **Each window's set.** In the finishing step (D3094), after settling, the host takes in the live session's preview.
  Before the text refresh it sends each welcomed window its last set without the previews that went, or whose place
  (`after`, `char_range`) changed (`retire`), so that no preview names a character the text event deletes, as when
  the branch no longer holds the character before a stretch (`Session::keep_only`, #1115). A keystroke changes no
  place, so it sends nothing there. After
  the text refresh it sends the set again if a preview came or changed (`refresh`). The typing window is never sent its
  own session's preview. A preview that holds no character that was there before and reads nothing shows nothing, and
  is left out. At a release the set without the preview comes before the text event with the real characters, so a
  window never draws both. At a hand-over the new session's preview comes after the text event that brings the old
  one's result, which the new stretch holds.
- **When it goes.** A session that ends for any reason (idle, Enter, a caret moved out, Ctrl-Z with nothing left, a
  lost claim, apart, the typing window leaving, a hand-over at the longest time) is no longer live, so its preview is
  forgotten and the other windows are sent the set without it. A hand-over begins session k+1 at once, and its
  preview replaces k's.
- **Welcome.** A window attached while a session lives gets the set in its `Welcome`, which the host takes to be what
  it shows. The window sends it as its first `previews` right after the welcome answer, and only if it is not empty.
  Closing lets every window go without a `previews`, as without a text event.

## Assumptions

- A preview of the device's own other window has `own_window: true` and the author's name as `user`, which the
  window fills from the name it greets the author by (#1047's plumbing). #1056 draws "You are typing here in another
  window" from `own_window` alone. Peers' previews carry their user once #1061 sends them.
- The preview of a session on an offline branch is shown to the device's other windows too: they are on the same
  branch, as one device has one author (D3057).
- Every keystroke sends every preview the window shows, with its whole text. With a few people typing and stretches
  of a few words, that is small; after a large paste in a session it is not (32 KB per keystroke and window after a
  paste of 32,000 characters), until the session ends (D3133). `refresh` compares before it copies.

## How it was decided

- Fable proposed the whole set over keying `PreviewData` by `sender` or adding a claim, a number and a "gone" kind to
  it, and keeping the number off the wire. The coordinator approved building on it as D3133, undecided.
- The coordinator's review found that a `user` of null for the own window read as "another device, unknown" beside
  D3130. Fable proposed the `own_window` flag, which #1047 uses in `held` and `people` too (D3107).
- The independent review found that a changed preview could name, for a moment, a character the text event removes.
  The host now takes out a preview whose place changed before the text event, rather than leaving a rule to the web.

## Not done here

- Previews between devices, the peer body and `PreviewId::Claim`: Taiga #1061.
- The drawing of previews: Taiga #1056.
- Held words and presence (`held`, `people`): Taiga #1047.

## Tests

- `crates/claudia-server/tests/lock_sessions/previews.rs`: a second window draws the typing live and the real text at
  the release, the preview gone before the text event (the must-not-break test); deleted characters never reach it;
  kept characters deleted stay in the range; the caret in scalar values; a window welcomed mid-session; the typing
  window leaving; typing in an empty paragraph, with no range; the order at a hand-over; a lost claim; going apart;
  closing, which tells no window; the other window leaving while a session lives. `WindowMirror::drawn` draws each
  preview over the text the window holds, as the web does.
- `document_host/previews/tests.rs`: late and repeated previews ignored, sets sent only on change and never to the
  typing window, the own session numbered and forgotten, empty previews left out, a window gone sent nothing, a
  preview whose place changed taken out before the text and sent again after it.
- `window/dispatch.rs`, `window/tests.rs`: the `previews` frame, and the first `previews` right after the welcome.
