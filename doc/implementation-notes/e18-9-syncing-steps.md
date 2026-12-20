# E18.9 · Syncing steps between devices

Task #1059 of the first P2P cut, after the wire decisions D3160–D3164 (agreed by the owner on 2026-12-18), D3050, the
architecture note `doc/notes/p2p-cut-architecture.md` ("Inside the program", "Tests") and the design skeleton
`doc/notes/p2p-cut-design-skeleton.md` (§2.2, §2.6, §3.4–§3.7, §4, and the owner's answers to Q1, Q3 and Q9). It builds,
in `claudia-server`, the module `connection` and the document host's side of it: on connecting, each end sends what the
other lacks, worked out from the version vectors in the have message; after that every step delivered goes out live,
also one received from another device (P2P design, decision 7); a step is stored before it is passed on (D3050), and the
kernel's causal buffer orders steps that arrive early. It is built and tested headless first, devices in one process
over real sockets, then between real programs in the device harness. It proposes D3165, undecided until the owner
agrees.

| Item | Where | What it is |
| --- | --- | --- |
| `wire` | `connection::wire` | The bytes (D3160, D3165): `PREAMBLE`, `encode`, `FrameReader` (bytes in as they come, frames out), `Message`, `Received`, `Hello`, `Kind`, `ClosingReason`, the limits |
| `Incoming`, `write_queued` | `connection::link` | The two halves of a connection's bytes: frames read, quiet after 3 s without a byte; queued bytes written, a ping after 1 s without sending, quiet when writing makes no progress for 3 s (D3164) |
| `run`, `Side` | `connection::exchange` | One connection: preamble and hellos within 5 s, then the have message, catch-up one part per have message, caught up, live steps |
| `Connections` | `connection::dialling` | The listener and one dialler per document and `--device` address; dropping it closes every connection |
| `KeptConnections`, `KeptCounts` | `connection::kept` | One connection kept per document and other program run; the other of two closes "twice" (D3161) |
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
- **Have message and catch-up** (D3162). After the hellos each end attaches to its document host, which answers with its
  have message (its first) and does not subscribe it yet, and sends that have message. On the other's first have
  message, the document host keeps it beside its own: the two first have messages of the connection, for the meeting
  decision (#1063). Then one part of catch-up per have message: the steps the other's version vector lacks, from
  `Store::missing_from`, in the order stored, at most 64 KiB or 200 steps, or one larger step alone. The receiver takes
  a frame in and answers with its have message, which asks for the next part. When the rest fits one part, the document
  host returns it and subscribes the connection to live steps in the same request, so that nothing is missed or sent
  twice; the connection sends it and then caught up at once.
- **Live** (D3162). Every step the document host delivers, from no connection (standing in for typing, below) or from
  a connection, goes to every connection subscribed but the one it came from, sealed as the store keeps it: the
  frame's bytes when it alone was delivered, else each read from the store, as steps that waited in the causal buffer
  came in other frames. A step that delivers nothing, as one here already, goes nowhere, so passing on ends in a ring.
- **Asking anew.** A have message that comes after this end said caught up asks anew: the connection pulls every part at
  once, as the other sends no more have messages after caught up; duplicates of live steps are harmless (the kernel
  ignores a step it has). The receiver sends its have message after each steps frame that came before the other's caught
  up, so one such have message usually comes just after the last part, and with no typing between, it lacks nothing.
- **Taking steps in** (D3162). The document host takes a frame of steps in one step per turn of its loop, windows served
  first between steps, and answers the frame with its have message once all are in. A step that does not unseal closes
  the connection "malformed"; one with more than 1,024 parents "limit" (D3163); the rest of that frame is dropped.
- **Quiet and pings** (D3164) are the connection's own, on tokio's monotonic clock, and never wait for the document
  host: the incoming half reads on a deadline 3 s after the last byte, reading bytes already waiting first, so that an
  end that was busy is not quiet; the outgoing half writes each piece within 3 s and pings after 1 s without sending.
  Reading and writing run in one task as two futures, the writer fed by a bounded queue, so that a peer that does not
  read cannot stop this end from reading.
- **Falling behind** (D3081). The document host sends a connection its events without waiting; a connection whose
  channel (64) is full has fallen behind and is dropped, its channel closed; it ends, and its dialler connects again
  and catches up.
- **A connection that ends** tells its document host (`Closed`, from its `Drop`, without waiting). When the
  connections' channel is full that is lost, so the thin task also forgets every connection whose channel of events
  is closed each time another attaches: one that ended before caught up, which no step is sent to, leaves no entry.
- **Twice** (D3161, D3164). After the hellos a connection is kept in a registry the listener and the diallers share,
  one per document and other program run (`KeptConnections`). Of two, if the same end dialled both, the newer is kept;
  otherwise the one dialled by the end with the smaller program run id, its 8 bytes compared as the number. Both ends
  apply the same rule, so they keep the same one; the other closes "twice", at once or, when it was kept before,
  as soon as it is replaced. A dialler whose connection closed "twice" dials again only once a kept connection ended,
  and then at once.
- **Diallers** (D3164). One per document and `--device` address, for every document opened in the run: those in the
  data folder at the start (all are open while the program runs, D3091), and each one created later (#1132).
  `Documents::opened` tells each document once, when its first document host starts, under the lock that starts it,
  so none is missed or told twice; `Connections` starts that document's diallers as it is told. A document host
  started again after a panic is not told again, so its diallers, which never stopped, stay the only ones. It dials at once after a random wait of up to 0.25 s, then every 1 s a
  quarter either way, each attempt giving up after 1 s; after a connection, again within 0.25 s; 30 s after "limit",
  "malformed", "not here", "step format" or another version; never again after "self". At the program's stop the
  document hosts stop first, so that each connection closes saying "stopping", then the diallers are dropped.

## Assumptions

- **Steps made on a device** come from #1044's lock sessions. The core routes what it made in each command's
  finishing step (D3094, `e18-2-host-output.md`): `DocumentHost::made_to_connections` reads each step made back from
  the store, sealed as stored, for every connection subscribed, and the task sends them as it does steps passed on.
  What closing made comes in `HostClosed::output` and goes out without waiting (`send_last`), as the channels close
  next. Lock entries made reach no connection (#1060). The headless tests across devices still type with
  `ConnectionSender::receive`, kept from #1043, a step from no connection: no window types in them yet (#1042, #1053).
- **The hello names the creating step's dot** (D3161). `documents` keys documents by the string of #1046's
  `DocumentId`, made from the dot (`DocumentId::of_creating_step`), and a dialler's document is the dot its folder's
  name parses to; a folder named otherwise gets no dialler and cannot be reached.
- **The lock version vector of a have message is empty** in this build: the kernel's is private, and lock entries travel
  with #1060. It reads as lacking every lock entry, harmless while none travels.
- **Catch-up pages through all that is lacking**: `Store::missing_from` gives every step the other lacks, and each part
  takes its slice of it (after the steps sent since that have message), so a long catch-up reads the lacking steps once
  per part. Enough for the cut; paging in the store is #1029's (the hand-over of #1058 listed it).
- **The causal buffer's share per connection** (D3163: 1,000 steps or 16 MiB, dropped when the share is full or the
  connection closes, and the have message sent again) needs the kernel to drop waiting steps by id (#1028); built
  there (`e18-1-peer-limits.md`).
  An honest peer sends in the order stored, so its steps wait only for a parent coming over another connection.
- **A step delivered from the causal buffer** is passed on to every connection but the one whose step delivered it;
  the one that brought the waiting step may get it back, which it ignores. Knowing which connection brought which
  waiting step is #1028's too, which fixed it.
- **"Connected" and "apart" are not decided** (#1063, Q1). The document host keeps each connection's first have messages
  and whether the other said caught up; nothing reads them yet but tests.
- Steps of format 1 only: "step format" closes an end whose hello does not list 1, whatever the store holds.
- The listener routes by the document an untrusted hello names: a dot, turned into a document id of one form only. It
  takes any number of connections: a cap on them, and limits per peer, wait for peers that are known (M9, D3163); until
  the hello a frame is at most 4 KiB. Logs name no document's file or title: a kept connection's line names the
  document by its id and the other end by its address and program run id (asked for the VM tests, #1133), and how a
  connection ended.
- New dependency: `postcard` 1 in `claudia-server`, the version `claudia-core` already locks (no new crate in
  `Cargo.lock`), as D3160 decided the frames are postcard. `tokio` gains `io-util` and `time`, and `test-util` for the
  tests' paused clock; `proptest` for the decoder's property tests, the version the kernel locks.
- **The decoder is not fuzzed** (D3160 asks it): the repository has no fuzzer. Property tests stand in
  (`connection::wire::random_bytes`): random bytes in random pieces never panic the reader, any kind and body in a frame
  is read or refused, a length over the limit is refused before the frame comes, frames come back as they went in.

## Where it differs from the design skeleton

- `PeerEvent` is `ConnectionEvent`: "peer" names no type (the owner's rule); it pairs with `WindowEvent`.
- `ConnectionRequest::Attach` answers with the key and the have message and makes the channel itself; `CatchUp` carries
  how many steps of what the have message lacks were sent since it (`sent`), so that asking anew pulls every part
  without a have message between; `CatchUpPart` is `Steps` and `LastSteps` (subscribed), and #1060's lock entries and
  acknowledgements go between the last steps and caught up. `Receive(SealedStep)` from no connection stays from #1043
  (above).
- No `PresenceRequest` channel: presence is #1061's.

## Tests

- `connection::wire` pins the bytes of every kind built and checks the limits, the preamble, kinds not built yet and
  unknown kinds, frames that come byte by byte and frames that are malformed; `random_bytes`, its property tests.
- `connection::kept`: the rule of D3161 both ways; a connection that loses is refused, one that wins tells the one it
  replaces; other documents and program runs side by side; a dialler's wait for a kept connection to end.
- `connection::link`, on streams in memory with tokio's paused clock: a ping after 1 s and not before; quiet after 3 s
  without a byte; a frame that comes a byte every 2.999 s keeps its connection; bytes that waited are not quiet; a read
  cancelled in a `select!` keeps what came and its deadline; writing without progress is quiet.
- `connection::exchange`, against a scripted other end in memory: the listener's hello and have message; catch-up of
  exactly what is lacking, then caught up (must not break: E18.9); one part per have message; have messages after steps
  until the other's caught up; live steps and asking anew; "not here", "step format", "self", "malformed", a second
  hello, a closing, another major version, the hello's 5 s; kinds not built yet passed over; pings before the hello;
  "twice", both when a connection loses and when it is replaced; a connection that ends tells its document host; nothing
  kept for a document not here.
- `host::connections`: a connection that falls behind, closes, or closed unsaid before caught up leaves no entry.
- `host::document_host::connections`: attach, catch-up parts by count and bytes, subscribing with the last part,
  passing on to every other subscribed connection, stored first (must not break: E18.9), a step that waited passed on
  as stored, refusals, first have messages, caught up, detach.
- `tests/syncing_steps.rs`, devices in one process over sockets on 127.0.0.1 (`tests/devices`): two devices that each
  wrote offline (250 steps on one) converge; a chain of three passes a step on both ways (must not break: E18.9);
  three that dial each other converge; one disconnected while the others type, which also wrote apart, catches up and
  gives them its steps; one stopped and started again catches up; two that dial each other keep one connection and
  converge; a scripted end over a real socket gets exactly what it lacks (must not break: E18.9); "not here". They run
  under nextest and under plain `cargo test`.
- `tests/program.rs`: a program dials its `--device` and answers a device that connects; `tests/claudia.rs`: the
  devices' log line comes after the browser's, and two programs on one document each log
  `connected to another device` with the document and the other end's address, once their connection is kept.
- The device harness (`tests/e2e/devices/test_syncing_steps.py`), real programs: two and three devices that lack a
  seed document's steps get them; one gets them through another after the first stopped; a device stopped, or killed,
  and started again is connected again. The new seed document `empty` is a document's file with no step.

## Mutation testing

`cargo mutants --in-diff` against `origin/main`, the whole diff, as CI runs it: 263 mutants, 189 caught, 61 unviable,
9 timed out (a hang is the tests noticing, as CI counts it) and 4 missed, all in `connection::kept`. Three, in
`KeptConnections::one_ended`, are caught by a test that the wait lasts while the kept connection lives; the fourth is
excluded with its reason; run again, all of `one_ended` and `new_one_kept` are caught. An earlier run on the branch
had missed 13, each since caught by a test, made impossible by the code, or excluded with its reason.

- *Tested:* `ConnectionSender::is_closed`; the limits pinned to D3163's numbers; `ConnectionChannels::detach` and the
  forgetting of closed connections; a connection that ends tells its document host (`closed_now`, `Exchange`'s
  `Drop`); a dialler waits while a kept connection lives.
- *Code that makes no mutant:* the connection no longer keeps whether a first have message came, as the document host
  keeps only the first; the read size is a literal, as any size reads every frame.
- *Excluded, with reasons in `.cargo/mutants.toml`:* handing the first have message and caught up to the document
  host, which nothing reads until #1063; the random part of the dialler's waits; `<=` for `<` in `new_one_kept`, which
  differs only for two equal program run ids, an end that reached itself, closed "self" before.

## Bugs found

- Size 2, from this work, fixed: a dialler whose hello took more than a second was closed "malformed", as the
  listener pings while it waits for that hello (D3164); found by the code review. Pings before the hello are passed
  over (D3165).
- Size 2, from this work, fixed: a connection that ended before caught up while the connections' channel was full
  left its entry and channel in the document host for good; found by the coordinator's review. Closed channels are
  forgotten as each connection attaches.
- Size 3, from this work, fixed: the headless device tests shared their folders between tests of one process, so plain
  `cargo test` failed where nextest passed; found by the coordinator's review.
- Size 3, from this work, fixed: the tests' wait for a device to have steps used one window, which a catch-up of 250
  steps leaves behind and detaches (D3081, as it should); the wait attaches again.

- Size 3, from this work, fixed: on Windows CI a test's scripted other end sent nothing while it read 200 live steps,
  which the device stored more slowly than 3 s, so the device closed the connection "quiet", as D3164 says; the
  scripted end now pings while it waits, as a real one does.
- Size 2, from this work, fixed: the document host served request after request without yielding, so a burst of more
  than 64 steps delivered in a row filled a subscribed connection's channel before its task ran, and the connection
  was dropped as fallen behind (D3081), to reconnect and catch up; found when Windows CI made a test type from a task
  of its own. The document host now yields after each request or step it serves.

## What could not be run

- No fuzzer: the repository has none, so the decoder has property tests instead (a draft Taiga task in the final
  report of #1059 asks for one).
- Devices on two machines (Taiga #1106): every test runs on 127.0.0.1.
- Typing in a lock session reaching another device end to end: the unit tests in `host/tests.rs` show a session's
  result, and closing's, reaching a connection; the tests across devices type with steps from no connection.
- The device harness ran on Linux only, and without its browser tests (no web build here); CI runs it on Linux,
  Windows and macOS. Mutation testing ran on Linux only, as CI's does.

## Not built here

- The causal buffer's share per connection, and which connection brought which waiting step, so that a step that
  waited does not go back to the connection that brought it (D3163, #1028, which D3163 says is built with #1059);
  paging of `missing_from` (#1029); the lock version vector in the have message and lock entries, acknowledgements
  (#1060); presence and previews (#1061); what "connected" means and the meeting decision (#1063); a first replica
  (#1062); limits where a step is made (D3163,
  #1028); a cap on connections to the listener (M9).
