# E18.9 · A first replica from another device

Task #1062 of the first P2P cut, step 4 of `doc/notes/p2p-cut-plan.md`, after the design skeleton's §2.8 and the owner's
answer to its Q6 (2026-12-18): a window's hello for a document this device does not have starts a first replica (D3190).
Device B opens a document it does not have by its id; the diallers to the `--device` addresses get it from device A:
the whole history, the creating step first, stored, and from then on B syncs like any peer. It builds on #1059 (syncing
steps) and #1132 (diallers for documents opened while the program runs). It proposes D3191, undecided until the owner
agrees. Invitations, people and keys are not part of this (M9's later work).

| Item | Where | What it is |
| --- | --- | --- |
| `Documents::open_first_replica` | `documents::first_replica` | Opens a document that is here, or starts a first replica of one that is not |
| `Documents::with_first_replicas` | `documents::first_replica` | Lets a window's hello for a document not here start a first replica, its welcome waiting up to the time given; the program sets it when the command line names a `--device` |
| `HostOpening::FirstReplica` | `documents::creating` | Makes the folder and opens the document empty, once its creating step came |
| `serve_first_replica` | `host::first_replica` | The document host of a first replica: awaiting, then served as any document host |
| `Awaiting`, `WaitingWindows`, `FIRST_REPLICA_WITHIN` | `host::first_replica` | The document host before the document came, the windows that wait (10 s each) |
| `AttachedConnections`, `DocumentHost::take_over_connections` | `host::document_host::connections` | The connections' bookkeeping (keys, first have messages, subscribed, caught up), which the awaiting first replica keeps as the document host does and hands over whole |
| `ConnectionChannels::adopt` | `host::connections` | The same, for the thin task's channel of events |

## How it works

- **Starting it** (D3190). `Documents::windows_channel` starts a document host as `Existing` when the data folder
  holds the document, else as `FirstReplica` when it was asked to (a window, in a program with `--device`, or
  `open_first_replica`), else refuses with `NoSuchDocument`. Every document host starts through `Documents::start`,
  which tells `Connections` the document is open on its first start in the run (#1132): the diallers follow. A
  connection a listener takes for a document not here still closes "not here"; one for a first replica that is
  awaiting reaches it.
- **Awaiting** (`host::first_replica`). The document host has no folder, store or replica. It answers each connection
  as a replica that holds nothing: its attach with a key and the empty have message, its catch-up with an empty last
  part (which subscribes it), and it keeps each one's first have message, whether it said caught up, its outbox for
  presence, and up to 64 presences and previews that came (D3162 sends them before the steps). A step from no
  connection is passed over; the debug route gets no fingerprint. Windows wait.
- **The creating step first** (D3110, #1046's note). The first frame of steps from a connection must begin with the
  document's own creating step: its dot is the id dialled for, and it starts main with no parents. Anything else is
  refused as malformed, which closes that connection; nothing is taken in, nothing is made.
- **The document comes.** With that frame, `HostOpening::FirstReplica` makes the folder (`DataFolder::create_document`)
  and opens the document as any document opens (D3090): the opening is listed, the store made, the replica opened
  empty. A failure removes the folder again, as a failed create does (`in_a_new_folder`, shared with #1046), and the
  document stays refused until the program restarts (D3093). Then `Awaiting::hand_over` gives the new document host
  the awaiting one's `AttachedConnections` whole (`take_over_connections`): every connection keeps its key and how it
  stood, this end's first have message was the empty one, as the replica's is, and keys go on after every key given
  while awaiting, so that a late `Closed` of a connection closed meanwhile detaches nothing else. A connection that
  said caught up while awaiting is taken over as not caught up and told again (`ConnectionRequest::CaughtUpReceived`),
  so that the device acknowledges, is connected and counts the document met, as #1063's offline and back needs. It gives the thin
  task each connection's channel (`ConnectionChannels::adopt`), subscribes their outboxes, hands in the presences
  kept, and passes the frame on to be taken in step by step as any other. From here on it is an ordinary document host.
- **Welcoming the windows.** A first replica's windows wait (`HostTask::waiting`) until the document has come, a
  connection has said caught up, and no frame of steps waits to be taken in; then each waiting attach is served in the
  order they came, and later windows attach at once. A window that waited 10 s is refused with `NoSuchDocument`, which
  the window turns into `not_found`, the document host going on.
- **The chain of three.** C dials only B, which got the document from A. If C's connection to B meets while B is
  still awaiting, B tells C it has nothing and is caught up; once B's document comes, C is subscribed, so every step B
  takes in goes on to C as live steps, the creating step first, and C's document comes with it.

## Assumptions

- **The time limit is 10 s** per window (D3191): ten one-second dial attempts (D3164) and a whole catch-up of a
  cut-sized document. Tests set their own with `with_first_replicas`.
- **A first replica's document host stays open until the program stops** (D3091), also when nothing comes: a typo
  costs one dial per device every 30 s, and nothing on the disk (D3191).
- **A caught up said by a device that had nothing counts**: a window of a third device may be welcomed with the first
  frame of live steps only, and gets the rest as events.
- **Crash between the folder and the creating step.** Opening makes the file before the creating step is stored. A
  crash in between leaves a folder with an empty file: at the next start it opens as a document with no step, and its
  diallers fill it from the other devices. D3112's check passes it, as none of its openings is the id's.
- **Lock entries** (#1060). They come after the steps of catch-up, so the document has come by then, and the opened
  document host takes them in like any. Lock entries sent before any step are answered with the empty have and not
  taken in, so the other end offers them again; a lock catch-up asked of an awaiting first replica is empty, and an
  acknowledgement that comes before the document is passed over (the other end acknowledges again).
- **The floor** (#1029) is not tested here: #1060 passes over a floor that comes, as no device prunes in this version
  (Q9), so there is no floor to take in yet.

## Where it differs from the design skeleton

- `Documents::open(id, OpenFor::FirstReplica)` is `Documents::open_first_replica(id)`: no other `OpenFor` reading is
  called from outside `documents`.
- The skeleton's §2.8 makes the folder "when the creating step arrives"; here it is made when the first frame that
  begins with it is taken, just before the step is stored.

## Tests

- `tests/syncing_steps/first_replica.rs`, headless over real sockets:
  - `must_not_break_a_document_made_on_one_device_gets_full_replicas_on_a_second_and_a_third_from_the_second`: A
    creates a document and writes 250 steps (two parts of catch-up); B's window opens it by id and is welcomed with
    all of it; with B's window closed, C, dialling only B, opens it as a first replica; two more steps typed on A reach both; all three mains
    are the same.
  - A window for an id no device sends is refused after its time, with nothing on the disk (paused clock).
  - A program that starts no first replicas refuses such a window at once.
  - `host::document_host::connections::tests`: connections taken over keep their keys and how they stood; no key given
    while awaiting is given again.
  - A peer that sends another document's creating step first is closed "malformed", and nothing is made.
- `host::first_replica::tests`, the document host driven over its channels: it holds nothing and makes nothing on the
  disk until the creating step comes, answers with the empty have and an empty last part, forgets a connection whose
  channel closed, then makes the folder, welcomes the waiting window, takes every connection over (subscribed, keys
  going on); a window is refused after its time (paused clock); another document's creating step is refused; a
  document that cannot be opened ends the document host with the reason; presences that came before the document
  are kept up to 64, from connections attached and not closed, and passed on once it came; a window waits for a
  caught up from a connection attached here.
- `cargo mutants` on the changed lines: 96 mutants, none missed after the presence and caught-up tests (46 unviable,
  11 caught by a timeout, as a window that should be welcomed waits for ever).
- Gate as root: three permission tests fail as they do on main (root ignores file permissions); `claudia-server`'s line
  coverage stays above its floor (98.07 %) with them failing.
