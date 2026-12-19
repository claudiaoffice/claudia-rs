# The first P2P cut: where the code goes

Dec 17, 2026 · agreed with the owner, before Step 1 of the cut (`2026-12-16-p2p-cut-plan.md`, Taiga tag `p2p-cut`)

The cut adds the first code that is not the kernel: a program per device, the work with the browser's windows, one
task per open document, and connections between devices. This note says where each goes and how they meet, so
that the sessions of Step 1 build one design rather than three. It decides nothing about typing (#1050) or the wire
between devices (#1058); those come to the owner on their own. What the owner agrees here becomes decisions from
E18.2's block (D3080–D3119), written by #1041. Second opinion: Fable, whose points are folded in.

## Crates

```text
                 claudia-server  (lib + the binary `claudia`)
                 ├── claudia-protocol      protocol 4 types (D3014)
                 ├── claudia-composes      the text model (new, #1051)
                 │   └── claudia-core
                 ├── claudia-document-file the plain-file store (D3050)
                 │   └── claudia-core
                 └── claudia-core          the kernel, no I/O
```

- **`claudia-server`**, as the transition plan names it (crate layout, "Server"): a library holding the modules below,
  and one binary, `claudia`, whose `main.rs` only parses the command line and starts the library. It is the only
  crate with async code, the network and the clock, and the top layer, so the coding standards' layering (§3) holds.
- **`claudia-composes`**, as the transition plan names it ("Engines"): the text model of #1051 and the edits of #1052,
  read from and lowered to the kernel's content and primitives. It knows nothing of the network, the store or the
  protocol. #1051 decides this; the note proposes the plan's name so that #1051 need not invent one.
- **No crate of its own for the connections between devices**, nor for the document host, in the cut: modules of
  `claudia-server`. A crate would buy nothing now (its tests would still need `tokio`), and module privacy keeps the
  boundary. To keep a later move cheap, `host` and `connection` use neither `web`, `window` nor `claudia-protocol`:
  the document host sends events of its own, and `window` turns them into protocol 4, as D3014 says the server does.
  When M9 puts TLS and keys on the connections (`claudia-crypto`, below the server), `connection` can become a crate.

## Inside the program

```text
 window ──WebSocket──► window task ──commands──►  document host   ◄──steps, locks──  connection task ◄──► other device
         ◄───────────  (one per      ◄─events───  (one per open    ───events──────►  (one per connection)
                        window)                    document)
                                       documents: which document host serves which document; opens one on demand
```

| Module       | What it is                                                                                          | Task         |
| ------------ | --------------------------------------------------------------------------------------------------- | ------------ |
| `program`    | The command line, the data folder and its lock, the settings file, starting and stopping            | #1041        |
| `web`        | `axum`: the web build at `/`, one WebSocket route for documents, the debug route for the fingerprint | #1041, #1049 |
| `window`     | One task per window: the `hello` handshake, dispatch of the cut's methods, protocol 4 events         | #1042, #1048 |
| `documents`  | From a document to its document host: starts one on demand, never two for one store                | #1043, #1046 |
| `host`       | One document host per open document, the only code that touches its replica and store               | #1043–#1047  |
| `connection` | One task per connection to another device: catching up, then live steps, locks and presence         | #1059–#1062  |

The module for windows is not called `session`, since the kernel's `Session` is the lock session.

**The document host** owns the `Replica` and its store: one writer per document (coding standards §14).

- *A synchronous core in a thin task.* The core takes a command and the time and returns events and its next deadline,
  the shape `Session::is_over` already has. A thin `tokio` task around it reads the channels and sleeps until the
  deadline. So the timers of #1044 are tested without a runtime.
- *The clock.* The time is the wall clock in seconds, as the kernel takes it (D3028; proposal P10 in
  `e18-1-locks.md`), not a monotonic one, since a saved session outlives a restart. The timers must stand a clock that
  jumps.
- *Writes to the store block.* `PlainFileStore` writes with `std::fs` and syncs. In the cut the document host writes
  inline; a Taiga item asks the load test of M2 whether that is enough. If not, a thread per document host is the
  likely change, and it touches only the thin task.

**Windows and connections** reach a document host only through channels.

- *Commands in.* Windows and connections each have a channel of their own, and the document host serves windows first
  (§14: interactive work first), so a connection catching up cannot hold up typing. A connection reads its catch-up
  from the store in parts.
- *Events out.* There is one bounded channel per receiver, filled without waiting. A receiver that falls behind is
  dropped: a window is closed, and a connection reconnects and catches up by its version vector. No broadcast channel:
  its slow receivers lose events silently, and windows and connections need different events (protocol events against
  steps and lock entries).
- *Snapshot and subscribe in one command.* Opening a window, or starting a connection on a document, is one command
  that answers with what is there and subscribes to what comes next, so nothing is missed or sent twice.
- *Stored before passed on* (D3050). A document host sends on only what the kernel call returned as delivered. When a
  receive fails part way, the steps delivered before the failure still go out.
- *A connection is not a window.* It may carry several documents (#1058 says whether), and a device that gets its first
  replica (#1062) asks for a document that has no document host and no store yet. That is why `documents` opens
  document hosts on demand.

**A panic stays in its document** (coding standards §6). The program watches each document host. If one panics, its
windows are closed with one of protocol 4's close codes (R1), its connections drop, and opening the document again
starts a new document host from the store.

**One program per data folder.** The store's own comment says that two writers on one folder would give out the same
numbers. So the program locks its data folder at start (`std::fs::File::try_lock`) and refuses to start if it can't.

## Ids: per opening, author and document

D3024 makes the id in every dot random and per device **and** document, so that a device cannot be followed from one
document to the next. *Decided by the owner, 2026-12-17:* it goes one step further and is drawn anew **every time a
replica is opened**, and never used again. The note calls it the **opening id**; the code's `DeviceId` and D3024's
wording follow when the owner agrees the word.

Why not keep one id per device and document in the store: a replica's files get copied. Ann shares document 123 and
mails a copy, `b.claudia`, to Ben. With the id in the file, Ben's program would go on counting under Ann's id, and its
next step would get the same id as Ann's next step, though they are different steps; when the two copies meet, each
takes the other's step for one it already has, and they never agree again, without an error. A store restored from a
backup does the same: it counts on from yesterday and gives out ids sent today. No check for copies catches every
case; a fresh id per opening rules them out. (Second opinion: Fable, which found the backup case.)

- **Opening id.** The document host draws one when it opens a replica, including after a panic or a crash.
  An id that makes no step and no claim appears nowhere, so opening to read costs nothing.
- **What it costs, accepted by the owner.** Undo reaches back only to the start of the opening: undo is per author and
  id (D3031), and earlier openings had other ids. Office programs lose undo on closing too, and a person who dislikes
  the last edits can still start a branch from an earlier state. Each opening that makes a change adds 16 bytes to
  every version vector, about 160 KB after 10,000 editing openings; compacting them is later work.
- **Crash recovery.** A saved lock session belongs to an opening that did not close cleanly, and its claims carry that
  opening's id, so a new opening cannot find them by its own id. Therefore:
  - The program keeps, beside each document's store, the list of its openings that have not closed cleanly. An id is
    added before its first claim and removed once its claims are released. A list, not only the last id, because an
    opening may crash again before it has cleaned up after the one before.
  - Recovery runs before any editing: it ends the saved session and releases the claims of every id on the list.
    Otherwise the old claim would refuse the person's own new typing for up to the longest time (D3028).
  - The recovered result is made under the new opening's id. The kernel counts it as another's step behind the old
    claim, holds it until the release, which follows at once, and keeps that claim for good (D3032): one small entry
    per crash, accepted by the owner rather than changing the kernel's rule.
  - In the cut, a document's store never leaves the locked data folder, so the list is proof enough that a saved
    session is the program's own. Before files travel (M9), recovery needs a token kept in the program's data folder,
    not in the file: without it, a program drops a saved session it finds and releases nothing, since claims lapse
    after the longest time anyway. Otherwise Ben's program would publish Ann's unfinished typing, which Ann's program
    publishes too.
- **Author id.** *Decided by the owner, 2026-12-17:* drawn per author and document, as claudia's privacy model wants,
  and kept beside the document's store, so the author stays the same across openings. A stable identity across
  documents comes only when a person chooses to sign with their own key (an option of M9). In the cut the author's name
  comes from the settings, travels in presence, and stays out of the logs (§6). Later a person chooses a user name per
  replica, shown in its history and not secret (the owner, 2026-12-17; Taiga #1081). One person on two devices in one
  document shows as two authors unless they sign.
- **Program run.** A connection's hello needs to tell that a program reached itself, or that two devices dialled each
  other at once. *Decided by the owner, 2026-12-17:* a random number per run of the program, never kept, so nothing
  new can be followed.

Randomness is the program's (`getrandom`); the kernel draws none.

## The data folder

```text
<data>/settings.toml          idle, longest and radius (D3028), the author's name; written with defaults if missing
<data>/documents/<id>/        one PlainFileStore per document, with its author id and its openings not closed cleanly
```

`<id>` is the document's id in a form safe for file names and URLs, made from the creating step's dot (#1021, pull
request 26). Its form is #1046's to choose. The WebSocket route is `/api/docs/{id}/ws`, the one of the two Python
routes the transition plan keeps.

## New dependencies

Each needs its line in the patch notes (coding standards §7) and must pass `cargo deny`. `deny.toml` refuses two
versions of one crate, and these trees often bring them, so default features are trimmed and a `skip` entry may be
needed, each with its reason.

| Crate                           | For                                             |
| ------------------------------- | ----------------------------------------------- |
| `tokio`                         | The runtime, channels, timers (transition plan) |
| `axum`, `tower-http`            | The web server, its WebSocket, static files     |
| `tracing`, `tracing-subscriber` | Logs (coding standards §6)                      |
| `clap`                          | The command line                                |
| `getrandom`                     | Opening, author and program run ids             |
| `toml`                          | The settings file (already used by `xtask`)     |

What the connections put on the wire, and with which crate, is #1058's.

## Tests

- **Without a browser.** `claudia-server`'s own tests start document hosts and connections in one process over real
  sockets on `127.0.0.1`, with no `axum` route and no text model. This is how #1059 and #1062 are built and tested
  first.
- **With browsers.** The end-to-end harness of #1049 starts real `claudia` programs, each with its own data folder and
  port, next to `tests/e2e/live.py`, and compares their fingerprints over the debug route. The debug route exists only
  when the program is started with `--debug`.

## Words, for the owner

1. **"Host".** D3028, D3057 and the kernel's comments say "the host" for whatever runs the kernel: in the cut, the
   `claudia` program. The glossary's *Server* avoids "host" for a server. Agreed: two words for `vocabulary.md`.
   *Host*: the code above the kernel that drives it, never a name for a server. *Document host*: the task of the host
   that owns one open replica. The code always says "document host" for the task, never "host" alone.
2. **"Peer".** The plan, the tasks, `CONTRIBUTING.md` and the coding standards say "peer" for another device, as one
   device sees it ("steps from peers"). *Decided by the owner, 2026-12-17:* the glossary defines it so (*Peer*:
   another device, as one device sees it; never a person), and *Device* no longer avoids it. Nothing is renamed. The
   code says "device" for the thing, and "peer" only for the relation (`steps_from_peers`), never as a type.
3. **"Link".** The glossary avoids "link" twice (for *Pin* and *Reference*). The plan's "peer link" becomes
   *connection* (to another device): the glossary's *Device* says devices "connect". Agreed: `vocabulary.md` gets
   *Connection*: a connection between two devices over which they pass each other the steps of their documents. The
   module is `connection`. A window's WebSocket is called the window's, never "a connection" alone.
4. **"Joining" (#1062).** The glossary's *Merge* avoids "join", and "joining" two paragraphs is D3034's. The glossary's
   *Device* already says how it happens: connecting to another device "is also one way to get a first replica".
   Agreed: #1062 becomes "A second device gets its first replica from another device", and the code says "first
   replica". "Newcomer", the convergence tests' word, stays in the tests.
5. **Is the program a server?** The glossary's *Server* is a device with "no screens of its own", run as a shared
   service; a *web client* is "served by a device". In the cut, `claudia` is a device that serves web clients on one's
   own computer. Agreed: in the cut it is a device and is called one; the crate keeps the transition plan's name
   `claudia-server`, which is a name of code, not of the glossary's server.

## Questions for the owner, answered

The owner answered yes to all four on 2026-12-17, with question 3 decided as an opening id (see "Ids").

1. Crates: `claudia-server` with the binary `claudia`, and `claudia-composes` for the text model, as the transition
   plan names them; document host and connections as modules of the server in the cut. *Agreed.*
2. One document host per open document, a synchronous core in a thin task, windows and connections reaching it only
   by channels, as above. *Agreed.*
3. A random id per program run for the connections' hello. *Agreed.* (Decided by the owner, 2026-12-17: an
   opening id drawn anew at every opening of a replica, with the list of openings not closed cleanly and recovery
   before editing, and author ids per document; #1041's text changes accordingly.)
4. The words: *host* and *document host*, *peer* for another device as one device sees it (the owner's own
   definition, 2026-12-17), *connection* instead of "link", *first replica* instead of "joining", and the program
   called a device. *Agreed.*
