# The first P2P cut: a design skeleton

Dec 18, 2026 · after Steps 0 and 1 of the cut (`2026-12-16-p2p-cut-plan.md`, Taiga tag `p2p-cut`). Second opinion:
Fable, whose findings are folded in. The owner answered every open question on 2026-12-18 (§5), each recorded on the
Taiga task it is about.

The architecture note (`p2p-cut-architecture.md`) says which modules the `claudia` program has and who owns what. This
note goes one level down: how the modules meet, message by message, so that every remaining task of the cut is built
against one shape. It is a note, not a decision. Each choice is marked:

- *decided* (D…): a current decision says so;
- *follows from* …: no decision says it in so many words, but it follows from the ones named;
- *open*: a question for the owner, listed with options and a recommendation under "Open questions".

Type sketches are Rust, names and fields only, no bodies. Where a type is built on main, the sketch takes its name
(`DocumentHost`, `WindowRequest`, `ConnectionRequest`, `WindowEvent`, `WindowId`, `Attached`, `Documents`,
`ProgramRunId`, pull request 46). The other names are proposals for the task that builds them; they follow the
owner's rule of composite words (2026-12-18): `StepChunk`, `TextChunk`, `TextAnchor`, never one word with two readings.
What crosses into protocol 4 is named in protocol 4's words.

The worked examples use the scenarios' text (`doc/specs/p2p-cut/`): "The quick brown fox jumps over the lazy dog" and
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
 window task ─WindowRequest─►┌──────────────── document host ───────────────┐ (D3160–D3164)
 (one per window)            │ synchronous core: DocumentHost                    │◄─ConnectionRequest──── connection task
             ◄─WindowEvent── │   Replica<JsonLinesStore>   (claudia-core)    │◄─PresenceRequest─ (one per connection,
                             │   TextTyping                (claudia-composes)│──PeerEvent───►  per document, D3161)
                             │   ShownText per window      (host)            │
                             │ thin tokio task: channels, deadline           │
                             └───────────────────────────────────────────────┘
                 documents: document → its host, program run id per document, diallers, panic watch
                 DocumentFolder: document.jsonl, session, author.toml, openings.toml, replica id, place.toml
```

What is on main or in review, and what this note builds on:

| Piece | Where | State |
| --- | --- | --- |
| Kernel: `Replica`, `Session`, `Store`, branches, locks, recovery, opening ids | `claudia-core` | main (D3020–D3074) |
| The program, data folder, settings, document folder | `claudia-server::program` | main, pull request 36 (D3080–D3086) |
| A document as one JSON Lines file, the saved session beside it | `claudia-document-file` | main, pull request 38 (D3087, D3088) |
| Typing by provisional ids, breaks as steps of their own, `after: null` | D3120–D3122 | current |
| The wire between devices | D3160–D3164 | current, nothing built |
| Text model: `paragraphs`, `TextChunk`, `TextAnchor` | `claudia-composes`, pull request 40 | main (D3123, D3124) |
| Editing: `TextTyping`, `ReplaceTextCommand`, `SessionChar` | `claudia-composes`, pull request 42 | main (D3125, D3126 undecided) |
| The document host: attach, detach, steps from connections, every document open from start to stop, a failed store | `claudia-server::host`, `documents`, pull request 46 | main (#1043; D3090–D3093 undecided); sessions, text events and time still to build |
| The two kernel reads for a window's text: `Replica::author_branch_view`, `Session::locked_text` | `claudia-core`, pull request 45 | main (#1117; D3075 undecided) |
| The device harness on Linux, Windows and macOS, main's fingerprint, the debug route | `tests/e2e/devices`, pull request 47 | main (#1049; D3100, D3101 undecided) |

## 2. The flows

Each flow is a numbered sequence across modules and devices. W = window task, H = document host, C = connection task,
K = kernel (`Replica`), T = `TextTyping`, S = the store.

### 2.1 Ana types a letter and it shows in her window

Ana's caret is after "brown" (`A17`, say); no session is live; Ana's device is connected to Ben's.

```text
browser          W                 H (DocumentHost)                     T / K / S
 draw " " at once
 replace_text{after:A17,text:" "} ─►
                 ReplaceText{window 1, token 7, edit} ─►
                                   resolve ids at the door; window 1 is not refused
                                   by another window's live session (step 4)
                                   T.replace_text(K, command{author, after: Dot(A17)}, now)
                                                           ─► no live session: begin_session on
                                                              "The quick brown fox jumps" (radius 3,
                                                              this paragraph only, D3121), claim (K, S),
                                                              type " ", save_session (S, synced)
                                   ◄─ outcome: session begun (claim entry), caret Local(1)
                                   session ~1 of this opening belongs to window 1
                                   ShownText of window 1: insert ~1:1 " " after A17
                 ◄─ WindowEvent::Text{cause 7, [insert after A17: ~1:1 " "]}
                 ◄─ EditDone{caret: ~1:1}
 ◄─ insert event, then answer {cursor: ["~1",1]}
                                   other windows: held words, preview; connections: the claim, the preview
```

1. The browser draws the letter at once and sends `replace_text`; one edit is on its way at a time (D3120, decided).
2. W turns protocol 4 into a `WindowRequest::ReplaceText`, naming characters as `WindowCharId`s (§3.1).
3. H resolves provisional ids at the door (D3120, decided): `~k:n` of the live session k is `SessionChar::Local(n)`;
   of an ended session, the dot `named` gave; otherwise `not_found`.
4. H refuses, with `locked`, an edit from another window of the device that touches the words the live session holds:
   the characters it removes, or the character it puts text after (D3120, decided: the claim is the device's own, so
   the host refuses, not the kernel). *Follows from* D3121 and the scenario "Backspace joins a paragraph whose end is
   held in the other window": an `after` that puts no text in touches nothing, as for the kernel's footprint.
5. H calls `TextTyping::replace_text`, which saves the session before it returns (D3120, D3125). It hands back every
   lock entry it made, claim and release, and whether a session began (`TypingOutcome::locks`, `began`, #1052), so H
   sends only what the kernel handed out (#1088).
6. H works out the window's events by comparing what the window holds with what it should now show (§3.1, Q4, answered)
   and sends them before the answer (D3005: events before the answer).
7. H sends the claim to every connection (D3050: stored first; D3162: live), and the preview to every other window
   and connection (§2.3).

Later letters: the window sends `replace_text { after: ["~1",1], text: "red" }`; H resolves `~1:1` to `Local(1)`;
T types it into the live session.

### 2.2 The session ends at the idle time and the step reaches Ben

```text
 H: deadline = last keystroke + idle                (Session::is_over, D3069)
 1 thin task wakes at the deadline, DocumentHost::tick(now)
 2 T.end_session(K) → result step A30, its release, names [(1,A30),(2,A31),(3,A32),(4,A33)]
                      K: result made (one step, D3068), stored, delivered; release stored, delivered
 3 window 1: WindowEvent::Named{session 1, [~1:1..4 → A30..A33]}   (D3120: a rename, nothing drawn changes)
 4 other windows: ShownText compares: preview gone, " red" now real → Text{[insert after A17: A30 " red"]}
 5 every connection: PeerEvent::Steps([sealed A30]) then PeerEvent::Locks([sealed release])
                                                                            │ frames (D3160)
 Ben's C ─ ConnectionRequest::Steps ─► Ben's H: unseal, K.receive step by step (D3162), windows served between
 6 Ben's H: delivered [A30] → Ben's windows: Text{[insert after A17: A30 " red"]}; then the release:
   claim and preview forgotten → held words go (WindowEvent::Held), preview goes
 7 Ben's H passes A30 and the release on to its other connections, never back (D3162)
```

The step travels as the bytes the store keeps (D3160); `connection` never unseals. Ben's window gets the real ids at
once and never sees a provisional id (D3120). In `ShownText`, `Named` is a rename, never a delete and an insert.

### 2.3 Ben's window shows Ana's caret, held words and preview

```text
 Ana's H, after each keystroke, look and presence:
   presence of this opening: { author, name, colour, branch, windows: [{window 1, caret, selection}] }
     a caret inside the live session goes out as "in the preview of claim A29": the preview's caret
     counts where it stands (D3120: provisional ids never leave the device)
   preview of claim A29: { after: A14, char_range: A15..A26 (kept ids), text: "brown red fox jumps", caret: 9 }
 Ana's C: keeps only the latest presence per opening and preview per claim; sends them before waiting steps (D3162)
 Ben's C ─ PresenceRequest ─► Ben's H (served before steps): keep greatest number per opening / claim
 Ben's H → Ben's window:
   WindowEvent::People   Ana's caret, with her name                                       (presence event)
   WindowEvent::Held     claim A29: "quick brown red fox jumps", held by Ana               (presence, locked: true)
   WindowEvent::Preview  "brown red fox jumps" in place of the character range             (preview event)
```

1. Presence is keyed by the opening id, previews by the claim's id; both have a clear header and a body with a format
   byte (D3162, decided). The bodies are #1061's (§3.5).
2. Ben's H shows presence and previews only of people on Ben's branch (*follows from* D3061 and the scenario "both
   wrote", where neither window shows the other's caret). So the presence body names the branch.
3. Held words are the claims `K.claims(branch)` that still hold here: not released, not lost, no older than the longest
   time on the claim's clock (D3065) and no longer than arrival plus the longest time on the monotonic clock (D3164).
   H keeps the deadline at which each mark ends (D3164). When the device is apart, every mark and preview of a peer goes
   at once (#1099's scenarios; D3162 and D3164 still say "until the longest time": §8).
4. A preview may come before its claim; it is kept until the claim comes, at most the longest time (D3162).
5. The device's own other window gets the same three events, keyed by the session's number, not a claim, since a
   session on an offline branch claims nothing (D3061), with the holder "her in another window" (D3120, one-device
   scenarios). The window that types sees no mark of its own lock (D3120).
6. The caret others see is the one of the window's last `look`, or of its last edit answered; the selection comes from
   protocol 4's `presence { regions }` (§3.1).

### 2.4 Enter, and Backspace at a paragraph's start

Enter after "brown" while session ~1 is live (D3121, decided):

1. The window sends `replace_text { after: ["~1",3], text: "\u2029" }`.
2. H resolves `~1:3` to `Local(3)`; T sees a break put in, so it ends the live session first (result step A30, release,
   names) and makes the edit as one step of its own, A34, checked for held parts where it is made (D3065).
3. H sends: `named` for ~1 to window 1, then `Text{[paragraph break A34 after A32]}` and the answer `cursor: A34`.
   Peers get A30, the release, A34, in that order.
4. Typing that follows begins session ~2 in the new paragraph.

Enter at the very start of "Far away" (its break is `B1`, the character before it `A44`, the last of the paragraph
above): the window sends `replace_text { after: A44, text: "\u2029" }`; the step puts the new break before `B1`; the
text keeps `B1`'s id; the window keeps its caret after `B1` and sends `look` there, so that others see the caret where
Ana sees it (D3121; D3125 says the window ignores the answer's caret here; no flag in protocol 4: Q8, the owner,
2026-12-18). At the first paragraph: `after: null` (D3122).

Backspace at the start of "Far away": `replace_text { after: A44, remove: { from: B1, to: B1 }, text: "" }`: a step of
its own that deletes `B1`; the paragraphs join (D3034). It touches only `B1`, so it is not refused where someone holds
the end of the paragraph above (D3121: a session never holds a break inside its stretch; §2.1 step 4).

### 2.5 A refused edit (`locked`)

Ben's window shows Ana's held words; Ben types "x" after "quick".

1. Ben's window refuses before drawing: the place is marked held (D3120, decided). Nothing reaches the device; the
   window shows "Ana is typing here" next to the caret.
2. In the race (the claim reached Ben's device after the keystroke was drawn): Ben's H calls T; the kernel refuses
   `begin_session` with `MakeError::Held { claim }`; T returns `TypingFailure::Make(Held)`; H answers `locked` with the
   holder, and sends `named` first if a live session was ended on the way (D3125). The window takes the letter and
   those queued behind it at that place away (D3120).
3. Own device: Ana's second window types inside the words her first window holds: H refuses with `locked` before T is
   called (§2.1 step 4), holder "you, in another window".

The race between devices that both claim (two-devices.feature, @extended): both claims are made; on receiving the other's
claim, each H asks the kernel whether its live claim lost (D3062, smaller stamp wins); the loser's H ends its session at
once: `named`, then `waiting { step }`, and the window marks those words as waiting (D3120). At the winner's release,
the kernel releases the pending step. The loser's H sends `released { step }` to the author's windows. The winner's H
sees, among the branch's pending steps, one released whose claimant was its own (`BranchView::pending`: "both their
authors and the claimant are to be told") and sends its windows `OtherWaited` (§3.1) for the scenario's short note.

### 2.6 A device goes apart and comes back

When a device is apart is Q1, answered by the owner (2026-12-18): after 1 s without a caught-up connection, for
a document that met another device here before. The meeting decision is
Q3, answered by the owner (2026-12-18): on the two first `have`s of the connection.

**Going apart** (D3120, decided; the order survives a kill):

```text
 Ana's C: no byte for 3 s → closes "quiet" (D3164) → ConnectionRequest::Closed to H
 H: no connection of the document caught up for 1 s (Q1) → the device is apart
   1 store the place: apart, H = main's heads + own pending steps (place.toml, §3.3)
   2 K: set the live session's branch to From(H) and save it        (kernel call to build, #1044)
   3 T.end_session: result on From(H) starts the offline branch; release on main (D3061)
   4 windows: Connected{false} → the bar "Not connected to other devices"; Named for the session
     others' carets go; their held words and previews go at once (#1099)
 later letters: T on the offline branch; begin_session told to claim nothing (calls to build, #1044, #1052)
```

**Coming back.** The dialler dials again within about a second (D3164); hello, then each end's first `have`, then
catch-up both ways (D3162). Each end keeps the two first `have`s of the connection: what each device held when they met
(Q3). When the other's `caught up` arrives on the first connection to catch up after the device was apart, H:

1. ends any live session on its offline branch (D3120: before it decides, so its result does not land after a merge);
2. decides on the two first `have`s: if each holds a step the other lacks, both wrote; otherwise not;
3. if not both wrote, merges its offline branch, if it has one, into main (`K.merge`, one step, D3027 as amended), and
   goes back to main; the merge waits if a claim on main touches what it brings in (D3065), and H tries again at that
   claim's release;
4. if both wrote, stays on its branch, unmerged (#1099), and tells its windows that the other also wrote, naming them
   from their presence, or "another device" if none is known (Q3, Q7).

The scenarios, walked through:

| Scenario | Ana's first `have` | Ben's first `have` | Verdict | Then |
| --- | --- | --- | --- | --- |
| Only Ben wrote "!" | main as at the break | main + Ben's branch | not both | Ben merges; Ana has no branch; both show "!" |
| Ana types " red" at once when it is back | main (typed after her `have` went out) | main + Ben's branch | not both | Ben merges his; Ana merges hers (" red", typed while she was still apart); main has both |
| Both wrote | main + Ana's branch | main + Ben's branch | both | each stays on their branch, each gets the note |
| Ana killed; Ben types in her words | main + her recovered result | main + Ben's branch | both | Ana stays on main (no branch of her own), Ben on his; both get the note |

Both devices decide on the same two vectors, so they agree, whichever `caught up` comes first. After "both wrote",
Ana and Ben are on different branches: neither sees the other's caret, held words or previews (D3061; §2.3 step 2).
Ana's sessions on her branch, now connected, claim again (D3061). A device on a kept branch that goes apart again stays
on it, claims nothing and decides nothing at the next meeting (Q5). "Connected" for the bar is the other's `caught up`
(D3164); in "only one wrote", the merge step follows it within a round trip, inside the scenarios' 5 s.

### 2.7 A crash mid-session and recovery

Ana's device is killed half a second after her last letter (two-devices.feature, @core).

```text
 before the kill: every letter answered was in the saved session (D3120: saved before the answer)
 Ana's window: WebSocket closes → "lost the connection to her device", refuses typing, reconnects by itself
 Ben's C: connection closed at once (the system closes it) → Ben's H: presence that came only on it forgotten;
   1 s later Ben's device is apart (Q1); Ana's held words and preview go (#1099)
 Ana's device starts again; documents opens every document's host at start (Q2)
   1 DocumentFolder::open: author, new opening id O2, openings not closed cleanly [O1], place   (D3086, §3.3)
   2 add_this_opening, on the disk, before the store opens                                     (D3090, proposed by #1043)
   3 JsonLinesStore::open(file, session); Replica::open(O2, store); set_lock_times              (D3087, D3088)
   4 K.recover([O1]): ends the saved session onto its branch (main) as a step of O2,
     releases O1's claims                                                                      (D3074)
   5 only when recover returned Ok: remove_openings([O1])                                      (#1045, from #1088)
   6 only now the place is read for typing (an apart H is taken after recovery), windows are welcomed,
     connections attached; the step and releases go out in catch-up
 Ben's device: catch-up brings the recovered step and the releases; Ben's window shows " red" without a mark
```

1. Recovery runs before any editing (D3074, decided), and before any window or connection is served (*follows from*:
   otherwise an old claim refuses Ana's own typing, or a peer gets steps before the recovered result).
2. A store whose flush failed refuses every later write (D3087); the document host then closes the document (§3.3).
3. Two crashes in a row: the list keeps both openings; recovering again goes on from where it stopped (D3074).
4. With Ben typing in Ana's words while her device is down (@extended): §2.6's table, last row.
5. Clean close: the document host ends the live session, the claims are released, the opening is removed from the
   list, and presence with no places goes out (D3162).

### 2.8 Creating, opening, and a first replica from a peer

**Create** (#1046): the window's `hello { create: true }` → documents draws the id, makes the folder,
`DocumentFolder::open` writes the author id before the store is first made (D3086), `JsonLinesStore` creates the file's
first line atomically (D3087), and `Replica::create` makes the creating step with the first paragraph break (D3055,
D3045). The welcome says `created: true`. The document's id in the URL is the creating step's dot in a form safe for
file names and URLs (D3086: letters, digits, `-`, `_`; its form is #1046's).

**Open:** documents finds or starts the document host (never two for one store, D3081); the host recovers (§2.7),
then answers the window's attach with the welcome (`Attached`): the paragraphs, people, held words and whether it is
connected.

**First replica** (#1062; a window's hello for an id not here starts it: Q6, the owner, 2026-12-18):

```text
 Ben's device has no folder for document D; Ana's device has D and is given as a device address
 1 documents opens a document host for D on no store yet (OpenFor::FirstReplica)
 2 the dialler dials Ana's address: hello{document D, program_run, step formats}; Ana's listener routes by D (D3161)
 3 have{empty, empty} → Ana's H sends presence, then catch-up in parts of ≤ 64 KiB or 200 steps, creating step first
   (store order, D3162), then lock entries with the floor in one message (#1029), acknowledgements, caught up
 4 Ben's H: makes the folder and the file when the creating step arrives; receives step by step; have after each part
 5 at caught up: Ben's windows can be welcomed; Ben's device passes on to a third device (chain of three, D3162)
```

## 3. The seams

### 3.1 Window ↔ document host

*Decided:* one task per window, reaching the document host only through channels; events out on one bounded channel
per window, filled without waiting, a window that falls behind is closed; attaching answers with what is there
and subscribes in one command (D3081). `host` does not use `claudia-protocol`; `window` turns the host's events into
protocol 4 (D3080). Windows are served before connections (D3081).

```rust
/// One window of this device on one document; protocol 4's `ConnectionId` for it.
pub struct WindowId(u64);

/// A character as a window names it: a real id, or a provisional id of a lock session of this opening (D3120).
pub enum WindowCharId {
    Real(Dot),
    Provisional(ProvisionalId),
}
/// `["~k", n]`: the n-th character typed in this opening's k-th session. The host counts k (§3.2).
pub struct ProvisionalId { session: u64, local: u64 }

/// The request's id, echoed as `cause` (D3011).
pub struct RequestToken(String);

pub enum WindowRequest {
    Attach { events: mpsc::Sender<WindowEvent>, answer: oneshot::Sender<Result<Attached, Error>> },   // built (#1043)
    Detach(WindowId),                                 // built; closed or reloaded: also ends its session (D3120)
    DebugFingerprint { answer: oneshot::Sender<MainFingerprint> },   // built (#1049): the debug route's read (D3101)
    ReplaceText { window: WindowId, token: RequestToken, edit: TextEdit, answer: oneshot::Sender<Result<EditDone, EditRefusal>> },
    Look { window: WindowId, at: WindowCharId },      // the caret; leaving the held words ends the session (D3028)
    Presence { window: WindowId, selection: Option<(WindowCharId, WindowCharId)> },   // protocol 4's `presence`
    ShownTextNow { window: WindowId, answer: oneshot::Sender<ShownText> },  // `paragraphs` and `snapshot`; ends a
                                                                             // live session first (D3120)
}

/// Protocol 4's `replace_text` (D3122: `after` may be the start of the text).
pub struct TextEdit { after: Option<WindowCharId>, remove: Option<(WindowCharId, WindowCharId)>, text: String }

pub struct EditDone { caret: Option<WindowCharId>, waiting: bool }
pub enum EditRefusal { NotFound, Locked { holder: Holder }, TooLarge, DocumentClosing }
/// Who holds words: another device's author, or this device's other window.
pub enum Holder { Person { opening: OpeningId, name: Option<String> }, OtherWindow }

pub struct Attached {
    window: WindowId, version_vector: VersionVector,                                  // built (#1043)
    author_name: String, colour: String,                                              // to build: #1042, #1044, #1053
    place: AuthorPlace, text: ShownText, people: Vec<PersonPlaces>, held: Vec<HeldWords>, connected: bool,
}

pub enum WindowEvent {
    Text { cause: Option<RequestToken>, operations: Vec<ShownTextOperation> },
    Named { session: u64, names: Vec<ProvisionalName> },        // to the typing window only (D3120)
    Waiting { step: Dot, holder: Holder },                      // D3012, D3120: own result pending
    Released { step: Dot },
    OtherWaited { step: Dot, author_name: Option<String> },     // the winner's note in the race (§2.5)
    People(Vec<PersonPlaces>),                                  // carets and selections, own windows and peers
    Held(Vec<HeldWords>),                                       // marks: claims of others, own other window's session
    Preview(Vec<TypingPreview>),
    Connected { connected: bool },                              // D3164: a protocol 4 event, for #1048 and #1061
    OtherWroteApart { branch: Dot, author_name: Option<String> },   // the note of #1099: protocol 4's offline_branch (Q7)
    Closing { reason: HostClosing },                            // panic, store failure, program stops (R1 codes)
}
pub struct ProvisionalName { from: u64, to: Dot, count: u64 }   // protocol 4's `named` entry (D3120)
```

**What the window holds, and the events that keep it so** (Q4, the owner, 2026-12-18). The host keeps, per window, a
`ShownText`: the paragraphs as that window holds them, real and provisional ids, its own pending words included. After
each command or delivered batch it builds what the window should show and compares the two; the differences are the
window's text events, placed after characters the window holds. One comparison covers every source: own typing, another
window, a peer's step, a pending step released, a lost lock, a merge, a branch switch.

```rust
pub struct ShownText { paragraphs: Vec<ShownParagraph> }
pub struct ShownParagraph { id: Dot, chunks: Vec<ShownChunk> }      // composes' Paragraph, provisional ids allowed
pub struct ShownChunk { first: WindowCharId, text: String }        // consecutive ids; sent as a TextChunk
pub enum ShownTextOperation {                                      // protocol 4's TextEvent (§3g)
    Insert { after: Option<WindowCharId>, chunk: ShownChunk },
    ParagraphBreak { after: Option<WindowCharId>, paragraph: Dot },
    Delete { char_ranges: Vec<(WindowCharId, WindowCharId)> },
}
```

*Who owns what:* the window's caret and its queue of edits not answered yet are the browser's (D3120); the host keeps
the caret it was last told, for presence. The names of the last ended session per window, `ShownText` per window,
which window types in the live session and the session counter k are the host's (D3120). The paragraphs as the history
has them are `claudia-composes`' (D3124); text chunks of provisional ids, a lock session's id series `~k`, are never
the text model's (D3124 (b)), so `ShownText` lives
in `host`.

### 3.2 Document host ↔ kernel and `claudia-composes`

*Decided:* the document host is the only code that touches the replica (D3081); one `TextTyping` per replica, at most
one live session (D3125, being agreed in #1052); the host keeps which branch each person is on (D3057); lock times are
the host's (D3069).

```rust
pub struct DocumentHost {
    replica: Replica<JsonLinesStore>,
    folder: DocumentFolder,
    typing: TextTyping,              // claudia-composes: the live session
    typing_window: Option<WindowId>, // the window the live session belongs to (D3120: the lock follows it)
    sessions_begun: u64,             // k of `~k`, counted per opening
    ended_names: BTreeMap<WindowId, (u64, Vec<ProvisionalName>)>,
    place: AuthorPlace,              // the author's branch, whether apart, whether met (§3.3)
    windows: BTreeMap<WindowId, WindowState>,     // ShownText, caret, selection, events sender
    connections: BTreeMap<ConnectionKey, ConnectionState>,   // first haves, caught up, what it brought that waits
    others: PeerPlaces,              // presence per opening, previews per claim, mark deadlines (D3162, D3164)
}
impl DocumentHost {
    fn open(folder: DocumentFolder, settings: &Settings, now: HostNow) -> Result<(Self, Vec<HostOutput>), HostOpenError>;
    fn window(&mut self, command: WindowRequest, now: HostNow) -> Vec<HostOutput>;
    fn peer_presence(&mut self, message: PresenceRequest, now: HostNow) -> Vec<HostOutput>;
    fn peer_steps(&mut self, message: ConnectionRequest, now: HostNow) -> Vec<HostOutput>;
    fn tick(&mut self, now: HostNow) -> Vec<HostOutput>;
    fn deadline(&self) -> Option<HostNow>;
}
/// The wall clock in whole seconds for the kernel (D3081, D3069); the monotonic clock for mark deadlines and the
/// apart grace (D3164, Q1).
pub struct HostNow { wall_seconds: u64, monotonic: Duration }
```

Calls the host makes, and what they still need:

| Call | For | State |
| --- | --- | --- |
| `TextTyping::replace_text`, `end_session`, `live` | every edit, idle end, take-over | #1052 |
| `TextTyping` hands back every lock entry it made (claim, release) and that a session began | §2.1 step 5 (#1088: send only what is handed out) | built, #1052 (`TypingOutcome::locks`, `began`; `TypingEnding`) |
| `TextTyping` moves to another branch: apart, the offline branch started, back to main, a kept branch | §2.6 | to build, #1044 with #1063 |
| Whether an edit touches the live session's held words: removed characters, `after` when text goes in | §2.1 step 4 | to build, #1044 (composes) |
| `Session::locked_text`: the live session's text in order, kept characters by dot, new ones by local number | `ShownText` of the typing window (Q4) | main, #1117 (D3075) |
| `Replica::receive`, `receive_lock`, `claims`, `branch`, `merge`, `recover`, `set_lock_times`, `lock_entries` | peers, marks, meeting, recovery | main |
| A hand-over at the longest time: result, new claim, then the old release (D3120) | §2.1 | to build, #1044 |
| Learn on `receive_lock` that the live claim lost (D3062) | §2.5 | to build, #1044 |
| Set a live session's branch to `From(H)` and save it; `begin_session` that claims nothing, refused on main | §2.6 | to build, #1044 |
| `Replica::author_branch_view(branch, author)`: a branch's text with its own author's pending steps shown | §3.1, Q4 (agreed) | main, #1117 (D3075) |
| `missing_from` in parts; a lock entry's sealed bytes by id; entries and the floor taken in as one; dropping waiting items by id; limits where made | §3.4 | to build, #1059 (#1028, #1029) |
| Session undo and redo through `TextTyping`, saved as typing is | not in the cut's window | later |

### 3.3 Document host ↔ store and document folder

*Decided:* `JsonLinesStore::open(folder.file(), folder.session())` (D3087, D3088); the folder holds `document.jsonl`,
`session`, `author.toml`, `openings.toml` and the replica id (D3086, D3162); the opening is listed before it writes and
removed only after a clean close or a successful recovery (D3074, D3086, #1088's note on #1045). A failed flush makes the
store refuse every later write until the program restarts (D3087).

*Follows from D3120 and D3057:* the host stores that the device is apart, with H, before it ends the session (D3120,
step 1 of the order that survives a kill), and keeps which branch the author is on (D3057). Neither is in the
document's file: both are this device's. So the folder gains one file (Q5, agreed by the owner, 2026-12-18):

```rust
/// `<data>/documents/<id>/place.toml`: where this device's author works (D3057), written atomically.
pub struct AuthorPlace {
    branch: PlaceBranch,           // where the author's work goes when the device is not apart
    apart: Option<ApartBranch>,    // set while the device is apart (Q1)
    has_met: bool,                 // a connection of this document ever caught up here, or it came as a first replica
}
pub enum PlaceBranch { Main, Kept { branch: Dot } }               // Kept: both wrote (#1099), until #1066
pub enum ApartBranch {
    FromMain { from: BTreeSet<Dot>, started: Option<Dot> },  // From(H), then Id(started) once its first step is made
    OnKept,                                                  // apart on a kept branch: stays on it, claims nothing
}
```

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

pub enum ConnectionRequest {                          // served after windows and presence
    Attach { connection: ConnectionKey, events: mpsc::Sender<PeerEvent>, answer: oneshot::Sender<Have> },
    FirstHave { connection: ConnectionKey, theirs: Have },          // kept for the meeting decision (§2.6, Q3)
    CatchUp { connection: ConnectionKey, theirs: Have, answer: oneshot::Sender<CatchUpPart> },
    Steps { connection: ConnectionKey, steps: Vec<SealedStep>, answer: oneshot::Sender<Have> },
    Locks { connection: ConnectionKey, entries: Vec<SealedLock>, floor: Option<Vec<u8>>, answer: oneshot::Sender<Have> },
    Acknowledgement { connection: ConnectionKey, acknowledgement: PeerAcknowledgement },
    CaughtUpReceived { connection: ConnectionKey },   // D3164: connected; the meeting decision (§2.6)
    Closed { connection: ConnectionKey },
}
pub enum PresenceRequest {                       // served before steps (D3162)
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
and never wait for the document host (D3164). Version vectors, the causal buffer, which connection brought what, the
first haves and whether the device is connected or apart are the host's (D3163, D3164, Q1, Q3).

### 3.5 Connection ↔ connection, across devices

*Decided:* everything in D3160–D3164: TCP on a listener of its own, bound to 127.0.0.1 unless an address is named;
preamble, frames of postcard with a kind byte; hello, have, steps, locks, caught up, acknowledgement, presence, preview,
ping, closing; the limits; pings after 1 s, quiet after 3 s, dialling again within a second.

What #1061 fixes, the bodies (*follows from* D3162 and the scenarios; the format byte first):

```rust
pub struct PresenceBody {             // format 1
    author: AuthorId, name: String, colour: String,
    branch: PresenceBranch,           // Main or the dot that started it: presence is shown only on one's own branch
    windows: Vec<WindowPlaces>,       // empty: the opening has no places (it closed cleanly)
}
pub struct WindowPlaces { window: u64, caret: PresenceCaret, selection: Option<(Dot, Dot)> }  // kept ids only
pub enum PresenceCaret { After(TextAnchor), InPreview { claim: Dot } }   // in a live session: the preview's caret
pub struct PreviewBody {              // format 1; D3120's PreviewData
    after: Option<Dot>, char_range: Option<(Dot, Dot)>,
    text: String, caret: u32,   // caret in Unicode scalar values (D3123)
}
```

### 3.6 Documents ↔ document host

*Decided:* `documents` maps a document to its document host, starts one on demand, never two for one store (D3081);
draws the program run id per run of the program and document and keeps it in memory, the same across a host started
again after a panic (D3161); a panic stays in its document: windows closed, connections dropped, the next open starts
afresh (D3081). The listener routes a connection by its hello's document, opening its host if the document is here,
else "not here" (D3161).

```rust
pub struct Documents { /* document → its program run id and the host started last; diallers to build (#1059) */ }
pub struct ProgramRunId(u64);                           // built; the hello's `program_run` (D3161)
enum HostState { Running, Ended, OpenFailed(Arc<str>), StoreFailed }  // built; the last two refuse until a restart
struct StartedHost {                                    // built: the ends of the host's channels the others use
    windows: mpsc::UnboundedSender<WindowRequest>,      // D3092
    connections: mpsc::Sender<ConnectionRequest>,       // bounded, 64 (D3092)
    // to build, #1061: presence: mpsc::Sender<PresenceRequest>, served before steps (D3162)
}
impl Documents {
    pub fn open_all(&self) -> Result<(), Error>;                                   // built: at the start (D3091)
    pub async fn attach_window(&self, id: &str) -> Result<AttachedWindow, Error>;  // built
    pub fn connection(&self, id: &str) -> Option<ConnectionSender>;               // built
    pub fn program_run_id(&self, id: &str) -> Result<ProgramRunId, Error>;        // built
    fn open(&self, id: &str, why: OpenFor) -> Result<(), Error>;   // to build: create (#1046), first replica (#1062)
}
pub enum OpenFor { ProgramStart, Window, Create, Connection, FirstReplica }
```

*Follows from D3161:* while a document host is open, `documents` keeps one dialler per device address given, each
dialling, holding and dialling again one connection for that document (D3164). Every document in the data folder is
opened at the program's start and stays open until the program stops (Q2, the owner, 2026-12-18).

### 3.7 The document host as merged (pull request 46, read 2026-12-19)

#1043 proposes D3090–D3093. What the skeleton had found against its branch (2026-12-18) is settled on main:

- **D3091:** every document host is open from the program's start until it stops (`Documents::open_all`), as the owner
  answered Q2. A window that attaches after a panic starts the host again.
- **D3090, the opening listed as the host starts, before the store opens:** stricter than "before its first write"
  (§2.7 step 6), and agreed with Fable there. The skeleton follows D3090.
- **D3092, windows on one unbounded channel, connections on one bounded (64):** fits §3.1 and §3.4. Presence on a
  channel of its own, served before steps (D3162), comes with #1059 and #1061.
- **`ConnectionRequest::Receive(SealedStep)`:** the document host unseals and checks (D3160).
- **D3093, a failed store closes its document until the program restarts,** as the owner answered Q10; a document that
  cannot be opened is refused until the restart as well.
- **Windows attach and detach** (`WindowRequest::Attach`, `Detach`); the sketches above use those names.

Still to come, as the skeleton plans: `WindowEvent::StepsDeliveredInterim` stands in until #1053 brings the text events
from `ShownText` (Q4); there is no time in the core yet, and D3081's command-and-time shape is kept for #1044
(`DocumentHost` takes `HostNow`, §3.2).

## 4. The remaining tasks

Each paragraph says what the task builds against the skeleton, what it takes from which task, and what it must not
decide alone.

### Step 1

**#1042 · Handshake and dispatch.** Builds `window`: `hello`/`welcome` of protocol 4 for the cut (password ignored,
`user` from the settings' author name, `id` a `WindowId`), dispatch of `replace_text`, `look`, `presence` (the
selection), `paragraphs`, `snapshot`, `ping`, and "not in this build" for the rest; turns `WindowEvent` into protocol 4
events and close codes. Takes `WindowRequest`/`WindowEvent` from #1043 and the new protocol 4 shapes (`named`,
`PreviewData`, `connected`, the notes) from #1053. Its description's `lock` and `unlock` are not needed: locks come from
typing (D3120). Must not add methods beyond the cut without the owner. Also turns on `axum`'s `ws` feature with its
`deny.toml` skips (#1041's note).

**#1049 · Test harness.** Built on main (pull request 47; D3100, D3101 proposed): starts real `claudia` programs, each
with its data folder and web port, reads the port from the log line, scripts browsers, kills and restarts, and compares
main's fingerprint over the debug route, which only `--debug` serves. It runs on Linux, Windows and macOS, in CI too.
Still to come with the peer tasks: each device's peer listener and `--device` addresses, and the fingerprint's
author's place (§3.3, D3100), since after "both wrote" two devices legitimately differ in what they show.

**#1059 · Syncing steps.** Builds `connection` (preamble, frames, hello, have, catch-up, live, pings, diallers, the
limits) and the host's side of `ConnectionRequest` and `PeerEvent`, headless first (architecture note, "Tests"). Takes
`DocumentHost`'s channel shape from #1043; builds with #1028 and #1029 the kernel pieces of §3.2's last rows. Hands the
host each end's first `have` (§2.6). Must not unseal in `connection` (D3160), nor decide what "connected" or "apart"
means (#1063, Q1).

**#1062 · A first replica from another device.** Builds `OpenFor::FirstReplica`: a document host on no store yet, the
folder and file made when the creating step arrives, windows welcomed only after `caught up`; the chain of three. Takes
#1059; lock entries with the floor need #1060's side, and with Q9 (the owner, 2026-12-18) no floor exists between
devices, so the floor is tested headless with one made by hand (#1029). A window's hello for a document id not here
starts it (Q6, the owner, 2026-12-18).

### Step 2

**#1043 · The document host.** Builds `DocumentHost` and its thin task, `documents`, the channels of §3.1, §3.4 and §3.6,
the panic watch, store failure, `ShownText` per window and its comparison (Q4), attaching, detaching, fan-out, and
opening every document at the program's start, kept open until it stops (Q2, answered). Merged in pull request 46,
all but `ShownText` and its comparison, which come with #1053 (§3.7). Takes `paragraphs` and `TextChunk` from #1051,
`JsonLinesStore` and `DocumentFolder` from main. It is the seam every other task plugs into, so it lands the types of
§3 as code, each command answered or refused, so that later tasks fill in handlers rather than change shapes. Must not decide the protocol 4 shapes (#1053) or the peer
bodies (#1061).

**#1044 · Lock sessions in the host.** Builds the session rules of D3120 in `DocumentHost`: the idle deadline, the
hand-over at the longest time (claim before release), the take-over by another window, refusal of another window by
what an edit touches (§2.1 step 4), ending at `Detach`, the lost lock (`named`, `waiting`), going apart (the D3120 order,
with #1063's place), and the kernel and composes calls of §3.2. Takes `TextTyping` from #1052. Its description still
says "release, then a new claim" and "one typing window": D3120 replaced both (Taiga comments of 2026-12-17 and 12-18);
propose the new text to the owner. Must not decide how pending words show (Q4).

**#1045 · Crash recovery.** Builds §2.7: recovery before any window or connection is served, the list kept as #1088's
note says (before the first write, not only the first claim), two crashes in a row, an apart H taken after recovery.
Takes #1043. Must not make the result under the crashed opening's id (D3074).

**#1046 · Create and open.** Builds `OpenFor::Create` and `OpenFor::Window`, the document id's form for folders and URLs,
the welcome's content. Takes #1043; the creating step from #1021. Must not choose the id's form without the owner if it
shows in URLs people share.

**#1047 · Presence and locks for the device's own windows.** Builds `WindowEvent::People`, `Held` (own other window,
"her in another window", keyed by session), `Waiting`, `Released`, `look` as the caret and `presence` as the selection.
Takes #1043 and #1044. The description's "carrying presence to other devices is an M9 task" is out of date: #1061 does
that in the cut. Must not draw marks for the window's own lock (D3120).

**#1053 · Text methods and events.** Builds the protocol 4 side of `replace_text` and the text events: the mapping
`ShownTextOperation` → `TextEvent`, `named`, `not_found` for a provisional id, `after: null` (D3122), `PreviewData`'s
`after` and `caret`, `connected` and the two notes, and the schema and TypeScript for them, as a minor version (D3006).
Takes #1113's names first, `ShownText` from #1043. No caret flag for Enter at a paragraph's start (Q8, the owner,
2026-12-18). Must not change `replace_text`'s shape beyond D3120 and D3122 (M3 answer 2).

**#1054 · Typing and preview events.** Builds `WindowEvent::Preview` from `Session::preview`, `stretch_ids`,
`before_stretch` and the caret, numbered per session so a late one never overwrites a newer; drops or types the
ephemeral kind `typing` (D3120). Takes #1044. The wire counts the preview's `caret` in scalar values (D3123); the web
converts (#1056). Its "between devices is M9" is out of date (#1061).

**#1113 · The four readings of "run".** The names are decided (the owner, 2026-12-19): "run" keeps only the glossary's
reading; what protocol 4 sends for consecutive characters is a `TextChunk` (a paragraph's `chunks`, the insert event's
`chunk`); a character id's first part is its id series (`series`; a provisional id's series is a lock session's `~k`);
the hello's random number is the program run id (`ProgramRunId`, field `program_run`). #1053 builds protocol 4's schema
with these names, and #1055 holds them. `ProvisionalId` and `WindowCharId` stay this note's names for the host's types.

### Step 3

**#1048 · The session layer on protocol 4.** Builds the web's connection, handshake, welcome and events for the cut,
split out of `base-session.ts`, on generated types: `named`, `connected` (the "Not connected" bar and the connection
indicator), the notes, close codes and reconnecting by itself. Takes #1042 and #1053's types. Must not decide the bar's
or notes' look without the mocks or the owner.

**#1055 · The text view.** Builds runs with ids, the queue of edits not answered yet drawn at once, `rename(named)`,
`applyEvent` on id operations, refusing before drawing where a place is held, taking back after `locked`, `look` after
Enter at a paragraph's start, UTF-16 ↔ scalar conversion. Takes #1048, #1053. Must not predict an id (D3120's first
condition).

**#1056 · Others' carets, held words, previews, pending marks.** Builds the drawing of `People`, `Held`, `Preview`,
`Waiting`/`Released` and the notes ("Ana is typing here", "You are typing here in another window", "waited for the
other's"). Its own-window half takes #1047 and #1054 and comes before #1057; its between-devices half takes #1061. Its
comment's "held words stay until the longest time" is superseded by #1099 for a device apart (§2.3 step 3). Must not
invent looks beyond `design/` without the owner.

**#1057 · The one-device scenarios as tests.** Runs `one-device.feature` against one `claudia` program with two windows.
Takes Steps 2 and 3 (#1056's own-window half) and #1049's harness. With Q1 answered (d) by the owner, a lone device that
never met another types on main with claims, so these tests exercise the kernel's claims and the hand-over. Must not
change a scenario without the owner.

### Step 4

**#1060 · Syncing locks.** Builds lock entries in catch-up and live, the floor with the entries, acknowledgements keyed
by the replica id, passed on as they came; the lost-lock path across devices; pending steps released on both, and the
winner's `OtherWaited`. Takes #1059, #1044. The cut prunes nothing (Q9, the owner, 2026-12-18). Must not prune with a
partial member set (D3162).

**#1061 · Presence and previews between devices.** Builds `PresenceBody` and `PreviewBody` (§3.5), the latest per key,
forgetting rules, the 2 s resend and 5 s forgetting, the 256 and 64 limits, filtering by branch. Takes #1059, #1047,
#1054. Its description's "shown as left" becomes: carets go when the presence is forgotten; held words and previews go
when the device is apart (#1099). Must not put names or colours in the hello (D3161).

**#1063 · Offline and back.** Builds when a device is apart (Q1), `AuthorPlace` and its file (§3.3, Q5), the D3120
order when going apart (with #1044), the meeting decision on the first haves (Q3), the merge when not both wrote (and
its retry when a claim holds it), staying on the branch when both wrote, a kept branch going apart again, and the note.
Writes the decisions of §8 that are its. Takes #1044, #1059, #1060. Must not merge a branch when both wrote (#1099).

**#1064 · Convergence with real processes.** Faults, restarts, late claims, skewed clocks, three devices; measures the
first-guess numbers of D3163 and D3164 and the apart grace (Q1). Takes #1049 and all of Step 4. Checks the meeting
decision with steps typed between reconnecting and `caught up`, and with three devices, where each connection's first
haves differ (Q3's limit).

**#1065 · The two-device scenario end to end.** Runs `two-devices.feature` and writes the guide to run two devices by
hand. Takes everything. Its comment's @extended "offline words waiting for a lock" was dropped from the scenarios with
#1099 (the file on main no longer has it).

**#1106 · Two virtual machines.** The same checks on two machines, listeners bound to their network addresses (D3160,
with its warning). Takes #1065. Must not make the listener bind beyond 127.0.0.1 by default.

**#1107 · Times in UTC.** Lists every time written to a file or the wire: steps and lock entries (kernel, already UTC),
the document folder's files (no times so far), logs, protocol 4's `time` fields. Nothing in this skeleton adds a local
time.

**#1108 · A formal rule for claims on a skewed clock.** A kernel rule every replica applies alike. The host's monotonic
cap (§2.3 step 3) stays beside it. Must not change D3065 without the owner.

## 5. Open questions

The most consequential first, Q2 among them because #1043 is being built. Each has options, what reversing costs, and
a recommendation. All ten were answered by the owner on 2026-12-18:

| Question | Answer | Taiga |
| --- | --- | --- |
| Q1 When a device is apart | (d): after 1 s without a caught-up connection, once the document has met another device | #1063 |
| Q2 How long a document host stays open | (c): every document from the program's start until it stops | #1043 |
| Q3 On what both wrote is decided | (a): the two first `have`s of the connection | #1063 |
| Q4 How text events are made | (a): a `ShownText` per window, compared; kernel and session reads | #1053 |
| Q5 The author's place | `AuthorPlace` in `place.toml` | #1063 |
| Q6 What starts a first replica | (a): a window's hello for an id not here | #1062 |
| Q7 The "also wrote" note | `offline_branch` about the other's branch | #1048 |
| Q8 A caret flag for Enter at a paragraph's start | none; the window keeps its caret and sends `look` | #1053 |
| Q9 Pruning between devices | none in the cut | #1060 |
| Q10 A failed store | (a): the document closes until the program restarts | #1043 |

**Q1. When is a device apart, and how soon?** D3120 says the host ends the session and types on an offline branch "when
the device counts itself apart"; D3164 says a document is connected while one of its connections has reached caught up.
Not said: a device that never met another for this document, and how long a moment without a caught-up connection may
last. Such moments happen in ordinary work: D3161's "twice" closes a caught-up connection and keeps a newer one not yet
caught up; D3081 drops a connection that falls behind; a peer's document host restarts after a panic. If someone else
wrote in that moment, it is "both wrote", and in the cut the two never share a text again (#1066 is out). #1063's
description says "a brief blip doesn't count".
- (a) Apart whenever no connection of the document is caught up: a lone device too, and from opening until the first
  caught up. A lone device always shows the bar and its sessions claim nothing, so the one-device tests (#1057) never
  exercise the kernel's claims and hand-over, and the place and claim-nothing work moves from Step 4 into Step 2.
- (b) Apart only after the document was connected in this opening and lost it. A device restarted while the network is
  down types on main; if both Ana and Ben do so, their texts merge by the text's ids when they meet, the case #1099
  rejected.
- (c) Apart only when device addresses were given and none is caught up. A device that is only dialled never counts
  itself apart: the same problem as (b) on its side.
- (d) Apart when no connection of the document has been caught up for a grace of 1 s, and the document has met another
  device on this device before (`has_met`, kept in `place.toml`: a connection once caught up, or a first replica). A
  document that never met anyone cannot be on another device, so typing on main there loses nothing. 3 s quiet plus
  1 s grace leaves under a second of the scenarios' 5 s for the window.
- *Reversing:* host-only for all; but (b) or (c) leave texts merged on main that cannot be taken back.
- *Recommendation:* (d): #1099 holds wherever two devices share a document, a lone device shows no bar and tests its
  claims on one device, and a moment between two connections forks nothing.
- **Answered by the owner, 2026-12-18: "Agreed, option (d)."** Apart after 1 s without a caught-up connection, and only
  for a document that met another device here before (`has_met` in `place.toml`) (Taiga #1063).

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
- **Answered by the owner, 2026-12-18: "Agreed, option (c)."** Every document in the data folder is opened at the
  program's start, recovery first, and stays open with its diallers until the program stops (Taiga #1043).

**Q3. On what does a device decide that both wrote?** D3120 asks whether the history holds a step the offline branch
lacks, when the device meets again; the scenarios say each device decides "on what it had when it caught up". Fable
walked "Ana types at once when the connection is back": Ana has nothing to send, so Ben gets her `caught up` first and
decides "only I wrote"; Ana is still apart until Ben's `caught up` reaches her, so her " red" starts her offline branch;
at her `caught up` her test finds Ben's "!": both wrote. Ana ends on a kept branch without "!", Ben on main without
" red": the opposite of the scenario. The two ends decide at different moments, on different histories.
- (a) Decide on the two first `have`s of the connection, which both ends hold: both wrote when each holds a step the
  other lacks. When not, each device merges its offline branch, if any, into main, including what it typed between
  reconnecting and `caught up` (§2.6's table). Both reach the same verdict whichever `caught up` comes first. Its limit:
  with three devices, each connection has its own first haves; #1064 tests that, and the cut's scenarios name two.
- (b) Decide at the other's `caught up`, on the history then, as drafted; and keep a device that is reconnecting on
  main (no offline session between hello and `caught up`). Typing in that second goes on main with claims; but the
  other end may already have decided, and Ben's catch-up may carry Ana's new step, so verdicts can still differ.
- *Reversing:* host-only; but a wrong verdict in the cut forks a text for good.
- *Recommendation:* (a), written as a decision by #1063 with D3120's test replaced by it (D3120 is current: the owner's
  agreement is needed). The note names the other from their presence, or "another device" when none is known.
- **Answered by the owner, 2026-12-18: "Agreed, option (a)."** The verdict is taken on the two first `have`s of the
  connection; when not both wrote, each device merges its own offline branch, if any (Taiga #1063).

**Q4. How the window's text events are made, and how own pending words stay shown.**
The window draws its own pending words, marked waiting, while the kernel's branch view hides them (pending steps are
hidden, `BranchView::is_hidden`). Others' steps then land next to them.
- (a) The host keeps a `ShownText` per window and compares it with what the window should show after every change
  (§3.1); "what it should show" is the branch's text with the author's own pending steps shown, which needs a kernel read
  (a branch view showing one author's pending steps), and, for the typing window, the live session's characters with
  their provisional ids (a read of the session's locked text in order).
- (b) Events made from each step's primitives, placed against the text after it, and special cases for released
  pending steps, a lost lock, a merge and a switch of branch.
- *Costs:* (a) a copy of the text per window and a pass over it per change, linear in the text (fine for the cut; M2's
  load test measures it), one kernel read and one session read, both on #1043's path. (b) a path per source, each a
  place for the window and the core to disagree, with no tombstones in the window to tell.
- *Reversing:* host-only either way; the kernel read stays useful.
- *Recommendation:* (a), with `Named` a rename in `ShownText`, never a delete and an insert; the kernel read from
  E18.1's block, with Fable's view on its shape.
- **Answered by the owner, 2026-12-18: "Agreed, option (a)."** A `ShownText` per window, text events from comparing
  it with what the window should show; a kernel read of a branch with its author's pending steps shown, and a read of
  the live session's text (Taiga #1053).

**Q5. The author's place: its shape and its file.** *Follows from* D3120 and D3057 (§3.3). The shape keeps the branch
apart from being apart, so that a device on a kept branch (both wrote) can go apart again: it stays on that branch,
claims nothing, and decides nothing at the next meeting. Recommendation: `AuthorPlace` as in §3.3, in a file of its own,
`place.toml`, as D3086 does for each item; #1063 amends D3086.
**Answered by the owner, 2026-12-18: "Agreed."** `AuthorPlace` as in §3.3, in `place.toml` (Taiga #1063).

**Q6. What starts a first replica.**
- (a) A window's hello for a document id not here: `documents` opens a first-replica host and dials the devices given;
  the welcome waits until caught up, up to a time, else the hello fails with `not_found` and nothing stays on disk.
- (b) A command-line flag, `--fetch <id>`, then windows as usual.
- *Recommendation:* (a): the URL is what Ana gives Ben, and the headless tests call `Documents::open(id,
  FirstReplica)` directly. A typo in a URL then costs a few dial attempts, nothing on disk.
- **Answered by the owner, 2026-12-18: "Agreed, option (a)."** A window's hello for an id not here starts a first
  replica (Taiga #1062).

**Q7. The "also wrote" note in protocol 4.** Reuse `offline_branch { branch }` (D3012), whose `Branch` names whose
branch it is (in "both wrote" there are two, and D3012's event meant one's own) and which #1066 later turns into the
offer, or a new event. Recommendation: reuse it, with the other's branch and their name as its label.
**Answered by the owner, 2026-12-18: "Agreed."** `offline_branch` about the other's branch, their name (or "another
device") as its label (Taiga #1048).

**Q8. Enter at a paragraph's start: does protocol 4 carry a caret flag?** (Taiga #1053, 2026-12-18.) D3125 says the
window keeps its caret after the paragraph's break and ignores the answer's caret. Recommendation: no flag; the window
sends `look` with its caret after such an Enter, so that others see the caret where Ana does; tested by #1055.
**Answered by the owner, 2026-12-18: "Agreed."** No flag (Taiga #1053).

**Q9. Members for pruning.** D3162: prune nothing unless every device is given the same full set. Recommendation: the
cut never prunes; acknowledgements are sent and kept, pruning stays tested in the kernel, and the floor travelling with
the entries is tested headless with a floor made by hand (#1029). #1060's description ("members are the configured
peers") changes accordingly.
**Answered by the owner, 2026-12-18: "Agreed."** The cut prunes no lock entries between devices (Taiga #1060).

**Q10. What a document host does when its store fails.** `JsonLinesStore` refuses every later write once a flush failed,
until the program restarts (D3087). #1043 goes on taking steps, which then wait in the causal buffer, and leaves the
rest as deferred work.
- (a) The document closes: its windows get a protocol 4 close code saying the document cannot be saved, its
  connections drop, and `documents` refuses to open it until the program restarts.
- (b) It stays open to read: windows see the text and refuse typing, connections drop.
- *Recommendation:* (a) for the cut, as nothing can be stored and nothing may be passed on before it is stored
  (D3050); (b) is a later nicety. #1043 writes it.
- **Answered by the owner, 2026-12-18: "Agreed, option (a)."** The document closes until the program restarts
  (Taiga #1043).

## 6. Out of the cut

Beyond the plan's list, what this skeleton leaves out on purpose:

- Undo and redo in the window, and session undo through `TextTyping`.
- Offering a branch for merging (#1066), partial merges (#1101); a person switching branches.
- An owner ending a vanished device's lock (#1034); dishonest peers (#1030); rates per peer (M9).
- Pruning lock entries between devices (Q9); compacting version vectors (#1086).
- The head of a text held by a claim (#1089); Enter at a paragraph's start not refused below a held end (#1105).
- A right-sticking text anchor; what holds an object in text; references to headings (the drafts of the D3123 talk).
- A meeting decision that holds for three devices and more (Q3's limit): Taiga #1118.
- A document whose store failed staying readable (Q10's option b): Taiga #1119.
- Opening documents on demand when many make keeping all open costly (Q2): Taiga #1120.
- Several documents on one connection; finding peers; connections across routers; QUIC (D3160, D3161).
- A store write per document host on a thread of its own (D3081: if M2's load test asks for it).

## 7. Order of work

Once the seams of §3 are agreed, the work splits along them.

```text
              #1113 names ──────────────────────────┐
 #1051 ─► #1052 ─► #1043 host core ─┬─► #1044 sessions ─► #1053 text events ─► #1042 dispatch ─► #1048 ─► #1055 ─┐
            ▲        ▲ (types of §3)│        │                                                                 │
            │   kernel reads #1117  │        └─► #1054 previews ─► #1047 own windows ─► #1056 own-window half ─┼─► #1057
            │                       ├─► #1045 recovery, #1046 create/open                                     │
   TextTyping moves branch          └─► #1059 sync (headless) ─► #1062 first replica                          │
   (#1044; entries handed out: built)          └─► #1060 locks ─► #1061 presence ─► #1056 rest ─► #1063 ─► #1064 ─► #1065 ─► #1106
 #1049 harness: from now, beside everything;   #1107, #1108: beside Step 4
```

- **Critical path:** #1052 (with the `TextTyping` additions of §3.2) → #1043 (with the kernel reads of #1117) → #1044 →
  #1053 → #1042 → #1048 → #1055 → #1057 → #1063 → #1065.
- **Side by side once #1043's types are in:** #1059/#1062 (headless), #1045, #1046, #1054, #1049, and on the web #1048
  against the generated types.
- **First:** #1043 lands the types of §3 as code, so that the others build against them, not against this note.
- #1113 before #1053, as it renames what #1053 puts into the schema.

## 8. Decisions to write

| What | From | Task |
| --- | --- | --- |
| Offline work stays a branch, unmerged, when both wrote; supersedes D3027 in part | #1099 | #1063 |
| When a device is apart: 1 s grace, and only once the document has met another device (the owner, 2026-12-18) | Q1 | #1063 |
| The meeting decision on the two first haves; amends D3120's test (the owner, 2026-12-18) | Q3 | #1063 |
| The author's place in `place.toml` beside the store; amends D3086 (the owner, 2026-12-18) | Q5, D3120, D3057 | #1063 |
| A vanished device's held words and previews go when the device is apart; amends D3162 and D3164 | #1099's scenarios | #1061 |
| An opening is listed as its host starts, before the store opens (D3090, proposed); D3086's wording follows | #1088's note | #1043 |
| Every document host is open from the program's start until it stops (the owner, 2026-12-18; D3091, proposed) | Q2 | #1043 |
| A failed store closes its document until the program restarts (the owner, 2026-12-18; D3093, proposed) | D3087, Q10 | #1043 |
| The window's text events come from comparing what it holds with what it should show (the owner, 2026-12-18) | Q4 | #1053 (host side with #1043) |
| A kernel read of a branch with its author's pending steps shown, and of the live session's text (D3075, proposed) | Q4 | #1117 |
| Protocol 4 for the cut: `named`, `not_found` for provisional ids, `PreviewData`, `connected`, the notes (minor version) | D3120, D3164, Q7, Q8 | #1053, #1048 |
| The peer bodies: presence and preview, format 1 | §3.5 | #1061 |
| A window's hello for an unknown id starts a first replica (the owner, 2026-12-18; D3190, with D3191 proposed) | Q6 | #1062 |
| The cut prunes no lock entries between devices (the owner, 2026-12-18) | Q9 | #1060 |
