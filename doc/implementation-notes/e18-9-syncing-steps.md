# E18.9 · Syncing steps between devices

Task #1059 of the first P2P cut, after the wire decisions D3160–D3164 (agreed by the owner on 2026-12-18), D3050, the
architecture note `doc/notes/p2p-cut-architecture.md` ("Inside the program", "Tests") and the design skeleton
`doc/notes/p2p-cut-design-skeleton.md` (§2.2, §2.6, §3.4–§3.7, §4, and the owner's answers to Q1, Q3 and Q9). It
builds, in `claudia-server`, the module `connection` and the document host's side of it: on connecting, each end sends
what the other lacks, worked out from the version vectors in the have; after that every step delivered goes out live,
also one received from another device (P2P design, decision 7); a step is stored before it is passed on (D3050), and
the kernel's causal buffer orders steps that arrive early. It is built and tested headless first, devices in one
process over real sockets, then between real programs in the device harness. It proposes D3165, undecided until the
owner agrees.

| Item | Where | What it is |
| --- | --- | --- |
| `document_id`, `creating_step` | `connection::document_id` | From the creating step's dot a hello names to the document id `documents` keys documents by (`<opening>-<counter>`, the owner's form of 2026-12-19, Taiga #1046), and back: the one place #1046's `DocumentId` replaces |
| `wire` | `connection::wire` | The bytes (D3160, D3165): `PREAMBLE`, `encode`, `FrameReader` (bytes in as they come, frames out), `Message`, `Received`, `Hello`, `Kind`, `ClosingReason`, the limits |
| `Incoming`, `write_queued` | `connection::link` | The two halves of a connection's bytes: frames read, quiet after 3 s without a byte; queued bytes written, a ping after 1 s without sending, quiet when writing makes no progress for 3 s (D3164) |
| `run`, `Side` | `connection::exchange` | One connection: preamble and hellos within 5 s, then have, catch-up one part per have, caught up, live steps |
| `Connections` | `connection::dialling` | The listener and one dialler per document and `--device` address; dropping it closes every connection |
| `Ended` | `connection` | How a connection ended, which picks the dialler's wait |
| `ConnectionKey`, `Have`, `FirstHaves`, `CatchUpPart`, `ConnectionEvent`, `StepRefusal`, `HostEvents` | `host` | The shapes of the skeleton's §3.4 |
| `ConnectionChannels` | `host::connections` | The thin task's side: each connection's channel of events, and the frames of steps taken in one by one |
| `DocumentHost::attach_connection`, `keep_first_have`, `first_haves`, `catch_up`, `receive`, `to_connections`, `caught_up_received`, `detach_connection`, `have` | `host::document_host::connections` | The synchronous core of the document host for connections |
| `ConnectionSender::attach`, `catch_up`, `take_steps`, … | `documents` | A connection's requests to its document host (crate-private); `Documents::connect` starts the document host if none runs |
| `--listen`, `Program::serve_with_devices` | `program` | The address other devices connect to, `127.0.0.1:8766` unless named (D3160) |

## How it works

- **Hellos** (D3161, D3165). Both ends send the preamble at once; the dialler sends its hello with it. The listener
  reads the dialler's hello, finds the document by the id made from the creating step's dot it names
  (`Documents::connect`, which starts its document host if none runs, as after a panic), and answers with its own
  hello, or closes "not here". Each end closes
  "self" on its own program run id, and "step format" when the other does not read step format 1. The preamble and
  the hello must come within 5 s ("limit"), in a frame of at most 4 KiB; pings before it are passed over, as the
  listener pings while it waits for the dialler's hello; any other first frame is "malformed"; another major version
  is closed without a frame, as the other may not read this version's.
- **Have and catch-up** (D3162). After the hellos each end attaches to its document host, which answers with its have
  (its first) and does not subscribe it yet, and sends that have. On the other's first have, the document host keeps
  it beside its own: the two first haves of the connection, for the meeting decision (#1063). Then one part of
  catch-up per have: the steps the other's version vector lacks, from `Store::missing_from`, in the order stored, at
  most 64 KiB or 200 steps, or one larger step alone. The receiver takes a frame in and answers with its have, which
  asks for the next part. When the rest fits one part, the document host returns it and subscribes the connection to
  live steps in the same request, so that nothing is missed or sent twice; the connection sends it and then caught up
  at once.
- **Live** (D3162). Every step the document host delivers, from no connection (standing in for typing, below) or from
  a connection, goes to every connection subscribed but the one it came from, sealed as the store keeps it: the
  frame's bytes when it alone was delivered, else each read from the store, as steps that waited in the causal buffer
  came in other frames. A step that delivers nothing, as one here already, goes nowhere, so passing on ends in a ring.
- **Asking anew.** A have that comes after this end said caught up asks anew: the connection pulls every part at once,
  as the other sends no more haves after caught up; duplicates of live steps are harmless (the kernel ignores a step
  it has). The receiver sends its have after each steps frame that came before the other's caught up, so one such have
  usually comes just after the last part, and with no typing between, it lacks nothing.
- **Taking steps in** (D3162). The document host takes a frame of steps in one step per turn of its loop, windows
  served first between steps, and answers the frame with its have once all are in. A step that does not unseal closes
  the connection "malformed"; one with more than 1,024 parents "limit" (D3163); the rest of that frame is dropped.
- **Quiet and pings** (D3164) are the connection's own, on tokio's monotonic clock, and never wait for the document
  host: the incoming half reads on a deadline 3 s after the last byte, reading bytes already waiting first, so that an
  end that was busy is not quiet; the outgoing half writes each piece within 3 s and pings after 1 s without sending.
  Reading and writing run in one task as two futures, the writer fed by a bounded queue, so that a peer that does not
  read cannot stop this end from reading.
- **Falling behind** (D3081). The document host sends a connection its events without waiting; a connection whose
  channel (64) is full has fallen behind and is dropped, its channel closed; it ends, and its dialler connects again
  and catches up.
- **Diallers** (D3164). One per document and `--device` address, for every document in the data folder at the start
  (all are open while the program runs, D3091). It dials at once after a random wait of up to 0.25 s, then every 1 s a
  quarter either way, each attempt giving up after 1 s; after a connection, again within 0.25 s; 30 s after "limit",
  "malformed", "not here", "step format" or another version; never again after "self". At the program's stop the
  document hosts stop first, so that each connection closes saying "stopping", then the diallers are dropped.

## Assumptions

- **Steps made on a device** come with #1044's lock sessions. Until then, `ConnectionSender::receive`, kept from
  #1043, takes in a step from no connection, which is passed on to every connection subscribed: the headless tests type
  with it. #1044 passes the steps its sessions make on: `DocumentHost::to_connections(&sealed, None)` gives each
  connection's event, and the thin task sends them with `ConnectionChannels::send` (in `host/connections.rs`), as it
  does for steps from connections.
- **The hello names the creating step's dot** (D3161). `documents` still keys documents by a string; the id is made
  from the dot by `connection::document_id`, in the form the owner decided on 2026-12-19 (Taiga #1046), so that
  switching to #1046's `DocumentId` is a change in one place, for whichever branch merges second. A document whose
  folder is not named so (as the seed documents `greeting` and `empty`, and the tests of #1043) gets no dialler and
  cannot be reached; the harness seeds `greeting` under `0000000000000a7a-1`, its creating step's dot. The fixtures
  need dot-form names once #1046 is in; #1046 may rename them.
- **The lock version vector of a have is empty** in this build: the kernel's is private, and lock entries travel with
  #1060. It reads as lacking every lock entry, harmless while none travels.
- **"Twice" is not resolved**: two devices that each dial the other keep two connections for a document, and each step
  travels twice. The kernel ignores a step it has, so they converge; presence (#1061) would flicker when one closes.
  The harness gives `--device` only for devices started earlier, so each pair has one connection. Deferred.
- **Catch-up pages through all that is lacking**: `Store::missing_from` gives every step the other lacks, and each
  part takes its slice of it (after the steps sent since that have), so a long catch-up reads the lacking steps once
  per part. Enough for the cut; paging in the store is #1029's (the hand-over of #1058 listed it).
- **The causal buffer's share per connection** (D3163: 1,000 steps or 16 MiB, dropped and asked anew) needs the kernel
  to drop waiting steps by id (#1028); not built. An honest peer sends in the order stored, so its steps wait only
  for a parent coming over another connection.
- **A step delivered from the causal buffer** is passed on to every connection but the one whose step delivered it;
  the one that brought the waiting step may get it back, which it ignores.
- **"Connected" and "apart" are not decided** (#1063, Q1). The document host keeps each connection's first haves and
  whether the other said caught up; nothing reads them yet but tests.
- Steps of format 1 only: "step format" closes an end whose hello does not list 1, whatever the store holds.
- The listener routes by the document an untrusted hello names: a dot, turned into a document id of one form only. It takes any number of connections: a cap on them, and limits per peer, wait for peers that are known (M9,
  D3163); until the hello a frame is at most 4 KiB. Logs name no document and no address of a document, only how a connection ended.
- New dependency: `postcard` 1 in `claudia-server`, the version `claudia-core` already locks (no new crate in
  `Cargo.lock`), as D3160 decided the frames are postcard. `tokio` gains `io-util` and `time`, and `test-util` for the
  tests' paused clock.

## Where it differs from the design skeleton

- `PeerEvent` is `ConnectionEvent`: "peer" names no type (the owner's rule); it pairs with `WindowEvent`.
- `ConnectionRequest::Attach` answers with the key and the have and makes the channel itself; `CatchUp` carries how
  many steps of what the have lacks were sent since it (`sent`), so that asking anew pulls every part without a have
  between; `CatchUpPart` is `Steps` and `LastSteps` (subscribed), and #1060's lock entries and acknowledgements go
  between the last steps and caught up. `Receive(SealedStep)` from no connection stays from #1043 (above).
- No `PresenceRequest` channel: presence is #1061's.

## Tests

- `connection::wire` pins the bytes of every kind built and checks the limits, the preamble, kinds not built yet and
  unknown kinds, frames that come byte by byte and frames that are malformed.
- `connection::link`, on streams in memory with tokio's paused clock: a ping after 1 s and not before; quiet after 3 s
  without a byte; a frame that comes a byte every 2.999 s keeps its connection; bytes that waited are not quiet; a read
  cancelled in a `select!` keeps what came and its deadline; writing without progress is quiet.
- `connection::exchange`, against a scripted other end in memory: the listener's hello and have; catch-up of exactly
  what is lacking, then caught up (must not break: E18.9); one part per have; haves after steps until the other's
  caught up; live steps and asking anew; "not here", "step format", "self", "malformed", a second hello, a closing,
  another major version, the hello's 5 s; kinds not built yet passed over.
- `host::document_host::connections`: attach, catch-up parts by count and bytes, subscribing with the last part,
  passing on to every other subscribed connection, stored first (must not break: E18.9), a step that waited passed on
  as stored, refusals, first haves, caught up, detach.
- `tests/syncing_steps.rs`, devices in one process over sockets on 127.0.0.1 (`tests/devices`): two devices that each
  wrote offline (250 steps on one) converge; a chain of three passes a step on both ways (must not break: E18.9);
  three that dial each other converge; one disconnected while the others type, which also wrote apart, catches up and
  gives them its steps; one stopped and started again catches up; a scripted end over a real socket gets exactly what
  it lacks (must not break: E18.9); "not here".
- `tests/program.rs`: a program dials its `--device` and answers a device that connects; `tests/claudia.rs`: the
  devices' log line comes after the browser's.
- The device harness (`tests/e2e/devices/test_syncing_steps.py`), real programs: two and three devices that lack a
  seed document's steps get them; one gets them through another after the first stopped; a device stopped, or killed,
  and started again is connected again. The new seed document `empty` is a document's file with no step.

## Mutation testing

`cargo mutants --in-diff` against `origin/main`, as CI runs it: 232 mutants, 161 caught, 48 unviable, 10 timed out
(a hang is the tests noticing, as CI counts it) and 13 missed. Each missed one got a test, or code that does not make
it, or an exclusion with its reason in `.cargo/mutants.toml`; those 13 and every mutant of `Exchange::catch_up`, which
changed, then ran again: 20 caught, none missed.

- *Tested:* `ConnectionSender::is_closed`; the limits pinned to D3163's numbers; `ConnectionChannels::detach` (a
  connection that falls behind, or closes, is dropped and its channel closed).
- *Code that makes no mutant:* the connection no longer keeps whether a first have came, as the document host keeps
  only the first; the read size is a literal, as any size reads every frame.
- *Excluded, with reasons:* `closed_now` and `Exchange`'s `Drop` (the document host drops a connection whose channel
  closed at the next step it would send it); handing the first have and caught up to the document host, which nothing
  reads until #1063; the random part of the dialler's waits.

## Not built here

- "Twice" (D3161), the causal buffer's share per connection (D3163, #1028), paging of `missing_from` (#1029), the lock
  version vector in the have and lock entries, acknowledgements (#1060), presence and previews (#1061), what
  "connected" means and the meeting decision (#1063), a first replica (#1062), documents created while the program
  runs getting diallers (#1046), and limits where a step is made (D3163, #1028).
