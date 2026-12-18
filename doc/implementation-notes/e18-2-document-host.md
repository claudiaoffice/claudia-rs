# E18.2 · The document host

Task #1043 of the first P2P cut, after the architecture note `doc/notes/p2p-cut-architecture.md` ("Inside the
program", agreed with the owner) and D3081. It builds, in `claudia-server`, one document host per open document,
which alone touches the document's replica and store, and `documents`, which starts one on demand and never two for
one store. Windows attach and detach; steps from connections are delivered and passed on to every window. It
proposes D3090–D3092, undecided until the owner agrees them.

| Item | Where | What it is |
| --- | --- | --- |
| `Documents` | `documents` | From a document's id to its document host: started when a window attaches, waited for when ending (D3091); the run ids (D3161); `with_stores` for stores other than the file's |
| `RunId` | `documents` | Drawn per run and document on first asking, kept in memory, the same across document hosts (D3161) |
| `ConnectionSender` | `documents` | A connection's channel to a running document host: `receive(step)`, `closed()` (for #1059) |
| `DocumentHost`, `Attached` | `host` | The synchronous core: opening sequence, windows attached, receive, fan-out, clean close; public, so that tests and #1044 drive it without a runtime |
| `serve` | `host` | The thin `tokio` task: windows' channel first, sends without waiting, ends with the last window |
| `AttachedWindow` | `host` | A window's side: its id, the version vector it was told, `next_event()`; dropping it detaches it |
| `WindowEvent` | `host` | What goes to a window: `Delivered { steps }` for now |
| `WindowRequest`, `ConnectionRequest` | `host` | The two channels' requests (crate-private) |
| `Program::documents` | `program` | The program holds its `Documents`, which holds the data folder |

## How it works

- **Opening** (D3090). The document host's task opens the document's folder (a new opening id), puts the opening on
  the list of openings not closed cleanly, opens `JsonLinesStore` and `Replica::open`. A failure takes the opening off
  again and goes to the window that attached as the error. Crash recovery (#1045) has its place marked in
  `DocumentHost::open`, between opening the replica and serving windows.
- **Attaching.** One request, answered with the replica's version vector and followed by every event: nothing is
  missed or sent twice. A window that stopped waiting is detached at once.
- **Fan-out.** `DocumentHost::receive` passes on only the dots `Replica::receive` delivered (D3050), also when it
  fails part way; one function makes the event for every window, for #1053's window commands to use too.
- **Sending.** One bounded channel per window (64 events), filled with `try_send`; full or closed, the window is
  detached and its channel dropped, which the window sees as `None` once it has read what is in it (D3092).
- **Ending** (D3091). Only windows, attached or attaching, hold the windows' channel; `documents` holds it weakly.
  When the last window has detached and none is attaching, the channel closes and the document host ends: the core
  closes (a clean close takes the opening off the list), then the connections' channel is dropped, so
  `ConnectionSender::closed` means the store is closed. Each document host has a watcher task that logs a panic (no
  ids, no content) and sets an "ended" flag; `documents` starts a new document host only when the last one's flag is
  set, also when a window of a panicked one still holds its channel.
- **Clean close** (D3074, #1088). No write to the store failed in the opening, and every claim of the opening has a
  release, read from `Replica::lock_entries`.

## Assumptions

- The core takes no time yet: no request in #1043 needs one, and the deadline and `tokio`'s `time` feature come with
  the timers of #1044. D3081's shape ("a command and the time, returns events and its next deadline") is kept for it.
- The document host ends when the last window detaches; connections do not keep it open (D3091). Open for #1059
  and the design skeleton: a device with no window open while a peer types is the two-device case, and it needs a
  document host that a connection keeps open.
- The connection side built here is only the document host's end of the channel (`ConnectionSender`,
  `ConnectionRequest::Receive`); the connection task and the wire are #1059's.
- A step a connection passed is not stored until the document host takes it: if the document host ends first (its
  windows are served first, so a detach can overtake it), the step is dropped and the connection catches up again.
- `documents` keeps an entry per document asked for in a run (its run id and its last document host), checked to be a
  document's id first; entries are never removed while the program runs.
- Opening a document (reading its file and replaying its steps) runs on a runtime worker, as the writes do (D3081);
  a large document holds that worker while it opens. Moving the opening to a blocking thread is deferred work.
- After a write to the store failed, the document host goes on taking steps, which wait in the causal buffer, and
  says the failure once. What a document host whose store failed should do is deferred work.
- Rights are `AllowAll`, as everywhere in M1.
- At program stop, document hosts with windows are cut off with the runtime: their openings stay on the list, and the
  next opening recovers them. A clean stop is deferred work.
- `attach_window` holds no lock across an await: the map's mutex is held only to read or start an entry.
- A window detached because it fell behind keeps its document host open until the window is dropped, which the
  window does once it reads `None`.

## Tests

- `src/host/document_host/tests.rs`: a clean close, a failed write, claims of this opening and of another.
- `tests/failing_stores.rs`, over `tests/failing_store/`, a memory store that fails or panics at the n-th append:
  the opening is on the list before the store opens; a failed store or replica leaves the list as it was; clean close,
  failed write, a list that cannot be written; attach answers what is there; fan-out; detach; only stored steps go
  out when a receive fails part way; a panic stays in its document (must not break); a window that stops waiting to
  attach is not kept.
- `tests/document_host.rs`: fan-out over real channels (must not break), a window attaching later, detaching, the
  clean end with the last window, opening again twenty times right after the last window left, a slow window
  detached, documents apart, a refused id, run ids.
- `tests/program.rs`: the program opens its documents in its data folder.

## Mutation testing

`cargo mutants` on the changed files: every mutant is caught or times out (a test then waits for an event or an end
that never comes), but one. Dropping a window without sending its detach is excluded in `.cargo/mutants.toml`: the
window's closed channel detaches it at the next event all the same, and the document host ends once no window holds
its channel. The detach keeps the set of windows exact for presence (#1047), whose tests will tell the two apart.
Logging a store failure once rather than at every step is excluded too: no test reads the logs yet.

## Not built here

Protocol 4 and the handshake (#1042, #1048); lock-session timers and the core's deadline (#1044); recovery (#1045);
creating a document (#1046); presence (#1047); text events (#1053); connections (#1059–#1062). No window command
exists yet: the done-line's "a command from one window produces events in all of them" is shown with steps from a
connection, and its literal test goes to #1053's first window command.
