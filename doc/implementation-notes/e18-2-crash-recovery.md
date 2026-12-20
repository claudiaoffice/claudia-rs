# E18.2 · Crash recovery: a saved session is released on opening

Task #1045 of the first P2P cut, after D3074 (opening ids, recovery across openings), #1088's rules for the list of
openings not closed cleanly, and the design skeleton's §2.7. Before, nothing called `Replica::recover`. A device
stopped or killed in a lock session came back without what was typed: the text was only in the saved session. The
crashed opening's claim then refused the author's next edit as `locked`, with no claimant to name (#1055's
reproduction). Now every document host recovers as it opens, before anything is served. It proposes D3095, undecided
until the owner agrees its text.

| Item | Where | What it is |
| --- | --- | --- |
| `DocumentHost::open(folder, settings, now, open_store) -> (DocumentHost, HostOutput)` | `host/document_host.rs` | Opening takes the settings and the time, and returns what recovering made |
| `DocumentHost::recover` | `host/document_host/recovery.rs` | Private: the core's first command, ended by `finish` (D3094) |
| `DocumentHost::with_settings` | — | Gone: the settings come with `open` |
| `HostOpening::open(…, now)` | `documents/creating.rs` | Takes the time, read in the blocking thread that opens; creating uses its own time |
| `serve` | `host/mod.rs` | Sends what recovering made, then loops while the store has not failed |
| `HarnessWindow.talk(…, keep_open)` | `tests/e2e/devices/claudia_windows.py` | Leaves the socket open, as a window still open when its device is killed |

## How it works

- **Where** (D3095). `open` lists the opening (D3090), opens the store and the replica, sets the lock times, builds
  the host, and calls `recover(now)` last. The list's openings other than this one go to `Replica::recover`. The
  kernel ends the saved session as a step of this opening and releases every claim of those openings. Nothing outside
  the core can come first: there is no host to attach to before `open` returns.
- **`Ok`**: the step and the releases go into `HostOutput::made`, and the steps to the connections through `finish`.
  No connection is attached yet, so the step reaches the other devices in catch-up, as every stored step does. Then
  `remove_openings` takes the recovered openings off the list, in one write. When that write fails, they stay listed.
  The next opening recovers them again and makes nothing twice: the kernel finds a result made before by its id.
- **The store failed**: `write_failed` is set. `serve` checks it before serving anything and closes the document
  (D3093). `close` leaves this opening on the list, as no failed opening closes cleanly. So the next opening recovers
  both: the crashed one and the one that failed while recovering.
- **The saved session is refused** (`Unseal`, `NotFound`, `Limit`): logged with the error, which holds formats and
  ids but no content or path. The document opens; the session stays saved; the crashed openings stay listed. The
  kernel stops before releasing their claims, so the author's typing in the words they held is refused.
- **Two crashes in a row**: covered by the list. An opening is listed before it opens its store, and comes off only at
  a clean close or a recovery that returned `Ok`. A crash at any point in between leaves it there for the next one.

## Tests

- `lock_sessions/recovery.rs` (over `JsonLinesStore`). The must-not-break test: Ana is killed in a session and started
  again. The result and its release are made, and Ben takes them in. Her window is shown the result, and her next
  letter in the same words is made. Also: a clean close recovers nothing. A saved session of an older format stays
  saved, and the document opens.
- `lock_sessions/recovery_failing.rs`, over a store in memory that every opening opens again. The second opening's
  release fails, so its close says the store failed and leaves it listed. The third opening makes the result once, releases the claim, and takes both
  openings off the list.
- `host/tests.rs`: through `serve`, a store whose lock entries fail while recovering ends the document host as
  `StoreFailed`; a window's request sent before it opened gets no answer, and both openings stay listed.
- `tests/e2e/devices/test_crash_recovery.py`, on real programs. Ana creates a document and types "Hello world"; Ben
  catches it up. Ana types " red" with her window left open, and is killed and started again. Both devices then
  show "Hello red world", and her next letter after "red" is made, not refused.

## Assumptions

- Recovering runs with the program's settings (the longest time a claim lasts, D3028), so `open` takes them. Before,
  `documents` set them right after opening.
- The time of recovery is read in the blocking thread that opens the document, just before recovering. A created
  document has nothing to recover and uses its creating time.
- The end-to-end test compares the devices' texts, not all of main (`agree`). Until lock entries travel (#1060), the
  devices' lock entries differ: Ana's replica holds her crashed claim and its release, and Ben's holds neither. Both
  show the same text, but the fingerprint lists main's steps that a claim touched, released or not: on Ana's device
  it lists the recovered step, which counts as made after the release; on Ben's it lists nothing. The test gives Ana
  a long idle time and checks that Ben still shows the text without " red" before the kill, so the session is live
  when she is killed. "The lock released on both devices" goes to #1060; here it is shown on Ana's device, which
  takes the next letter in those words.

## Not done here, and who does it

- **A refused saved session is overwritten by the next lock session, and blocks the releases** of every crashed
  opening's claims, as the kernel stops before them (#1187). The store keeps one saved session, and beginning a
  session saves over it. Fable's verdict: refuse to begin sessions while a refused one is saved, which needs a
  refusal protocol 4 lacks. Telling the person about the session is #1102's part.
- **The releases do not reach the other devices** until lock entries travel (#1060). After a failed recovery, the
  releases made before the failure go out with `lock_entries()`, as #1088 says; #1060 builds that.
- `begin_unclaimed_session` gains no caller here: recovery ends a saved session and begins none.
