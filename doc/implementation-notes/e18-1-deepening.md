# E18.1 · Deepening the replication modules

Tasks #1068, #1069 and #1070, after the merge fix #1067. They came from an architecture review of `claudia-core`
(2026-12-16) and the owner's grilling of it (Q1–Q20), with Fable's review of the before/after diagrams. Each is a pure
refactor: behaviour does not change, and no test under `crates/claudia-core/tests/` is edited. Each moves knowledge
that callers had to keep in step by hand into one module, behind an interface its own tests cross.

## #1068 · The footprint index

| Item | What it is |
| --- | --- |
| `FootprintIndex` (`footprint_index.rs`) | The footprint of every delivered step; the steps found by each thing they use or remove and each register they set; what each merge brings in |
| `using_removed`, `removing_used`, `setting` | The steps that may meet a footprint, found by thing and register only |
| `touches` | Whether a delivered step, with what it brings in, meets held ids (D3030) |
| `Steps` | What a branch view reads: the history, the index, the lock stream |

- **Before.** The tables were loose fields of `Branches`, handed to the views and the pending judgement through
  `Steps`, whose fields were all public to the crate. Undo's check and the crossing check scanned them the same way;
  the pending judgement had a third query. A six-argument free function only borrowed the views and tables apart.
- **Candidates, not answers.** The queries know no branch, refusal or causal order: callers keep their filters
  (`Branches::meeting`, `BranchView::crossed`). `removing_used` finds removers by the first id of each range they
  remove, so it returns every remover and some others, as the scan before did.
- **One ordering changed.** The index takes in all newly delivered steps before the views take them, where it used to
  grow one step at a time between them. A view taking step n may now be given candidates after n, but it crosses only
  steps it holds, and the pending judgement reads only the step and what it brings in: nothing differs.
- **Tests** (`footprint_index/tests.rs`). A proptest per query against a walk over every footprint (equality for
  `using_removed` and `setting`, a superset and its bound for `removing_used`); a merge, for what it brings in; taking
  steps in twice against taking them in at once.
- **Mutants.** 39 on the diff: 37 caught, 2 unviable.

## #1069 · The lock stream decides every lock question

| Item | What it is |
| --- | --- |
| `locks.rs` | The stream (deliver, receive, prune, floor) and the interface of the folder; its own reads are private to it |
| `locks/rule.rs` | `unreleased`, `live`, beating; `claims` (live, for the host), `releasable`, `unreleased_of`, and `refusing` an `Attempt` |
| `locks/pending.rs` | `Pending`, and how a delivered step is pending (was `replication/pending.rs`, written as `impl Steps`) |
| `locks/pruning.rs` | `prunable`: the claims that can be pruned and the entries a store forgets with them, claim first |
| `Attempt` | A step about to be made: claimant, time, branch, footprint |

- **Before.** The refusal where a step is made was `Locks::blocking` with `Branches::touches`; the pending judgement
  was an `impl` on `Steps`, a struct owned by `branch.rs`, so the two files depended on each other. Four inline tests
  in `Replica` and `recover_session` carried two predicates, and `Replica` decided prunability.
- **Two predicates, each caller as before.** `unreleased` for release and crash recovery (a claim that lost may still
  be released; recovery releases every unreleased claim of the device, any author); `live` (unreleased and not beaten)
  for the host's claims, the refusal and the pending judgement.
- **Expiry is the one difference.** `refusing` takes the longest session time and the attempt's time; `pending` takes
  no time. A claim too old to refuse a step where it is made still makes the step pending until its release
  (`e18-1-locks.md`).
- **No view.** The stream reads the history and the footprint index it is given. What a would-be merge brings in is
  counted by `Branches::bringing_in` (from #1067's `History::brought_in_by`) and handed to `refusing` as a question,
  asked only of a live claim the step itself does not meet, as before: counting it walks the history and builds views.
- **Tests** (`locks/tests.rs`, against a small history, no replica). Of two claims at once the smaller stamp holds and
  the other may still be released; a released claim holds no more; a claim that lost refuses nothing and makes nothing
  pending; a live claim refuses another's step on its part, not the claimant's, not once expired; an expired claim
  refuses nothing yet the step is pending; a merge is refused for a step it brings in; hidden, then made after the
  release; hidden outranks made after a release; pruning with the release after its claim, not while a member lacks
  the release, not a claim that beats one kept, not one that made a step pending.
- **Mutants.** 80 on the diff: 66 caught, 14 unviable.

## #1070 · History, lock stream and branch views kept in step

| Item | What it is |
| --- | --- |
| `Replicated` (`replicated.rs`) | Owns the history with its causal buffer, the lock stream, the branch views with the footprint index (`replicated/branches.rs`), and the lock times |
| `StoreFirst` | The store as `Replicated` uses it: one method for a step, one for a lock entry, each called before it is delivered |
| `next_step` / `deliver_made`, `next_lock_entry` / `deliver_made_lock` | Making here: the step or entry, then, once the replica stored it, delivering it |
| `receive`, `receive_lock`, `prunable` / `prune` | Taking in from others and pruning, each keeping the views in step |
| `check_free`, `stacks`, `reversal`, `is_started` | The questions `Replica` asks before it makes a step, an undo or a claim |

- **Before.** `Replica` held the history, the lock stream and `Branches` side by side, and followed the rule that keeps
  them in step by hand: eight calls in six places (`take_in` with the count from before, `take_locks`, `witness`, and
  delivering the lock entries that waited for the steps just received). Forgetting one left a view stale without an
  error. Every `Branches` method was handed the history and the lock stream by `Replica`; now only `Replicated`,
  which owns all three, hands them to its private `Branches`.
- **What `Replica` keeps.** The store (D3050 unchanged: `Replicated` is handed the store, never owns it), the rights,
  the order of checking, storing and delivering where a step is made, and the lock sessions. Its public interface is
  unchanged. The lock check itself (`check_free`) moved into `Replicated`, as undo did, because what a merge brings in
  is read from views, the history and the index at once; the lock times went with it, since only that check reads
  them.
- **One store seam with two methods.** A received step can free waiting lock entries, so receiving stores both;
  `impl<S: Store> StoreFirst for S` is the replica's adapter, and a recording fake is the tests'. Two behaviours of
  before stay: when a step cannot be stored, no lock entry is delivered in that call; when a lock entry cannot be
  stored, the error names the steps delivered.
- **Undo inside.** `stacks` and `reversal` read a view and the history at once, which only compiled while they were
  separate fields of `Replica`; they moved in. `inverse` and `Stacks::of` stay in `undo.rs` unchanged.
- **Views stay lazy.** A branch other than main is built from the history when first read, so `branch`, `went_on` and
  `stacks` take `&mut self`, as before.
- **Tests** (`replicated/tests.rs`). Ana and Ben type on main and on a branch, merge, claim and release, add, write in
  and remove rows (so removals cross work), and exchange, in random acts. Two proptests (D3056): every step and lock
  entry then arrives at a new `Replicated` in a shuffled order, with the views of main and the branch read first and
  kept up, and each kept-up view is the view built at once from everything delivered; and Ana's and Ben's own views,
  kept up as they made and received, are the views of their stores opened again. A release made here changes the views
  kept up here at once. Two tests of the store seam: a step and the lock entry that waited for it are stored in the
  order delivered; a lock entry that cannot be stored waits, and the error names the steps. Removing the view updates
  after receiving or making a lock entry fails these tests (checked by hand).
- **Mutants.** 111 on the diff: 42 caught, 69 unviable.
