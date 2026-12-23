# E18.2 · The document host

Task #1043 of the first P2P cut, after the architecture note `doc/notes/p2p-cut-architecture.md` ("Inside the
program", agreed with the owner), D3081 and the design skeleton (`doc/notes/p2p-cut-design-skeleton.md`, branch
`e18-2-cut-design-skeleton`). It builds, in `claudia-server`, one document host per document, which alone touches the
document's replica and store, and `documents`, which opens every document at the program's start and stops them all
at its stop, never two for one store. Windows attach and detach; steps from connections are delivered and passed on
to every window. It proposes D3090–D3093, undecided until the owner agrees their text.

**The owner's answer on the lifetime, 2026-12-18** ("Agreed, option (c)", Taiga #1043 and the skeleton's Q2): when the
program starts, it opens every document in its data folder, recovering first (#1045). Each document host stays open,
with its connections, until the program stops, whether or not a window is open. #1043 first built a document host
that closed with its last window; that is gone. D3091 records the answer and how it is built.

The owner's other answers on the skeleton so far, for the tasks after this one (Taiga #1043, #1063): Q1 (d), a device
counts itself apart after a grace of 1 s, and only once the document has met another device; Q3 (a), the meeting
verdict comes from a connection's first two haves. Neither is built here. Q10: a store that fails closes its document
until the program restarts, built here as D3093. Q4: a window's text events come from a copy of the text it is shown
(`ShownText`), compared with what it should show; that is #1053's, so this task sends no text events (below).

| Item | Where | What it is |
| --- | --- | --- |
| `Documents` | `documents` | Every document's document host: `open_all` at start, `stop` at the stop (D3091), `attach_window`, `connection`, the program run ids (D3161); `with_stores` for stores other than the file's |
| `ProgramRunId` | `documents` | Drawn per run and document on first asking, kept in memory, the same across document hosts (D3161) |
| `ConnectionSender` | `documents` | The document host's end of a connection's channel: `receive(sealed step)`, `closed()` (for #1059) |
| `DocumentHost`, `Attached` | `host` | The synchronous core: opening sequence, windows attached, receive, fan-out, clean close; public, so that tests and #1044 drive it without a runtime |
| `serve` | `host` | The thin `tokio` task: the stop first, then windows, then connections; sends without waiting |
| `AttachedWindow` | `host` | A window's side: its id, the version vector it was told, `next_event()`; dropping it detaches it |
| `WindowEvent` | `host` | What goes to a window: only `StepsDeliveredInterim { steps }` for now, no text event, which #1053 replaces |
| `WindowRequest`, `ConnectionRequest` | `host` | The two channels' requests (crate-private) |
| `DataFolder::document_ids`, `check_document_id` | `program` | The documents in the data folder; the check of an id (gone with #1127, `e18-2-typed-document-ids.md`) |
| `Program::serve`, `Program::documents` | `program` | Opens every document, serves, then stops every document host |

## How it works

- **Opening** (D3090). The document host's task opens the document's folder (a new opening id), puts the opening on
  the list of openings not closed cleanly, opens `JsonLinesStore` and `Replica::open`. A failure takes the opening off
  again; it is logged without the document's id, the document host ends at once, and `documents` refuses the
  document, with the reason, until the program restarts (D3093). Crash recovery
  (#1045) runs in `DocumentHost::open`, between opening the replica and serving windows (D3095,
  `e18-2-crash-recovery.md`).
- **Start** (D3091). `Program::serve` calls `Documents::open_all` before it serves: one document host for each folder
  of `<data>/documents/` with a document's id for a name and a `document.jsonl` in it.
- **Attaching.** One request, answered with the replica's version vector and followed by every event: nothing is
  missed or sent twice. A window whose `AttachedWindow` is dropped detaches; only it is dropped.
- **Unsealing.** A connection passes a step sealed as it came (`SealedStep`); the document host unseals it, as
  `connection` never unseals (D3160). A step that cannot be unsealed, or whose bytes name another id, is refused,
  logged without its bytes, and nothing goes out.
- **Fan-out.** `DocumentHost::receive` passes on only the dots `Replica::receive` delivered (D3050), also when it
  fails part way; one function makes the event for every window, for #1053's window commands to use too.
- **Sending.** One bounded channel per window (128 events, D3119), filled with `try_send`; full or closed, the window is
  detached and its channel dropped, which the window sees as `None` once it has read what is in it (D3092).
- **Stop** (D3091). When serving ends, `Documents::stop` sets a flag every document host watches, and waits for each
  to end. A document host closes its core first (a clean close takes the opening off the list), then its channels, so
  `ConnectionSender::closed` means the store is closed.
- **A store that fails** (D3093). After a write fails, the document host passes on what was delivered before, then
  ends: not a clean close, so its opening stays on the list. `documents` keeps the document closed for the rest of the
  run: a window is refused with `Error::StoreFailed`, a connection finds no document host.
- **A panic.** Each document host has a watcher task that logs a panic (no ids, no content) and sets an "ended" flag;
  `documents` starts a new document host, when a window attaches, only once the last one's flag is set. One attach
  starts a new one once at most, so that a document host that panics as it opens is not started again and again
  (`Error::DocumentHostEnded`); once the program stops, attaching is refused (`Error::Stopping`). Both were found by
  the last review: an attach after the stop, or on a store that panics as it opens, looped for good.
- **Clean close** (D3074, #1088). No write to the store failed in the opening, and every claim of the opening has a
  release, read from `Replica::lock_entries`.

## Assumptions

- The core takes no time yet: no request in #1043 needs one, and the deadline and `tokio`'s `time` feature come with
  the timers of #1044. D3081's shape ("a command and the time, returns events and its next deadline") is kept for it.
- The connection side built here is only the document host's end of the channel (`ConnectionSender`,
  `ConnectionRequest::Receive`); the connection task, its diallers and the wire are #1059's.
- A step a connection passed is not stored until the document host takes it: if the document host stops or panics
  first, the step is dropped and the connection catches up again.
- A document that cannot be opened is refused until the program restarts, as one whose store failed (D3093); the
  reason goes to each window as text, in `Error::Document`, as the first error cannot be copied.
- A new kind of request (such as #1049's fingerprint) that reaches a document host that has ended is dropped with its
  channel: its caller in `documents` waits for the end and then gets the document's refusal, as `attach_window` does.
- `documents` keeps an entry per document opened or asked for in a run (its program run id and its document host),
  checked to be a document's id first; entries are never removed while the program runs.
- Opening a document (reading its file, maybe compacting it, replaying its steps) runs on a thread for blocking work
  (`spawn_blocking`), so that a large document holds up no other (coding standards §14); the writes stay inline in
  the document host's task, as D3081 says.
- Window events (Q4): attaching is answered, detaching closes the window's channel, and
  `StepsDeliveredInterim` is the only event, so that fan-out is seen; it is named so that nobody takes it for a text
  event or builds on it (second opinion, Fable), and #1053 replaces it with the text events from `ShownText`. The
  kernel reads those need are #1117's.
- A refused step is not told to the connection: #1059 decides whether it needs an answer to close with "malformed"
  (D3163).
- At the stop, the windows' channels close without a reason: the window cannot tell a stop from a panic or from
  falling behind. The skeleton's `WindowEvent::Closing { reason }` is #1042's and #1048's.
- `attach_window` holds no lock across an await: the map's mutex is held only to read or start an entry.
- Rights are `AllowAll`, as everywhere in M1.

## Wording points for the owner

- D3081 and the architecture note call what windows and connections send a document host "commands"; the code says
  `WindowRequest` and `ConnectionRequest`, since the glossary's *Command* is one change to a document's content.
- D3074, D3086 and the architecture note say an opening is listed "before its first claim"; D3090 lists it before any
  write, as #1088 found is needed.

## Where it differs from the design skeleton

The skeleton (§3.1, §3.6) names some things otherwise; the names here follow the glossary:

- `WindowCommand::Join`/`Leave` here are `WindowRequest::Attach` and the detach: the glossary's *Merge* avoids "join",
  *Leave* is ending one's place in a document, and *Command* is a change to content.
- The skeleton's window brings its `WindowId` (protocol 4's `ConnectionId`); here the document host gives it. Either
  way is a small change in `Attached`.
- One `ConnectionRequest` channel here; the skeleton has `peer_steps` and `peer_presence` apart, which #1059 and #1061
  can split.
- `Documents::open(document, OpenFor)` is `open_all` and `attach_window` here; the skeleton's `HostSlot::Failed` is
  `HostState::StoreFailed`.

## Tests

- `src/host/document_host/tests.rs`: a clean close, a failed write, claims of this opening and of another.
- `tests/failing_stores/`, over `tests/failing_store/`, a memory store that fails or panics at the n-th append:
  the opening is on the list before the store opens; a failed store or replica leaves the list as it was; clean close,
  failed writes, a list that cannot be written; attach answers what is there; fan-out; detach; only stored steps go
  out when a receive fails part way; a step that cannot be unsealed is refused; a panic stays in its document (must not break); a store that cannot be opened is
  refused to every request, of any kind, until the program restarts, and tried only once; a document host that panics
  as it opens is not started again and again; a store that fails closes its document until the program restarts (must not
  break).
- `tests/document_host.rs`: fan-out over real channels (must not break), a window attaching later, a window detaching
  drops only it, the document host stays open without windows, every document host closes cleanly at the stop (must
  not break), no document opens once the program stops, the documents of the data folder are open from the start
  with what was stored, an empty data folder,
  a slow window detached, documents apart, a refused id, program run ids.
- `tests/program.rs`: the program opens its documents, opens every document at its start and closes each cleanly at
  its stop, and says when the folder of the documents cannot be read.

## Mutation testing

`cargo mutants` on the changed files: every mutant is caught or times out (a test then waits for an event or an end
that never comes), but one, excluded in `.cargo/mutants.toml` with its reason: dropping a window without sending its
detach, as the window's closed channel detaches it at the next event all the same. The detach keeps the set of windows
exact for presence (#1047), whose tests will tell the two apart.

## Not built here

Protocol 4 and the handshake (#1042, #1048); lock-session timers and the core's deadline (#1044); recovery (#1045);
creating a document (#1046); presence (#1047); text events (#1053); connections and diallers (#1059–#1062). No window
command exists yet: fan-out is shown with steps from a connection, and the test that one window's command reaches
every window is #1053's (changed with the owner's agreement, 2026-12-18).
