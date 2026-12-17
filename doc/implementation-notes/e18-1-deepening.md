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
