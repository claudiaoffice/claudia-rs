# The first P2P cut: a design skeleton

Dec 18, 2026 · draft for the owner, after Steps 0 and 1 of the cut (`2026-12-16-p2p-cut-plan.md`, Taiga tag `p2p-cut`)

The architecture note (`p2p-cut-architecture.md`) says which modules the `claudia` program has and who owns what. This
note goes one level down: how the modules meet, message by message, so that every remaining task of the cut is built
against one shape. It is a note, not a decision. Each choice is marked:

- *decided* (D…): a current decision says so;
- *follows from* …: no decision says it in so many words, but it follows from the ones named;
- *open*: a question for the owner, listed with options and a recommendation under "Open questions".

Type sketches are Rust, names and fields only, no bodies. Their names are proposals for the task that builds them;
they follow the owner's rule of composite words (2026-12-18): `StepChunk`, `TextChunk`, `TextAnchor`, never one word
with two readings. What crosses into protocol 4 is named in protocol 4's words.

The worked examples use the scenarios' text, `doc/specs/p2p-cut/`: "The quick brown fox jumps over the lazy dog" and
"Far away", Ana on device A, Ben on device B, 3 words of radius, idle 2 s, longest 10 s.

## Contents

1. What stands, in one picture
2. The flows
3. The seams
4. The remaining tasks
5. Open questions
6. Out of the cut
7. Order of work
8. Decisions to write

## 1. What stands, in one picture

```text
 browser window (composes)                                               other device
   │ protocol 4 over WebSocket                                               ▲
   ▼                                                                         │ peer protocol 0.1 over TCP
 window task ─WindowCommand─►┌──────────────── document host ───────────────┐ (D3160–D3164)
 (one per window)            │ synchronous core: HostCore                    │◄─PeerSteps── connection task
             ◄─WindowEvent── │   Replica<JsonLinesStore>   (claudia-core)    │◄─PeerPresence (one per connection,
                             │   TextTyping                (claudia-composes)│──PeerEvent──►  per document, D3161)
                             │   ShownText per window      (host)            │
                             │ thin tokio task: channels, deadline           │
                             └───────────────────────────────────────────────┘
                 documents: DocumentId → HostHandle, run id per document, diallers, panic watch
                 DocumentFolder: document.jsonl, session, author.toml, openings.toml, replica id, place
```

What is on main or in review, and what this note builds on:

| Piece | Where | State |
| --- | --- | --- |
| Kernel: `Replica`, `Session`, `Store`, branches, locks, recovery, opening ids | `claudia-core` | main (D3020–D3074) |
| The program, data folder, settings, document folder | `claudia-server::program` | main, pull request 36 (D3080–D3086) |
| A document as one JSON Lines file, the saved session beside it | `claudia-document-file` | main, pull request 38 (D3087, D3088) |
| Typing by provisional ids, breaks as steps of their own, `after: null` | D3120–D3122 | current |
| The wire between devices | D3160–D3164 | current, nothing built |
| Text model: `paragraphs`, `TextChunk`, `TextAnchor` | `claudia-composes`, pull request 40 | in review (D3123, D3124 undecided) |
| Editing: `TextTyping`, `ReplaceTextCommand`, `SessionChar` | `claudia-composes`, branch `e18-3-editing-text` | being built (D3125, D3126 undecided) |

## 2. The flows

Each flow is a numbered sequence across modules and devices. W = window task, H = document host, C = connection task,
K = kernel (`Replica`), T = `TextTyping`, S = the store.

### 2.1 Ana types a letter and it shows in her window

Ana's caret is after "brown" (`A17`, say); no session is live.

```text
browser          W                 H (HostCore)                     T / K / S
 draw " " at once
 replace_text{after:A17,text:" "} ─►
                 ReplaceText{window 1, token 7, edit} ─►
                                   window 1 owns no live session; the edit names
                                   nothing a session of another window holds
                                   T.replace_text(K, command{author, after: Dot(A17)}, now)
                                                           ─► no live session: begin_session on
                                                              "The quick brown fox jumps" (radius 3,
                                                              this paragraph only, D3121), claim it (K),
                                                              type " ", save_session (S, synced)
                                   ◄─ TypingOutcome{ended: None, step: None, caret: Local(1)}
                                   session ~1 of this opening; window 1 now types in it
                                   ShownText of window 1: insert ~1:1 " " after A17
                 ◄─ WindowEvent::Text{cause 7, [insert after A17: ~1:1 " "]}
                 ◄─ EditDone{caret: ~1:1}
 ◄─ insert event, then answer {cursor: ["~1",1]}
                                   other windows: held words, preview; peers: claim (live), preview
```

1. The browser draws the letter at once and sends `replace_text`; one edit is on its way at a time (D3120, decided).
2. W turns protocol 4 into a `WindowCommand::ReplaceText`, naming characters as `WindowCharId`s (§3.1).
3. H resolves provisional ids at the door (D3120, decided): `~k:n` of the live session k is `SessionChar::Local(n)`;
   of an ended session, the dot `named` gave; otherwise `not_found`.
4. H refuses, with `locked`, an edit of another window of the device that names a character the live session holds
   (D3120, decided: the claim is the device's own, so the host refuses, not the kernel).
5. H calls `TextTyping::replace_text`, which saves the session before it returns (D3120, D3125).
6. H works out the window's events by comparing what the window holds with what it should now show (§3.1, *open*: Q4)
   and sends them before the answer (D3005: events before the answer).
7. H sends the claim, a new lock entry, to every connection as soon as `begin_session` returns it (D3050: stored first,
   D3162: live), and the preview to every other window and connection (§2.3).

Later letters: the window sends `replace_text { after: ["~1",1], text: "red" }`; H resolves `~1:1` to `Local(1)`;
T types it into the live session.

### 2.2 The session ends at the idle time and the step reaches Ben

```text
 H: deadline = last keystroke + idle                (Session::is_over, D3069)
 1 thin task wakes at the deadline, HostCore::tick(now)
 2 T.end_session(K) → EndedSession{step A30, names [(1,A30),(2,A31),(3,A32),(4,A33)]}
                      K: result made (one step, D3068), stored, delivered; release stored, delivered
 3 window 1: WindowEvent::Named{session 1, [~1:1..4 → A30..A33]}     (D3120: the window renames; draws nothing new)
 4 other windows: ShownText compares: preview gone, " red" now real → Text{[insert after A17: A30 " red"]}
 5 every connection: PeerEvent::Steps([sealed A30]) then PeerEvent::Locks([sealed release])
                                                                            │ frames (D3160)
 Ben's C ─ PeerSteps::Steps ─► Ben's H: unseal, K.receive step by step (D3162), windows served between
 6 Ben's H: delivered [A30] → Ben's windows: Text{[insert after A17: A30 " red"]}; then the release:
   claim and preview forgotten → held words go (WindowEvent::Held), preview goes
 7 Ben's H passes A30 and the release on to its other connections, never back (D3162)
```

The step travels as the bytes the store keeps (D3160); `connection` never unseals. Ben's window gets the real ids at
once and never sees a provisional id (D3120).

### 2.3 Ben's window shows Ana's caret, held words and preview

```text
 Ana's H, after each keystroke and caret move:
   presence of this opening: { author, name, colour, branch, windows: [{window 1, caret, selection}] }
     – provisional ids are mapped to kept ids before they leave (D3120): a caret on ~1:3 goes out as the
       character before the stretch, and the preview's caret counts the rest
   preview of claim A29: { after: A14, span: A15..A26 (kept ids), text: "brown red fox jumps", caret: 9 }
 Ana's C: keeps only the latest presence per opening and preview per claim; sends them before waiting steps (D3162)
 Ben's C ─ PeerPresence ─► Ben's H (served before steps): keep greatest number per opening / claim
 Ben's H → Ben's window:
   WindowEvent::People   Ana's caret after "lazy", with her name     (protocol 4: presence event)
   WindowEvent::Held     claim A29: the words "quick brown red fox jumps", held by Ana   (presence, locked: true)
   WindowEvent::Preview  "brown red fox jumps" in place of the span                      (preview event)
```

1. Presence is keyed by the opening id, previews by the claim's id; both have a clear header and a body with a format
   byte (D3162, decided). The body is #1061's (§3.5).
2. Ben's H shows presence and previews only of people on Ben's branch (follows from D3061 and the scenario "both wrote",
   where neither window shows the other's caret). So the presence body names the branch (*follows from*; §3.5).
3. Held words are the claims `K.claims(branch)` that still hold here: not released, not lost, no older than the longest
   time on the claim's clock (D3065) and no longer than arrival plus the longest time on the monotonic clock (D3164).
   H keeps the deadline at which each mark ends (D3164: "a deadline the document host keeps").
4. A preview may come before its claim; it is kept until the claim comes, at most the longest time (D3162).
5. Own windows: the device's other window gets the same three events, with the holder "her in another window" (D3120,
   one-device scenarios). The window that types sees no mark of its own lock (D3120).

### 2.4 Enter, and Backspace at a paragraph's start

Enter after "brown" while session ~1 is live (D3121, decided):

1. The window sends `replace_text { after: ["~1",3], text: " " }`.
2. H resolves `~1:3` to `Local(3)`; T sees a break put in, so it ends the live session first (result step A30, release,
   names) and makes the edit as one step of its own, A34, checked for held parts where it is made (D3065).
3. H sends: `named` for ~1 to window 1, then `Text{[paragraph break A34 after A32]}` and the answer `cursor: A34`.
   Peers get A30, the release, A34, in that order.
4. Typing that follows begins session ~2 in the new paragraph.

Enter at the very start of "Far away" (its break is `B1`, the character before it `A44`, the last of the paragraph
above): the window sends `replace_text { after: A44, text: " " }`; the step puts the new break before `B1`; the
text keeps `B1`'s id; the window keeps its caret after `B1` (D3121; D3125 says the window ignores the answer's caret
here; whether protocol 4 should carry a flag instead is *open*: Q9). At the first paragraph: `after: null` (D3122).

Backspace at the start of "Far away": `replace_text { after: A44, remove: { from: B1, to: B1 }, text: "" }`: a step of
its own that deletes `B1`; the paragraphs join (D3034). Refused with `locked` only if someone else holds a part it
touches, which the scenario "Backspace joins a paragraph whose end is held in the other window" shows is not the case
for a held end of the paragraph above (D3121: a session never holds a break inside its stretch).

### 2.5 A refused edit (`locked`)

Ben's window shows Ana's held words; Ben types "x" after "quick".

1. Ben's window refuses before drawing: the place is marked held (D3120, decided). Nothing reaches the device; the
   window shows "Ana is typing here" next to the caret.
2. In the race (the claim reached Ben's device after the keystroke was drawn): Ben's H calls T; the kernel refuses
   `begin_session` with `MakeError::Held { claim }`; T returns `TypingFailure::Make(Held)`; H answers `locked` with the
   holder, and sends `named` first if a live session was ended on the way (D3125). The window takes the letter and
   those queued behind it at that place away (D3120).
3. Own device: Ana's second window types inside the words her first window holds: H refuses with `locked` before T is
   called (step 4 of §2.1), holder "you, in another window".

The race between devices that both claim (two-devices.feature, @extended): both claims are made; on receiving the other's
claim, each H asks the kernel whether its live claim lost (D3062, smaller stamp wins); the loser's H ends its session at
once: `named`, then `waiting { step }`, and the window marks those words as waiting (D3120). At the winner's release,
the kernel releases the pending step; H sends `released { step }` to the author's windows, and a short note to both
(*follows from* the scenario; how the winner's window learns it is #1056's, §4).

### 2.6 A device goes apart and comes back

When a device is apart is *open* (Q1). The sequence below holds for any answer.

**Going apart** (D3120, decided; the order survives a kill):

```text
 Ana's C: no byte for 3 s → closes "quiet" (D3164) → ConnectionClosed to H
 H: no connection of the document is caught up → the device is apart
   1 store the place: apart, H = main's heads + own pending steps (DocumentFolder, §3.3)
   2 K: set the live session's branch to From(H) and save it        (kernel call to build, #1044)
   3 T.end_session: result on From(H) starts the offline branch Id(R); release on main (D3061)
   4 windows: Connected{false} → the bar "Not connected to other devices"; Named for the session
     others' carets, held words and previews go at once (#1099, superseding Q14/Q20 in the scenarios)
 later letters: TextTyping on the offline branch; begin_session told to claim nothing (kernel call to build)
```

**Coming back, only one wrote** (Ben typed "!" while apart; Ana typed nothing):

1. Ben's dialler dials again within about a second (D3164); hello, have, catch-up both ways (D3162).
2. Each end sends `caught up` before any live step or lock entry (D3162: catch-up, then live).
3. On receiving `caught up`, Ben's H ends any live session on the offline branch first (D3120), then asks: does the
   history hold a step, on any branch, that Ben's offline branch does not hold (D3120, Fable's test, not
   `went_on(offline, Main)`)? No: main did not move, Ana wrote nothing. So Ben's H merges the offline branch into main
   (`K.merge`), one step (D3027 as amended), and puts Ben back on main. The merge waits if a claim on main touches what it
   brings in (D3065); H tries again at that claim's release.
4. Ana's H receives the merge step on main; Ana's window gets the "!" as an insert. Ben's window sees nothing change.
5. Both windows: `Connected{true}`, the bar goes, carets come back (presence comes first, D3162).

**Coming back, both wrote** (#1099, the owner's answer of 2026-12-17; to be written as a decision by #1063):

1. As above to step 2.
2. Ana's H: the history holds Ben's offline steps, which Ana's offline branch lacks → both wrote. Ana stays on her
   branch; nothing is merged. Ben's H decides the same on its side.
3. Each window gets the note "Ben also wrote while you were apart …" (mirror for Ben). How a device tells this for the
   other's branch, and for a device that had no offline branch of its own, is *open* (Q3).
4. From then on Ana and Ben are on different branches: neither sees the other's caret, held words or previews (D3061:
   a claim covers its branch; presence filtered by branch, §2.3). Ana's sessions on her started branch, now connected,
   claim again (D3061).
5. Ana's later typing still travels to Ben as steps on her branch; it changes nothing Ben's window shows.

What Ana types after `caught up` is not writing while apart (two-devices.feature, @extended): the decision uses the
history as of `caught up`, and live steps come after it (step 2).

### 2.7 A crash mid-session and recovery

Ana's device is killed half a second after her last letter (two-devices.feature, @core).

```text
 before the kill: every letter answered was in the saved session (D3120: saved before the answer)
 Ana's window: WebSocket closes → "lost the connection to her device", refuses typing, reconnects by itself
 Ben's C: connection closed at once (the system closes it) → Ben's H: presence that came only on it forgotten;
   Ben's device has no caught-up connection → apart (Q1); Ana's held words and preview go (#1099)
 Ana's device starts again; documents opens Ana's document host when the window's hello names the document
   1 DocumentFolder::open: author, new opening id O2, list of openings not closed cleanly [O1]   (D3086)
   2 JsonLinesStore::open(file, session); Replica::open(O2, store); set_lock_times              (D3087, D3088)
   3 K.recover([O1]): ends the saved session onto its branch (main) as a step of O2,
     releases O1's claims                                                                      (D3074)
   4 only when recover returned Ok: remove_openings([O1])                                      (#1045, from #1088)
   5 only now: windows are welcomed, connections attached; the step and releases go out in catch-up
   6 before O2's first claim: add_this_opening (on the disk before it returns)                 (D3086)
 Ben's device: catch-up brings the recovered step and the releases; Ben's window shows " red" without a mark
```

1. Recovery runs before any editing (D3074, decided), and before any window or connection is served (*follows from*:
   otherwise an old claim refuses Ana's own typing, or a peer gets steps before the recovered result).
2. A store whose flush failed refuses every later write (D3087); the document host then closes the document (§3.3).
3. Two crashes in a row: the list keeps both openings; recovering again goes on from where it stopped (D3074).
4. With Ben typing in Ana's words while her device is down (@extended): Ben's device is apart, so Ben types on his
   offline branch; Ana's recovered result is on main; on meeting, Ben's test finds a step his branch lacks (the
   recovered result): both wrote, each keeps their own (§2.6).
5. Clean close: the document host ends the live session, the claims are released, the opening is removed from the
   list, and presence with no places goes out (D3162).

### 2.8 Creating, opening, and a first replica from a peer

**Create** (#1046): the window's `hello { create: true }` → documents draws the id, makes the folder,
`DocumentFolder::open` writes the author id before the store is first made (D3086), `JsonLinesStore` creates the file's
first line atomically (D3087), and `Replica::create` makes the creating step with the first paragraph break (D3055,
D3045). The welcome says `created: true`. The document's id in the URL is the creating step's dot in a form safe for
file names and URLs (D3086: letters, digits, `-`, `_`; its form is #1046's).

**Open:** documents finds or starts the document host (never two for one store, D3081); the host recovers (§2.7),
then answers the window's join with the welcome: the paragraphs, people, held words and whether it is connected.

**First replica** (#1062; what starts it is *open*: Q6):

```text
 Ben's device has no folder for document D; Ana's device has D and is given as a device address
 1 documents opens a document host for D on no store yet ("first replica")
 2 the dialler dials Ana's address: hello{document D, run id, step formats}; Ana's listener routes by D (D3161)
 3 have{empty, empty} → Ana's H sends presence, then catch-up in parts of ≤ 64 KiB or 200 steps, creating step first
   (store order, D3162), then lock entries with the floor in one message (#1029), acknowledgements, caught up
 4 Ben's H: makes the folder and the file when the creating step arrives; receives step by step; have after each part
 5 at caught up: Ben's windows can be welcomed; Ben's device passes on to a third device (chain of three, D3162)
```

## 3. The seams

### 3.1 Window ↔ document host

*Decided:* one task per window, reaching the document host only through channels; events out on one bounded channel
per window, filled without waiting, a window that falls behind is closed; join answers with what is there and
subscribes in one command (D3081). `host` does not use `claudia-protocol`; `window` turns the host's events into
protocol 4 (D3080). Windows are served before connections (D3081).

```rust
/// One window of this device on one document; protocol 4's `ConnectionId` for it.
pub struct WindowId(u32);

/// A character as a window names it: a real id, or a provisional id of a lock session of this opening (D3120).
pub enum WindowCharId {
    Real(Dot),
    Provisional(ProvisionalId),
}
/// `["~k", n]`: the n-th character typed in this opening's k-th session.
pub struct ProvisionalId { session: u64, local: u64 }

/// The request's id, echoed as `cause` (D3011).
pub struct RequestToken(String);

pub enum WindowCommand {
    Join { window: WindowId, events: mpsc::Sender<WindowEvent>, answer: oneshot::Sender<Result<WindowWelcome, JoinRefusal>> },
    Leave { window: WindowId },                       // closed or reloaded: ends its session at once (D3120)
    ReplaceText { window: WindowId, token: RequestToken, edit: TextEdit, answer: oneshot::Sender<Result<EditDone, EditRefusal>> },
    Look { window: WindowId, at: Option<WindowCharId> },   // caret; leaving the held words ends the session (D3028)
    Paragraphs { window: WindowId, answer: oneshot::Sender<ShownText> },   // ends a live session first (D3120)
}

/// Protocol 4's `replace_text` (D3122: `after` may be the start of the text).
pub struct TextEdit { after: Option<WindowCharId>, remove: Option<(WindowCharId, WindowCharId)>, text: String }

pub struct EditDone { caret: Option<WindowCharId>, waiting: bool }
pub enum EditRefusal { NotFound, Locked { holder: Holder }, TooLarge, DocumentClosing }
/// Who holds words: another device's author, or this device's other window.
pub enum Holder { Person { opening: OpeningId, name: String }, OtherWindow }

pub struct WindowWelcome {
    document: DocumentId, window: WindowId, author_name: String, colour: String,
    branch: BranchLabel, text: ShownText, people: Vec<PersonPlaces>, held: Vec<HeldWords>, connected: bool,
}

pub enum WindowEvent {
    Text { cause: Option<RequestToken>, operations: Vec<ShownTextOperation> },
    Named { session: u64, names: Vec<ProvisionalName> },        // to the typing window only (D3120)
    Waiting { step: Dot, holder: Holder },                      // D3012, D3120: own result pending
    Released { step: Dot },
    People(Vec<PersonPlaces>),                                  // carets and selections, own windows and peers
    Held(Vec<HeldWords>),                                       // marks: claims of others, own other window's session
    Preview(Vec<TypingPreview>),
    Connected { connected: bool },                              // D3164: a protocol 4 event, for #1048 and #1061
    OtherWroteApart { author_name: String },                    // the note of #1099 (Q3, Q8)
    Closing { reason: HostClosing },                            // panic, store failure, program stops (R1 codes)
}
pub struct ProvisionalName { from: u64, to: Dot, count: u64 }   // protocol 4's `named` entry (D3120)
```

**What the window holds, and the events that keep it so** (*open*: Q4). The host keeps, per window, a `ShownText`: the
paragraphs as that window holds them, real and provisional ids, its own pending words included. After each command or
delivered batch it builds what the window should show and compares the two; the differences are the window's text
events, placed after characters the window holds. One comparison covers every source: own typing, another window, a
peer's step, a pending step released, a lost lock, a merge, a branch switch.

```rust
pub struct ShownText { paragraphs: Vec<ShownParagraph> }
pub struct ShownParagraph { id: Dot, chunks: Vec<ShownChunk> }      // composes' Paragraph, provisional ids allowed
pub struct ShownChunk { first: WindowCharId, text: String }        // consecutive ids; sent as a TextRun
pub enum ShownTextOperation {                                      // protocol 4's TextEvent (§3g)
    Insert { after: Option<WindowCharId>, chunk: ShownChunk },
    ParagraphBreak { after: Option<WindowCharId>, paragraph: Dot },
    Delete { spans: Vec<(WindowCharId, WindowCharId)> },
}
```

*Who owns what:* the window's caret and its queue of edits not answered yet are the browser's (D3120). The names of the
last ended session per window, `ShownText` per window and which window types in the live session are the host's
(D3120). The paragraphs as the history has them are `claudia-composes`' (D3124); provisional runs are never the text
model's (D3124 (b)), so `ShownText` lives in `host`.

### 3.2 Document host ↔ kernel and `claudia-composes`

*Decided:* the document host is the only code that touches the replica (D3081); one `TextTyping` per replica, at most
one live session (D3125, being agreed in #1052); the host keeps which branch each person is on (D3057); lock times are
the host's (D3069).

```rust
pub struct HostCore {
    replica: Replica<JsonLinesStore>,
    folder: DocumentFolder,
    typing: TextTyping,              // claudia-composes: the live session
    typing_window: Option<WindowId>, // the window the live session belongs to (D3120: the lock follows it)
    ended_names: BTreeMap<WindowId, (u64, Vec<ProvisionalName>)>,
    place: AuthorPlace,              // the branch Ana is on, and whether the device is apart (§3.3)
    windows: BTreeMap<WindowId, WindowState>,     // ShownText, caret, events sender
    connections: BTreeMap<ConnectionKey, ConnectionState>,
    others: PeerPlaces,              // presence per opening, previews per claim, mark deadlines (D3162, D3164)
}
impl HostCore {
    fn open(folder: DocumentFolder, settings: &Settings, now: HostNow) -> Result<(Self, Vec<HostOutput>), HostOpenError>;
    fn window(&mut self, command: WindowCommand, now: HostNow) -> Vec<HostOutput>;
    fn peer_presence(&mut self, from: ConnectionKey, message: PeerPresence, now: HostNow) -> Vec<HostOutput>;
    fn peer_steps(&mut self, from: ConnectionKey, message: PeerSteps, now: HostNow) -> Vec<HostOutput>;
    fn tick(&mut self, now: HostNow) -> Vec<HostOutput>;
    fn deadline(&self) -> Option<HostNow>;
}
/// The wall clock in whole seconds for the kernel (D3081, D3069); the monotonic clock for mark deadlines (D3164).
pub struct HostNow { wall_seconds: u64, monotonic: Duration }
```

Calls the host makes, and what they still need:

| Call | For | State |
| --- | --- | --- |
| `TextTyping::replace_text`, `end_session`, `live` | every edit, idle end, take-over | #1052 |
| `Replica::receive`, `receive_lock`, `claims`, `branch`, `merge`, `recover`, `set_lock_times`, `lock_entries` | peers, marks, meeting, recovery | main |
| A hand-over at the longest time: result, new claim, then the old release (D3120) | §2.1 | to build, #1044 |
| Learn on `receive_lock` that the live claim lost (D3062) | §2.5 | to build, #1044 |
| Set a live session's branch to `From(H)` and save it; `begin_session` that claims nothing, refused on main | §2.6 | to build, #1044 with #1063 |
| Session undo and redo through `TextTyping`, saved as typing is | not in the cut's window | #1044 if needed, else later |
| Whether an edit touches the live session's held words (stretch and the character before it) | §2.1 step 4 | to build, #1044 (composes) |
| The text of a branch with its own author's pending steps shown | §3.1, Q4 | *open*, kernel |
| `missing_from` in parts; lock entries and the floor taken in as one; drop waiting items by id; limits where made | §3.4 | to build, #1059 (#1028, #1029) |

### 3.3 Document host ↔ store and document folder

*Decided:* `JsonLinesStore::open(folder.file(), folder.session())` (D3087, D3088); the folder holds `document.jsonl`,
`session`, `author.toml`, `openings.toml` and the replica id (D3086, D3162); the opening is listed before its first
claim and removed only after a clean close or a successful recovery (D3074, D3086, #1088's note on #1045). A failed
flush makes the store refuse every later write until the program restarts (D3087).

*Follows from D3120 and D3057:* the host stores that the device is apart, with H, before it ends the session (D3120,
step 1 of the order that survives a kill), and keeps which branch the author is on (D3057). Neither is in the
document's file: both are this device's. So the folder gains one file:

```rust
/// `<data>/documents/<id>/place.toml`: where this device's author works (D3057), written atomically.
pub enum AuthorPlace {
    Main,
    Apart { from: BTreeSet<Dot>, started: Option<Dot> },  // From(H) until the first step, then Id(started)
    KeptBranch { branch: Dot },                           // both wrote (#1099): stays until #1066
}
```

Its name and form are #1063's; it amends D3086's list (§8).

*Follows from D3087 and D3081:* when the store fails, the document host closes its windows with a protocol 4 close
code, drops its connections, and `documents` refuses to open the document again until the program restarts.

### 3.4 Document host ↔ connection

*Decided:* one connection per document (D3161); the connection checks sizes and never unseals, the document host
unseals and takes in (D3160); catch-up in parts read without subscribing, the last part read with a subscription in one
command (D3162); incoming presence on a channel of its own, served before steps; steps taken in one by one with windows
and presence served between (D3162); one bounded channel out per connection, a connection that falls behind is closed
and catches up again (D3081); what one connection brought that waits is dropped at its limit or when it closes, and it
sends have again (D3163).

```rust
pub struct ConnectionKey(u64);                // local to the program

pub enum PeerSteps {                          // served after windows and presence
    Attach { connection: ConnectionKey, events: mpsc::Sender<PeerEvent>, answer: oneshot::Sender<Have> },
    CatchUp { connection: ConnectionKey, theirs: Have, answer: oneshot::Sender<CatchUpPart> },
    Steps { connection: ConnectionKey, steps: Vec<SealedStep>, answer: oneshot::Sender<Have> },
    Locks { connection: ConnectionKey, entries: Vec<SealedLock>, floor: Option<Vec<u8>>, answer: oneshot::Sender<Have> },
    Acknowledgement { connection: ConnectionKey, acknowledgement: PeerAcknowledgement },
    CaughtUpReceived { connection: ConnectionKey },   // D3164: connected; the meeting decision (§2.6)
    Closed { connection: ConnectionKey },
}
pub enum PeerPresence {                       // served before steps (D3162)
    Presence { connection: ConnectionKey, opening: OpeningId, number: u64, body: Vec<u8> },
    Preview { connection: ConnectionKey, claim: Dot, number: u64, body: Vec<u8> },
}
pub struct Have { steps: VersionVector, locks: VersionVector }   // delivered only (D3050)
pub enum CatchUpPart {
    Steps(Vec<SealedStep>),                                       // ≤ 64 KiB or 200 steps, or one larger step
    Locks { entries: Vec<SealedLock>, floor: Option<Vec<u8>>, acknowledgements: Vec<PeerAcknowledgement> },
    CaughtUp,                                                     // subscribed: live events follow
}
pub enum PeerEvent {
    Steps(Vec<SealedStep>), Locks(Vec<SealedLock>), Acknowledgement(PeerAcknowledgement),
    Presence { opening: OpeningId, number: u64, body: Vec<u8> },
    Preview { claim: Dot, number: u64, body: Vec<u8> },
    AskAgain,                                                     // send have again (D3163)
    Close(ClosingReason),                                         // "limit", "malformed" (D3163)
}
```

*Who owns what:* pings, quiet times, byte counts and the dialler's waits are the connection's, on the monotonic clock,
and never wait for the document host (D3164). Version vectors, the causal buffer and which connection brought what are
the host's (D3163). "Connected" is the host's: at least one connection whose `caught up` arrived (D3164).

### 3.5 Connection ↔ connection, across devices

*Decided:* everything in D3160–D3164: TCP on a listener of its own, bound to 127.0.0.1 unless an address is named;
preamble, frames of postcard with a kind byte; hello, have, steps, locks, caught up, acknowledgement, presence, preview,
ping, closing; the limits; pings after 1 s, quiet after 3 s, dialling again within a second.

What #1061 fixes, the bodies (*follows from* D3162 and the scenarios; the format byte first):

```rust
pub struct PresenceBody {             // format 1
    author: AuthorId, name: String, colour: String,
    branch: BranchLabelOnWire,        // Main or the dot that started it: presence is shown only on one's own branch
    windows: Vec<WindowPlaces>,       // empty: the opening has no places (it closed cleanly)
}
pub struct WindowPlaces { window: u32, caret: Option<TextAnchor>, selection: Option<(Dot, Dot)> }  // kept ids only
pub struct PreviewBody {              // format 1; D3120's PreviewData
    after: Option<Dot>, span: Option<(Dot, Dot)>, text: String, caret: u32,   // caret in Unicode scalar values (D3123)
}
```

A caret inside the typing window's live session is mapped to kept ids before it leaves (D3120): after the character
before the stretch, with the preview's `caret` giving the rest.

### 3.6 Documents ↔ document host

*Decided:* `documents` maps a document to its document host, starts one on demand, never two for one store (D3081);
draws the run id per run and document and keeps it in memory, the same across a host started again after a panic
(D3161); a panic stays in its document: windows closed, connections dropped, the next open starts afresh (D3081). The
listener routes a connection by its hello's document, opening its host if the document is here, else "not here" (D3161).

```rust
pub struct Documents { /* DocumentId → HostSlot; run ids; diallers */ }
pub enum HostSlot { Open(HostHandle), Failed }          // Failed: the store failed, until the program restarts
pub struct HostHandle {
    windows: mpsc::Sender<WindowCommand>,
    peer_steps: mpsc::Sender<PeerSteps>,
    peer_presence: mpsc::Sender<PeerPresence>,
}
impl Documents {
    fn open(&self, document: DocumentId, why: OpenFor) -> Result<HostHandle, OpenRefusal>;
    fn run_id(&self, document: DocumentId) -> RunId;
}
pub enum OpenFor { Window, Create, Connection, FirstReplica }
```

*Follows from D3161:* while a document host is open, `documents` keeps one dialler per device address given, each
dialling, holding and dialling again one connection for that document (D3164). How long a document host stays open, with
or without windows, is *open* (Q2).

## 4. The remaining tasks

Each paragraph says what the task builds against the skeleton, what it takes from which task, and what it must not
decide alone.

### Step 1

**#1042 · Handshake and dispatch.** Builds `window`: `hello`/`welcome` of protocol 4 for the cut (password ignored,
`user` from the settings' author name, `id` a `WindowId`), dispatch of `replace_text`, `look`, `paragraphs`,
`snapshot`, `ping`, and "not in this build" for the rest; turns `WindowEvent` into protocol 4 events and close codes.
Takes `WindowCommand`/`WindowEvent` from #1043 and the new protocol 4 shapes (`named`, `PreviewData`, `connected`)
from #1053. Must not add methods beyond the cut (`presence`, `lock`, `unlock` of the description are not needed: the
caret is `look`, locks come from typing) without the owner. Also turns on `axum`'s `ws` feature with its `deny.toml`
skips (#1041's note).

**#1049 · Test harness.** Starts real `claudia` programs, each with its data folder, web port, peer listener and
`--device` addresses, reads the port from the log line, scripts browsers, kills and restarts, compares fingerprints over
the debug route. The fingerprint is a digest of main's visible content and heads, and, per device, the branch its
author is on (§3.3), since after "both wrote" two devices legitimately differ in what they show. Takes the debug route
from #1041. Must not decide the fingerprint's content alone where it has to show branches.

**#1059 · Syncing steps.** Builds `connection` (preamble, frames, hello, have, catch-up, live, pings, diallers, the
limits) and the host's side of `PeerSteps` and `PeerEvent`, headless first (architecture note, "Tests"). Takes
`HostCore`'s channel shape from #1043; builds with #1028 and #1029 the kernel pieces (`missing_from` in parts, entries
and floor as one, dropping waiting items by id, limits where made). Sends `caught up` before any live event (§2.6). Must
not unseal in `connection` (D3160), nor decide what "connected" or "apart" means (#1063, Q1).

**#1062 · A first replica from another device.** Builds `OpenFor::FirstReplica`: a document host on no store yet, the
folder and file made when the creating step arrives, windows welcomed only after `caught up`; the chain of three.
Takes #1059. What starts it (a window's hello for an unknown id, or the command line) is *open* (Q6).

### Step 2

**#1043 · The document host.** Builds `HostCore` and its thin task, `documents`, the channels of §3.1, §3.4 and §3.6,
the panic watch, store failure, `ShownText` per window and its comparison (Q4), joining, leaving, fan-out. Takes
`paragraphs` and `TextChunk` from #1051, `JsonLinesStore` and `DocumentFolder` from main. It is the seam every other
task plugs into, so it comes first and lands the types of §3 as code, each command answered or refused, so that later
tasks fill in handlers rather than change shapes. Must not decide the protocol 4 shapes (#1053) or the peer bodies (#1061).

**#1044 · Lock sessions in the host.** Builds the session rules of D3120 in `HostCore`: the idle deadline, the
hand-over at the longest time (claim before release), the take-over by another window, refusal of another window inside
the held words, ending at `Leave`, the lost lock (`named`, `waiting`), and the kernel calls of §3.2. Takes `TextTyping`
from #1052. Its description still says "release, then a new claim" and "one typing window": D3120 replaced both (Taiga
comments of 2026-12-17 and 12-18); propose the new text to the owner. Must not decide how pending words show (Q4).

**#1045 · Crash recovery.** Builds §2.7: recovery before any window or connection is served, the list kept exactly as
#1088's note says, two crashes in a row. Takes #1043 and the D3120 order for a device apart (a saved session on
`From(H)` recovers onto it). Must not make the result under the crashed opening's id (D3074).

**#1046 · Create and open.** Builds `OpenFor::Create` and `OpenFor::Window`, the document id's form for folders and URLs,
the welcome's content. Takes #1043; the creating step from #1021. Must not choose the id's form without the owner if it
shows in URLs people share.

**#1047 · Presence and locks for the device's own windows.** Builds `WindowEvent::People`, `Held` (own other window,
"her in another window"), `Waiting`, `Released`, `look` as the caret. Takes #1043 and #1044. The description's
`presence`, `lock`, `unlock` methods and "carrying presence to other devices is an M9 task" are out of date: #1061 does
that in the cut. Must not draw marks for the window's own lock (D3120).

**#1053 · Text methods and events.** Builds the protocol 4 side of `replace_text` and the text events: the mapping
`ShownTextOperation` → `TextEvent`, `named`, `not_found` for a provisional id, `after: null` (D3122), `PreviewData`'s
`after` and `caret`, and the schema and TypeScript for them. Takes #1113's names first, `ShownText` from #1043. Decides,
with the owner, the caret flag for Enter at a paragraph's start (Q9). Must not change `replace_text`'s shape beyond
D3120 and D3122 (M3 answer 2).

**#1054 · Typing and preview events.** Builds `WindowEvent::Preview` from `Session::preview`, `stretch_ids`,
`before_stretch` and the caret, numbered per claim so a late one never overwrites a newer; drops or types the
ephemeral kind `typing` (D3120). Takes #1044. The scalar-to-UTF-16 conversion of the preview's `caret` is the web's
(#1056), the wire counts scalar values (D3123). Its "between devices is M9" is out of date (#1061).

**#1113 · The four readings of "run".** Names the technical readings before #1053 builds on `TextRun` and the CharId's
first part, and before #1055 holds them. This note uses `ProvisionalId`, `WindowCharId` and `RunId` as placeholders that
#1113 may rename. Must not rename the glossary's run without the owner.

### Step 3

**#1048 · The session layer on protocol 4.** Builds the web's connection, handshake, welcome and events for the cut,
split out of `base-session.ts`, on generated types: `named`, `connected` (the "Not connected" bar and the connection
indicator), the "also wrote" note, close codes and reconnecting by itself. Takes #1042 and #1053's types. Must not decide
the bar's or note's look without the mocks or the owner.

**#1055 · The text view.** Builds runs with ids, the queue of edits not answered yet drawn at once, `rename(named)`,
`applyEvent` on id operations, refusing before drawing where a place is held, taking back after `locked`, UTF-16 ↔
scalar conversion. Takes #1048, #1053. Must not predict an id (D3120's first condition).

**#1056 · Others' carets, held words, previews, pending marks.** Builds the drawing of `People`, `Held`, `Preview`,
`Waiting`/`Released` and the notes ("Ana is typing here", "You are typing here in another window", "waited for the
other's"). Takes #1047, #1054, #1061. Its comment's "held words stay until the longest time" is superseded by #1099 for
a device apart (§2.6). Must not invent looks beyond `design/` without the owner.

**#1057 · The one-device scenarios as tests.** Runs `one-device.feature` against one `claudia` program with two
windows. Takes everything of Steps 2 and 3 and #1049's harness. With Q1 answered (a), a lone device is apart, so its
sessions claim nothing and every mark comes from the host's own-window rule; the scenarios hold either way, but the
tests then do not exercise claims. Must not change a scenario without the owner.

### Step 4

**#1060 · Syncing locks.** Builds lock entries in catch-up and live, the floor with the entries, acknowledgements keyed
by the replica id, passed on as they came; the lost-lock path across devices; pending steps released on both. Takes
#1059, #1044. D3162 makes the cut prune nothing unless every device has the same full set of members; which replicas
are members is #1060's (Q10). Must not prune with a partial member set.

**#1061 · Presence and previews between devices.** Builds `PresenceBody` and `PreviewBody` (§3.5), the latest per key,
forgetting rules, the 2 s resend and 5 s forgetting, the 256 and 64 limits, filtering by branch. Takes #1059, #1047,
#1054. Its description's "shown as left" becomes: carets go when the presence is forgotten; held words and previews go
when the device is apart (#1099). Must not put names or colours in the hello (D3161).

**#1063 · Offline and back.** Builds when a device is apart (Q1), `AuthorPlace` and its file (§3.3), the D3120 order
when going apart, the meeting decision at `caught up`, the merge when only this device wrote (and its retry when a claim
holds it), staying on the branch when both wrote, and the note (Q3). Writes the decision for #1099. Takes #1044, #1059,
#1060. Must not merge a branch when both wrote (#1099).

**#1064 · Convergence with real processes.** Faults, restarts, late claims, skewed clocks, three devices; measures the
first-guess numbers of D3163 and D3164. Takes #1049 and all of Step 4. Checks the meeting decision with steps typed
right after `caught up` (§2.6), and the host's monotonic cap on marks (D3164).

**#1065 · The two-device scenario end to end.** Runs `two-devices.feature` and writes the guide to run two devices by
hand. Takes everything. Its comment's @extended "offline words waiting for a lock" was dropped from the scenarios with
#1099 (the file on main no longer has it).

**#1106 · Two virtual machines.** The same checks on two machines, listeners bound to their network addresses (D3160,
with its warning). Takes #1065. Must not make the listener bind beyond 127.0.0.1 by default.

**#1107 · Times in UTC.** Lists every time written to a file or the wire: steps and lock entries (kernel, already UTC),
`place.toml` and the document folder's files (no times so far), logs, protocol 4's `time` fields. Nothing in this
skeleton adds a local time.

**#1108 · A formal rule for claims on a skewed clock.** A kernel rule every replica applies alike. The host's monotonic
cap (§2.3 step 3) stays beside it. Must not change D3065 without the owner.

## 5. Open questions

Most consequential first. Each has options, what reversing costs, and a recommendation.

**Q1. When is a device apart?** D3120 says the host ends the session and types on an offline branch "when the device
counts itself apart"; D3164 says a document is connected while one of its connections has reached caught up. Not said:
a device with no other device given, a device dialled by others but dialling none, and the seconds after opening before
the first caught up.
- (a) Apart whenever no connection of the document has reached caught up: a lone device too, and from opening until the
  first caught up. Everything typed without a current peer is on an offline branch; on meeting, it goes to main if only
  that device wrote. A lone device shows the "Not connected" bar always, and its sessions claim nothing.
- (b) Apart only after the document was connected in this opening and lost it. A device restarted while the network is
  down types on main; if both Ana and Ben did so, their texts merge by the text's ids when they meet, which is the case
  #1099 rejected (Q17).
- (c) Apart only when device addresses were given and none is caught up. A device that is only dialled never counts
  itself apart, with the same problem as (b) on its side.
- *Reversing:* (a) to (b) later is a change in the host only; (b) or (c) to (a) leaves texts merged on main that cannot
  be taken back.
- *Recommendation:* (a). The bar on a lone device is a wording question for #1048 ("Not connected to other devices" is
  true there).

**Q2. Does a document host stay open without a window, and until when?** (Asked by #1043, which is being built; #1059
and #1062 depend on it.) D3161 keeps a document's connections only while its document host is open, and lets the
listener open a document that is here when a peer dials for it. Example: Ana and Ben each have the document open and
were given each other's address. Ben closes his window; Ana types on.
- (a) The host closes with its last window, and its connections with it. A connection the other device dials opens it
  again (D3161) and keeps it open while it lives. If only Ben was given Ana's address, Ben's replica falls behind until
  he opens the document again, and Ana's device, with no caught-up connection left, is apart (Q1): her typing goes on
  an offline branch because Ben closed a window.
- (b) A host, once opened in this run (by a window, a create, a peer's dial or a first replica), stays open with its
  diallers until the program stops. After a restart, a document syncs again only when a window or a peer's dial opens
  it.
- (c) Every document in the data folder is opened when the program starts, recovery first (§2.7), and stays open with
  its diallers until the program stops. Every replica stays current and passes steps on (P2P design, decision 7), and
  a crashed opening's claims are released at the restart, not at the next window.
- *Costs:* (b) and (c) keep a replica in memory and one connection per peer per document, with pings (D3164: about 150
  bytes a second each); for the cut's few documents nothing; M2's load test measures it. (a) makes Ana's bar and branch
  depend on Ben's windows, and leaves the chain of three (#1062) to whoever dials whom.
- *Reversing:* host-only either way; going from (c) to opening on demand later changes only `documents`.
- *Recommendation:* (c) for the cut: a device keeps the replicas it holds current, as a peer should, and what a person
  sees never depends on another person's windows. Opening on demand comes back when many documents make it costly.

**Q3. How a device tells that the other also wrote.** In "Ben types in Ana's words while her device is down", Ana had no
offline branch (her recovered result is on main), yet her window says "Ben also wrote".
- (a) At its first `caught up` after being apart, a device applies D3120's test to every offline branch it holds and
  that is not merged, its own and others': a branch stays when the history holds a step it lacks. Each branch that stays
  and is another author's gives the note, named from that author's presence. Both devices reach the same verdict, as
  they decide on the same steps.
- (b) Each device tells only its own verdict, and the other learns it from the presence body's branch: a peer whose
  presence stays on a branch other than one's own gives the note. Simple, but the presence that comes first after the
  hello names the peer's branch before the peer has decided, so a note may show and be wrong.
- *Reversing:* both are host-only.
- *Recommendation:* (a), tested by #1063 on all three "both wrote" scenarios.

**Q4. How the window's text events are made, and how own pending words stay shown.**
The window draws its own pending words, marked waiting, while the kernel's branch view hides them (pending steps are
hidden, `BranchView::is_hidden`). Others' steps then land next to them.
- (a) The host keeps a `ShownText` per window and compares it with what the window should show after every change
  (§3.1); "what it should show" is the branch's text with the author's own pending steps shown, which needs a kernel read
  (`BranchView` showing one author's pending steps), and, for the typing window, the live session's characters with
  their provisional ids (a read of the session's locked text in order).
- (b) Events made from each step's primitives, placed against the text after it, and special cases for released
  pending steps, a lost lock, a merge and a switch of branch.
- *Costs:* (a) a copy of the text per window and a pass over it per change, linear in the text (fine for the cut; M2's
  load test measures it), one kernel read and one session read. (b) a path per source, each a place for the window and
  the core to disagree, with no tombstones in the window to tell.
- *Reversing:* host-only either way; the kernel read stays useful.
- *Recommendation:* (a), with Fable's view on the kernel read, which is E18.1's block.

**Q5. Where the author's place is kept.** *Follows from* D3120 and D3057 (§3.3); the only choice is a file of its own
(`place.toml`) or a field of `openings.toml`. Recommendation: a file of its own, as D3086 does for each item. #1063
amends D3086.

**Q6. What starts a first replica.**
- (a) A window's hello for a document id not here: `documents` opens a first-replica host and dials the devices given;
  the welcome waits until caught up, up to a time, else the hello fails with `not_found` and nothing stays on disk.
- (b) A command-line flag, `--fetch <id>`, then windows as usual.
- *Recommendation:* (a): the URL is what Ana gives Ben, and the headless tests call `Documents::open(id,
  FirstReplica)` directly. A typo in a URL then costs a few dial attempts, nothing on disk.

**Q7.** Merged into Q2.

**Q8. The "also wrote" note in protocol 4.** Reuse `offline_branch { branch }` (D3012), whose `Branch.label` carries the
other's name and which #1066 later turns into the offer, or a new event. Recommendation: reuse it; it is what #1066
builds on.

**Q9. Enter at a paragraph's start: does protocol 4 carry a caret flag?** (Taiga #1053, 2026-12-18.) D3125 says the
window keeps its caret after the paragraph's break and ignores the answer's caret. Recommendation: no flag; one rule in
the web, tested by #1055.

**Q10. Members for pruning.** D3162: prune nothing unless every device is given the same full set. Recommendation: the
cut never prunes; acknowledgements are sent and kept, and pruning stays tested in the kernel. #1060's description
("members are the configured peers") changes accordingly.

## 6. Out of the cut

Beyond the plan's list, what this skeleton leaves out on purpose:

- Undo and redo in the window, and session undo through `TextTyping` (#1044 builds it only if needed).
- Offering a branch for merging (#1066), partial merges (#1101); a person switching branches.
- An owner ending a vanished device's lock (#1034); dishonest peers (#1030); rates per peer (M9).
- Pruning lock entries between devices (Q10); compacting version vectors (#1086).
- The head of a text held by a claim (#1089); Enter at a paragraph's start not refused below a held end (#1105).
- A right-sticking text anchor; what holds an object in text; references to headings (the drafts of the D3123 talk).
- Several documents on one connection; finding peers; connections across routers; QUIC (D3160, D3161).
- A store write per document host on a thread of its own (D3081: if M2's load test asks for it).

## 7. Order of work

Once the seams of §3 are agreed, the work splits along them.

```text
            #1113 names ─────────────┐
 #1051 ─► #1052 ─► #1043 host core ─┬─► #1044 sessions ─► #1053 text events ─► #1042 dispatch ─► #1048 ─► #1055 ─┐
                    (types of §3)   │         │               │                                        #1056 ─┤
                                    │         └─► #1054 previews ─► #1047 own windows ────────────────────────┤
                                    ├─► #1045 recovery, #1046 create/open                                     ├─► #1057
                                    └─► #1059 sync (headless) ─► #1062 first replica                          │
                                                   └─► #1060 locks ─► #1061 presence ─► #1063 apart ─► #1064 ─┴─► #1065 ─► #1106
 #1049 harness: from now, beside everything;   #1107, #1108: beside Step 4
```

- **Critical path:** #1052 → #1043 → #1044 → #1053 → #1042 → #1048 → #1055 → #1057 → #1063 → #1065.
- **Side by side once #1043's types are in:** #1059/#1062 (headless), #1045, #1046, #1054, #1049, and on the web #1048
  against the generated types.
- **First:** #1043 lands the types of §3 as code, so that the others build against them, not against this note.
- #1113 before #1053, as it renames what #1053 puts into the schema.

## 8. Decisions to write

| What | From | Task |
| --- | --- | --- |
| Offline work stays a branch, unmerged, when both wrote; supersedes D3027 in part | #1099 | #1063 |
| When a device is apart | Q1 | #1063 |
| The author's place beside the store; amends D3086 | Q5, D3120, D3057 | #1063 |
| How a device decides on meeting, and tells that the other also wrote | Q3 | #1063 |
| The window's text events come from comparing what it holds with what it should show | Q4 | #1053 (host side with #1043) |
| A kernel read of a branch with its author's pending steps shown | Q4 | #1044, from E18.1's block |
| Protocol 4 for the cut: `named`, `not_found` for provisional ids, `PreviewData`, `connected`, the note (minor version) | D3120, D3164, Q8 | #1053, #1048 |
| The peer bodies: presence and preview, format 1 | §3.5 | #1061 |
| What starts a first replica | Q6 | #1062 |
| How long a document host stays open, with or without windows | Q2 | #1043 |
| A failed store closes its document until the program restarts | D3087 | #1043 |
| The cut prunes no lock entries between devices | Q10 | #1060 |
