# E18.2 · Presence and locks for the device's own windows

Task #1047 of the first P2P cut, after D3120, the design skeleton (`doc/notes/p2p-cut-design-skeleton.md`, §2.3, §3.1)
and the one-device scenarios (`doc/specs/p2p-cut/one-device.feature`, "Ana's second window shows the words she holds in
the first"). Each window is shown the words the device's other window holds, never its own, and where the other windows'
carets and selections are; the window whose result waited behind another device's claim is told when it is let through.
It proposes D3107, undecided until the owner agrees it.

| Item | Where | What it is |
| --- | --- | --- |
| `HeldEvent`, `HeldWords`, `PeopleEvent`, `WindowPlace`, `CaretPlace` | `claudia-protocol` (`presence_events.rs`) | Protocol 4's `held` and `people`, whole sets (D3107) |
| `WindowEvent::Held`, `People`, `Released` | `host` (`window_event.rs`) | The window events added |
| `HeldWords`, `WindowPlace` | `host` (`document_host/presence.rs`) | What the host says of the live session's words and of a window's place |
| `Presences`, `DocumentHost::tell_presence` | `document_host/presence.rs` | What each window told and was shown; the finishing step's presence step |
| `DocumentHost::select` | `document_host/presence.rs` | Now takes the time and returns the output: a selection is shown to the others |
| `Welcome::people`, `held` | `document_host/welcome.rs` | The host's welcome carries both, so attaching sends no event |
| `Sessions::held_words`, `resolve` | `document_host/sessions/presence_reads.rs` | What presence reads of the sessions |
| `welcome::presence_events` | `window/welcome.rs` | `people` and `held` sent right after protocol 4's welcome |

## How it works

- **One comparison** (D3107). After each command, the finishing step (D3094) works out, after the text, what each
  window should be shown of the others: every other window's place, and the live session's words unless the session
  is the window's own (D3120). It compares that with what the window was last shown and sends `People` and `Held`
  where they differ, each as a whole set. A `look`, a `presence`, an edit, a take-over, the idle time, the longest
  time, a lost lock and a window that leaves are all covered, with no code of their own.
- **Held words** are the live session's character before its stretch and the first and last of its stretch, as a
  preview places them, keyed by the session's number k (`~k` on the wire, the id of #1054's preview of it). The window
  they belong to is named, so that the host can leave it out; on the wire the item is `own_window: true` with the
  author's name as `user`: "her in another window".
- **Places** hold real ids only. What a window told is kept by the ids it named; after each command each provisional
  id is resolved at the provisional id door: once `named` gave its dot it is kept as that dot, while it is of the
  window's live session it is kept and not shown, and when it names nothing here it is forgotten (#1042's review).
  A window shows a place when its caret or its selection is known.
- **Released.** Each `Waiting` the finishing step sends is kept with its window and the branch it waits on; after each
  command, a result no longer hidden behind its claim there (absent from the pending steps, or `Pending::After`, made
  after the release) is told `Released` to that window, once. The pending steps are read once per branch per command;
  a window that leaves takes its waiting results with it.
- **Refusal by what an edit touches** was built by #1044 (`TextTyping::touches_live_session`): the test "Backspace
  joins a paragraph whose end is held in the other window" is in `tests/lock_sessions/windows.rs`.

## Tests

- `tests/lock_sessions/presence.rs`: the second window is shown the held words and the first none; typing on tells
  nothing new; the mark goes at the idle time, moves with a take-over, goes when the typing window closes; a window
  attached meanwhile is welcomed with it; places from `look` and `presence`, a caret at the head; a provisional caret
  and selection shown once named; an id not found forgotten; closing the document host tells no window.
- `tests/lock_sessions/lost_and_apart.rs`: the late claim, `Waiting` then `Released` once Carl releases, to the window
  that typed only, once; nothing to a window that left; going apart lets nothing through on main, as each waiting
  result is checked on the branch it waits on.
- `tests/window_presence.rs`: through the program and its WebSocket, `held` to the other window only, `held` right
  after a later window's welcome, and `people` with a caret then a selection.

## Assumptions

- A device has one author, so every place and held stretch is the device's author's: every item is `own_window:
  true` until #1061 brings peers' presence. The host does not know the author's name, which the command line may
  set: the window task names it to its `AttachedWindow`, and the window fills `user` from it. Peers' locks still come
  as `ephemeral` presence `locked: true` meanwhile.
- `people` is built although Fable advised leaving it for #1061: #1047's description asks for it (D3107's notes).
- `people` changes when a window's real caret moves, so a window that moves its caret with the arrow keys sends the
  others an event per move; a provisional caret, the usual one while typing, sends none.

## The done-when

"Two windows on one device see each other's presence and locks live" is met at the device and its WebSocket
(`tests/window_presence.rs`), and in a browser with #1056, which draws `held` and `people`.

## Not done

- The web's drawing of `held`, `people` and `released` is #1056's; this task checked the device's side end to end over
  the WebSocket, not in a browser.
- With three or more windows, each window is shown each other window's place apart, but the held words of one session
  only, as a device has one lock.
