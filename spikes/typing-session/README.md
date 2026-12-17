# typing-session

A spike for Taiga #1050: how typing in the browser maps onto the kernel's **lock session**. It runs the
recommendation of D3120 on one device, in one window. The core names the characters typed in a session by
**provisional ids** (`["~k", n]`). When the session ends, it tells the window which real id each one became (`named`).
The window renames them, and nothing it draws moves.

The kernel is the real one: `claudia-core` by path, so the session, the claim, the result step and its dots are
`crates/claudia-core`'s own. The document host is in `src/host.rs` and the window in `static/index.html` (plain
JavaScript, no build). They talk over one WebSocket with messages shaped like protocol 4's `replace_text` and its
text events. The coding standards do not apply here; the spike is outside the Cargo workspace.

## Run it

You need Rust (the repository's toolchain). From this folder:

```sh
cargo run --release
```

Then open http://127.0.0.1:7050/ in a browser. Options, all optional:

| Option          | Default | What                                                                    |
| --------------- | ------- | ----------------------------------------------------------------------- |
| `--idle-ms`     | 1500    | A session ends after this long without a keystroke (D3028)              |
| `--longest-ms`  | 60000   | ... and at the latest after this long, while you keep typing            |
| `--latency-ms`  | 0       | Each message waits this long on its way, both ways, to make races show |
| `--radius`      | 3       | Words held on each side of the caret, within its paragraph (D3121)      |
| `--port`        | 7050    |                                                                         |

Times are in milliseconds here, so that a session ends after a second or two. The kernel's own unit is seconds, and it
does not care.

## What to look for

1. **Type, pause, type on.** Click at the end of "Hi ", type `hello`, wait for the idle time, type ` world`. Watch the
   text and the caret at the moment of the release (the log says `named ~1`): neither moves, nothing blinks. With
   "colour by kind of id" on, provisional characters are yellow and turn white at the release. Grey ones are typed but
   not answered yet, so they have no id at all. Hover a character to see its id. Under the text, a green line checks
   every release: the same text, and the caret at the same offset.
2. **What another device sees.** The second box shows the history's text, with the live session's preview in yellow:
   what peers would draw. It never holds a provisional id.
3. **Select across a release.** After 1, select `lo w` with Shift+← and press Backspace. If you are quick, "lo" has real
   ids and " w" provisional ones of the live session, and one request carries both. The log then shows
   `2 typed and deleted again got none`: those two characters never had a real id.
4. **The race.** Start with `--latency-ms 300 --idle-ms 1200` and press **▶ play the example**. It types #1050's
   example with the timing that puts the space on its way just as the core ends the first session. Its request names
   `[~1, 5]`, a provisional id of a session that has just ended, and the core resolves it to the real id. In the log,
   `→ replace_text {"after":"[~1, 5]", …}` comes before `← named ~1`.
5. **The longest time.** Start with `--longest-ms 2500 --latency-ms 60` and type without pausing for several seconds.
   The session is handed over while you type (`ends (the longest time)`), and the text and the caret stay still.
6. **Enter and Backspace at a paragraph's start** (D3073, D3121). Press Enter: the session ends at once, and the new
   paragraph's break has a real id. Put the caret at the start of a paragraph (after its `¶`) and press Enter. A new
   empty paragraph comes above, and the caret stays with the text. Backspace there joins the paragraph to the one above.
   At the very start of the first paragraph, Backspace does nothing and Enter puts the new break at the head
   (`after: null`, D3122).

Reloading the page ends the session and starts again from the history: the document lives as long as the program does.

## What it leaves out

- **The kernel's session as D3120 would change it.** The spike may not touch `crates/`, so the host keeps a mirror of
  the session's slots, with a local number for each new character. It applies the same rules as `session.rs`
  (`Live::slots` in `src/host.rs`). It checks the names against the replica at every release (`IDS WRONG` in the log
  if not). Undo inside a session is left out: an undo restores an earlier copy of the slots, which the mirror does not
  follow.
- **Peers.** One device, one window, an in-memory store. The "other device" box is drawn by the host; nothing goes over
  a network. Two windows at once are not supported: a second one ends the first one's session.
- **Previews as events.** The other device's view is sent as plain text, not as protocol 4's `preview` event with
  `span`, `after` and `caret` (D3120 says what that event needs).
- **The rest of the editor.** No IME or composition, no Home/End or up/down, no Ctrl shortcuts, no paste, no styles.
  Characters outside the Basic Multilingual Plane work but are not tested.
- **Typing queued behind another action is not drawn until that action is answered.** Typing after a click, an arrow
  or Enter waits one round trip. With `--latency-ms` that shows; on one device it does not.

## What the spike found

- **A client bug, and the rule it gives.** The window first let its typing request go when its insert event came,
  before the answer. A second request could then start, and the first answer overwrote it. Under the longest-time
  hand-over the text came out scrambled. The rule for the web: one typing request at a time, ended by its answer and
  never by its event, and never an id guessed ahead (Fable's condition, D3120).
- **The stretch must hold the paragraph's break.** With words alone, a stretch at the head of the text was empty and
  claimed nothing, and Enter at a paragraph's start fell outside the stretch. D3121 cuts the stretch to the paragraph
  and takes its break in.
- **The head of a text cannot be held.** An insert there goes after no character, so no claim meets it. The spike shows
  Enter at the head working, but nothing keeps a peer from typing there at the same time.
