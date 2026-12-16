# E18.1 · Locks on every copy, pending steps, lock sessions

Task #1014, on top of #1009, #1010, #1011, #1015, #1016, #1013 and #1012 (`e18-1-ids-and-steps.md`,
`e18-1-text-sequence.md`, `e18-1-registers.md`, `e18-1-storage.md`, `e18-1-convergence.md`, `e18-1-branches.md`,
`e18-1-undo.md`). It brings P2P design decisions 22–26 into the kernel: claims and releases in a stream of their own
beside the history (D3032), pending steps decided alike by every replica, the refusal where a step is made, and lock
sessions (D3028), in `crates/claudia-core/src/replication/` and the stores.

| Item | What it is |
| --- | --- |
| `LockEntry`, `LockKind` | A claim of ids, or the release of a claim: id, author, time, parents, Lamport timestamp (P1) |
| `Replica::claim`, `release`, `receive_lock`, `claims`, `lock_entries` | Make, take in and read the lock stream |
| `Pending`, `BranchView::pending` | A step hidden until a release, or made after it (P4) |
| `Footprint::places`, `meets`, `DotRange::of`, `overlaps` | What a step changes at, and whether it touches held ids (P5) |
| `MakeError`, `UndoError::Held` | A step, claim or undo refused because someone else holds a part it touches (P6) |
| `Acknowledged`, `Replica::acknowledged`, `prune_locks`, `LockFloor` | Pruning the lock stream (P7) |
| `Store::append_lock`, `locks`, `prune_locks`, `lock_floor`, `save_session`, `session`, `clear_session`, `SealedLock` | What the stores keep of locks and sessions (P8) |
| `Session`, `Replica::begin_session`, `save_session`, `end_session`, `recover_session`, `RecoverError` | Lock sessions (P9) |
| `LockTimes`, `Replica::set_lock_times` | Idle and longest session times, and the pause that ends an undo unit (P10) |

## How it works

- **The lock stream** (`locks.rs`). Entries are delivered like steps: the next of their device, after the steps they
  follow, and a release after its claim; a duplicate, or an entry pruned already, is ignored; a release whose claim
  was pruned is counted and not kept. They take dots of a counter of their own, so a step's counters keep no gaps, and are stamped on the history's Lamport clock, which
  receiving one raises: a step made after a release is stamped after it. Each is stored before it is delivered or sent;
  one made here is delivered at once, never buffered, so one whose store failed was not made.
- **Which claim holds.** A claim covers the branch of its parents only. It loses to a claim of another claimant on that
  branch that holds an id it holds, stands before it by (Lamport, device), and was not released before it was made.
- **Pending steps** (`locks/pending.rs`). A step made on a branch is pending behind a claim covering it that did not lose,
  holds an id the step touches, is not of the step's claimant (author and device), and had not seen the step; and whose
  release is not here, or is stamped at or after the step. Without the release the step is hidden: not applied, no head,
  and it passes on nothing it had seen. With it, its sets stand one past the release's timestamp. A merge touches the
  steps it brings in as well, and only the merge is judged: it waits whole. Each branch view judges a step when it
  joins; when a claim or release arrives, the views whose judgement changes are made again from the history (linear,
  as for a crossing found late). Crossed removals are found over all steps, hidden ones included.
- **Refusal where made** (`replica/locking.rs`). `make`, `make_on`, `merge`, `undo`, `redo` and `claim` check the
  claims this replica knows on the branch: another claimant's, not lost, not released, made no longer ago than the
  longest session time before the step's own time. One held id refuses the whole step; a merge is checked with what it
  brings in, against claims on its target only. A lock session's result is not checked: its typing is never lost; it
  is pending wherever its claim lost.
- **Pruning.** A claim and its releases go when every member acknowledged the release, this replica has every step
  and lock entry any member acknowledged, the claim made no step pending, and it beats no claim kept (else that claim would hold again
  here and not elsewhere). The store keeps a floor (the lock version vector and the greatest timestamp), so a pruned
  entry is never taken in again, no id is used twice, and no step is stamped at or before a pruned release.
- **Lock sessions** (`session.rs`, `replica/sessions.rs`). `begin_session` claims a visible stretch, the character
  before it and the deleted characters among them, and keeps the locked text: kept characters by id with a removed mark, new characters without ids. The
  preview is what others see. `end_session` makes the result (one insert per chunk of new characters, after the kept
  character before it or the character before the stretch, and at most one delete) as one step on the claim's branch,
  then the release after it, then forgets the saved session. The session's undo works on the locked text, a word, a series of
  deletes or what was typed before a pause at a time; a keystroke clears its redo; `Session::undo` returning false is
  the host's cue to end the session and undo in the history (Taiga #1012). The saved session, saved by the host as the session
  goes, records the claim, the branch and, before the result is made, the result's id; `recover_session` ends it
  after a crash onto that branch, without making the result twice.
- **Switching branch** (agreed on Taiga #1014) is the host's: it ends the device's sessions (result on the branch
  left, then the release) before it changes the branch; switching back claims nothing. The harness releases every
  claim of a peer before it restores or switches.
- **Stores.** The plain-file store keeps `locks/` (one file per entry, numbered, with the gaps pruning leaves),
  `lock-floor` and `session`, all written atomically. A prune writes the floor first and deletes a claim before its
  release; a prune cut short leaves entries the floor counts already, which a replica opening takes in as before the
  prune, except a release whose claim is gone, which it counts and does not keep (its file stays).

## Proposals for the owner

No decision numbers were left (D3059 was the last reserved). Each choice that shapes an interface is written here as
a proposal, in decision style, to become a decision once the owner reserves numbers. All had a second opinion from
Fable.

**P1 · Claims and releases are entries of a stream of their own, on the history's clock.** A `LockEntry` has an id
from the lock stream's own counter on its device (D3024's one kind of id, another counter), author, time, parents
(the heads of its branch), a Lamport timestamp on the clock steps use, and a kind: a claim of ranges of ids, or the
release of a claim. Entries of a device are delivered in order, after the steps they follow; a release after its
claim. *Why:* the step counters must stay gapless; a release must follow the session's result; a pending step counts
after the release by timestamp, so both must be on one clock. *Fable:* agreed; asked for gapless delivery with a
lock version vector kept forever (done) and for each claim to be stored before it is sent (done).

**P2 · A claim covers the branch of its first parent; a branch not started yet takes no claim.** *Why:* agreed with
the owner that a claim cannot name its branch and covers one branch only; every head of a started branch is a step
of it, so all parents of an honest claim agree. On a branch not started yet nobody else can be, so `claim` returns
`MakeError::Unstarted`, and a session there claims nothing; its result starts the branch. *Fable:* agreed;
"covers every branch that holds its parents" was rejected for covering branches merged or restored later. A claim
on a started branch none of whose own steps is applied (all refused) would have main's heads as parents and cover
main, so `claim` refuses it with `Unstarted` too (found in review; Fable: check in `claim`, never refuse a release).

**P3 · Two claims at once: pairwise, the smaller (Lamport, device) wins, unless it was released before the other
was made; a claimant's own claims never beat each other.** *Why:* decision 24, made a function of the entries alone.
The claimant exemption keeps a lock handed over to a new session before the old release holding (Fable found it). A
claim that lost holds nothing; its claimant's typing is pending behind the winner.

**P4 · A pending step is decided from the steps and the lock stream alone, and the step format does not change.**
The rule is the one under "How it works". Whether the step had seen the claim is not checked: that would need a lock
version vector in every step and breaks with pruning. Instead a step stamped after the release is not pending once the
release is here; a step that knew the claim and ignored it is pending, as a dishonest one should be. A step made after
a release that has not reached some replica is hidden there until it does; nothing changes once it has. A pending
step's sets stand at the release's timestamp plus one (device as tie-break); its text keeps its own timestamp, as
text merges by ids (decision 25); behind several released claims, the latest release counts; hidden wins over made
after. A merge is judged as a whole by what it and the steps it brings in touch (Fable: judging brought-in steps by
their own timestamps diverges once a replica prunes). A hidden step is no head (Fable: else a removal made there "had
seen" it and crosses nothing). *Fable:* agreed after these fixes.

**P5 · What a step touches for locks: its footprint's writes, needs and removals, and new `places`: the id each insert
goes after and the ids each delete or revive names.** *Why:* D3030's "its writes meet held ids" at the grain of
characters, without changing what crossings and undo read. An insert at the very start of a text goes after no id;
only a claim of the thing whose text it is holds it.

**P6 · The kernel refuses where a step is made.** `make`, `make_on`, `merge` return `MakeError` (`Held`, `Unstarted`,
`NotHeld`, `Store`); `UndoError::Held`. The step's time, the author's clock, is "now" for expiry: a claim older than
the longest session time stops blocking here, and steps made then are pending everywhere until a release (decision
25.4). *Why:* every step goes through `make_after`, the seam #1012 and #1013 left; the domain cannot forget the check.

**P7 · Pruning takes each member's acknowledgement (its step and lock version vectors, taken at once) and prunes a
released claim only if every member has the release, this replica has every step and lock entry a member has (else a
claim it beats may still come, holding here and losing elsewhere: found in review), it made no step
pending and it beats no claim kept; the store keeps a floor.** *Fable:* found the three counter-examples these
conditions answer (a pruned winner reviving a loser; a pruned pair coming back; a step stamped at or before a pruned
release after reopening).

**P8 · The store keeps the lock stream and one saved session.** `append_lock`, `locks`, `prune_locks(ids, floor)`,
`lock_floor`, `save_session`, `session`, `clear_session`; entries, floor and saved session sealed in step format 1. One
saved session per store: a device has one session at a time.

**P9 · A session holds the character before its stretch and every character from there to its last, deleted ones
included; its result is made unchecked, once; its saved session records its claim, its branch and, before the result is
made, the result's id.** *Why:* typing at the start of the stretch goes after the character before it, so it must count
as inside (the spike's left border); a colleague who had not seen a delete inside the stretch may still type after the
deleted character (Fable found this). The cost: a colleague's delete of the border character is held too, and two
sessions side by side overlap on it; Fable's better option, a hold of the anchor alone that only inserts after it touch
and claims ignore when they overlap, is left for when the domain claims words (M3). The result is never refused: a lost,
expired or owner-released claim would lose typing. Recording the result's id first means ending again after a store
failure or a crash makes it once (Fable found the double result), and recording the branch keeps a session whose claim
was pruned off another branch. Found in review: the step with that id counts as the result only if its author and
payload are the result's (another step may take the id when making the result failed); a stretch past the end of the
text is cut to the text, so that it holds what the session keeps; and `recover_session` also releases every other
unreleased claim of its device, which no session ends any more (one handed over before a crash, or made before a saved
session that could not be kept). *Fable:* agreed; releasing at once in `begin_session` was rejected, as the store that
just failed would likely fail the release too.

**P10 · `LockTimes { idle, longest, pause }` on the replica, set by the host; defaults 5 s, 120 s and 2 s.** *Why:*
D3028 makes the times parameters; the pause that ends an undo unit inside a session is one more (Taiga #1012: "grouped
by word or pause"). Times are whole seconds, so a pause of one second would cut a word at each tick (Fable); finer
times would need milliseconds for keystrokes only. The defaults are a first guess for experiment.

**P11 · Of two releases of one claim, the one with the smaller (Lamport, device) counts.** Its claimant and an owner,
or two devices of its author, may end a claim at once; keeping the first to arrive made pending steps count at
different timestamps on different replicas (found in review). Pruning forgets every release of the claim; one that
comes after its claim was pruned is counted and not kept, as is the release a plain-file prune cut short leaves
without its claim. *Fable:* agreed; safe with pruning, as a replica holding only the later release judges more
pending and so prunes later.

## Assumptions

- **Words.** "Claim", "release", "lock stream", "lock session", "locked text", "saved session", "claimant" and "floor" are the kernel's (`doc/vocabulary.md`);
  the glossary has "lock", "preview" and "pending step". "Claimant" is the author and device that claimed (renamed from "holder", the glossary's word for where an object is, Taiga #1022).
- The radius (n words) is the domain's: the kernel takes ids. `Session::is_over` tells the host when idle or longest
  is reached; ending and handing over (a new claim, then the old release) is the host's.
- Presence is not modelled in the kernel; no claim, no block.
- A claim may hold any ids; nothing checks that they exist.
- Steps of the same author on another device count as someone else's: the claimant is author and device.
- A merge's own sets are restamped when it was pending; the steps it brings in keep their timestamps.
- Making a branch view again when a claim or release changes what is pending is linear in the branch, and is done only
  when an entry was delivered (a step alone never changes how an earlier step is judged; Fable checked); judging a step
  walks the claim's parents back to it (`History::has_seen`); the brought-in steps of a merge walk its past once when
  it is delivered. To measure with M2's cost guards.

## Left for later tasks

- **Joining from a pruned peer** (M2's sync): a newcomer that gets only the kept entries cannot deliver an entry of a
  device whose earlier entries were pruned; the peer must send its floor, which the newcomer takes after the entries.
  No interface for it yet; the harness prunes after the newcomer joined.
- Telling both people a step was pending (M9, mock-ups): `BranchView::pending` has the facts.
- An owner's release of a lock whose device is gone (M9 rights); the kernel takes any author's release now.
- Claims of the domain's parts (paragraph blocks, slides, styles; decision 23): M3+.
- Snapshots carrying the lock stream (none exist yet).

## Tests

- `tests/locks/main.rs`: the stream, ids and parents; waiting and duplicates; the clock; two claims at once in both
  orders; a claim after a release; a hand-over; no claim on a branch not started.
- `tests/locks/refusal.rs`: core.md's "Locks": my own program refuses a held part (insert after, delete, set, claim);
  outside it anyone edits; the owner may edit; one held part blocks a batch; an expired lock stops blocking; presence
  alone never blocks; a release frees; a claim covers one branch; an undo is held while someone else holds the part;
  a merge waits only for locks on its target.
- `tests/locks/pending.rs`: a crossing step is pending on every replica until the release, also where it arrived
  before the claim; a pending set counts after the release and wins over the claimant's; a step after the release, the
  claimant's own and those the claim had seen are not pending; a claim that lost makes nothing pending; a hidden step is
  no head and what follows shows with it; a newcomer and a replica opened again decide alike; a merge is pending whole.
- `tests/locks/pruning.rs`: pruned when every member acknowledged, never taken in again, ids and timestamps not reused
  after opening; kept until acknowledged and until every acknowledged step is here; kept for good when it made a step
  pending (a newcomer replays it alike); kept when it beats a claim kept.
- `tests/locks/sessions.rs`: typing and deleting leave only the result (the spike's case); old characters leave one
  delete; the session holds and releases after its result; undo by word and pause, redo cleared; Ctrl-Z with nothing
  left ends the session, which is one undo unit; idle and longest; recovery after a crash; a session on a branch not
  started; a result whose claim lost is pending, never lost; the deleted characters inside a stretch are held.
- `tests/storage.rs`: a session ended again after its store failed, or recovered after it, leaves its result once; a
  saved session that cannot be unsealed is named and kept; a claim whose store failed is not made later; a session whose
  saving failed leaves no claim once recovered; a result whose making failed is not confused with a step that took
  its id.
- From the review: a claim is kept until every lock entry a member acknowledged is here; a release whose claim a
  prune cut short removed is not kept; of two releases the smaller stamp counts everywhere; a claim on a branch whose
  steps were all refused is not made; a stretch past the end of the text holds what there is.
- `claudia-document-file/tests/plain_file_store.rs`: both stores keep lock entries, the floor and the saved session, also
  opened again.
- The convergence harness claims and releases (and releases before a restore or switch), passes lock entries in its
  syncs, has every replica prune at the end, and checks lock entries and pending steps on every branch of every
  replica and of each opened again. About one case in eight ends with pending steps on main. With the rebuild on a
  claim's arrival removed, the marked test fails on its first case; its regression file keeps that case.

## Mutants

`cargo mutants` on the sixteen changed source files of `claudia-core` (`lock.rs`, `locks.rs`, `pending.rs`,
`session.rs`, `branch.rs`, `branches.rs`, `footprint.rs`, `history.rs`, `primitive.rs`, `content.rs`, `replica.rs`,
`replica/locking.rs`, `replica/sessions.rs`, `version_vector.rs`, `storage/sealed.rs`, `storage/memory.rs`): 542
mutants, 395 caught, 128 unviable, 1 timeout (an endless rebuild, which counts as caught), 18 missed. Again after the
review fixes, on the six files they changed (`pending.rs`, `locks.rs`, `session.rs`, `sequence.rs`,
`replica/sessions.rs`, `replica/locking.rs`): 270 mutants, 217 caught, 44 unviable, 5 timeouts, 4 missed.

- Killed by tests added after the runs: a merge's check reading only the second step (`BranchView::numbers`); a lock
  entry replayed although the step it follows is not stored (`Locks::replay`); a refused step judged pending; a step
  stamped after the release judged pending (the test typed after a character the claim did not hold); claims on a
  branch other than main (`made_on`, both arms); an undo unit's pause boundary; removed characters apart joined into
  one range; a session holding characters before its border (`dots_between`); two claims pruned at once; the display
  of `RecoverError`.
- Removed from the code: `claim_had_seen`'s `parent == number` (`has_seen` answers it), a check that a claim does not
  beat itself (it never does: same claimant), and `Session::heads` (the saved session records the branch now).
- Equivalent: the three in `History::has_seen`'s pruning, as in `e18-1-branches.md`; `Locks::beats`'s `<` to `<=`
  (two entries with one stamp are of one device, and its entries never share a timestamp); `History::brought_in`'s
  `< 2` to `> 2`, which only spares the walk for a step whose parents are on one branch (the first step of a branch
  would get its whole past, which no claim on that branch can have seen).

Again after the review of the whole branch, on the four files its fixes changed (`locks.rs`, `replica/locking.rs`,
`replica/sessions.rs`, `session.rs`): 195 mutants, 151 caught, 40 unviable, 4 missed. Three were killed by tests added
after the run (a recovery that released another device's claim, both arms; a recovered result taken from another
author's step that took its id). The fourth is `Locks::beats`'s `<` to `<=`, equivalent as above.

CI's `mutants on the diff` on the whole stack found six more missed mutants. Four are killed by tests added since: the
messages of `MakeError` (`NotHeld`, `Unstarted`, `Held`), a saved session that cannot be read or forgotten for a reason
other than its absence (a folder in its place, both guards), and a merge of two branches at once into main that is
pending when either touches a held part (`History::brought_in`'s `<` to `>`, which would bring in nothing from a
three-way merge). The other two are equivalent and excluded in `.cargo/mutants.toml`: `Locks::beats`'s `<` to `<=`, as
above, and `BranchView::is_judged_otherwise` always true, which only rebuilds the view from the same steps.