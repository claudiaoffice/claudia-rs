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
