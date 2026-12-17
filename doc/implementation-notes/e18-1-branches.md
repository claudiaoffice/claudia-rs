# E18.1 · Branches: offline work, restores, crossed removals

Task #1013, on top of #1009, #1010, #1011, #1015 and #1016 (`e18-1-ids-and-steps.md`, `e18-1-text-sequence.md`,
`e18-1-registers.md`, `e18-1-storage.md`, `e18-1-convergence.md`). It brings D3036's branches into the history, and
the removals that cross someone's work (P2P design, decisions 12–14, 20, 21), in `crates/claudia-core/src/replication/`.

| Item | What it is |
| --- | --- |
| `Step::branch` | The branch a step was made on: the id of the branch's first step; for main the creating step's (D3055, #1021) |
| `Branch` | `Main`, `Id(dot)`, or `From(heads)`: a branch not started yet, such as a restored checkpoint or `Branch::after` a crossed removal (D3057, D3058) |
| `BranchView` | What a branch holds: its content, heads, and the removals in it that crossed work (D3056, D3058) |
| `Replica::make_on`, `merge`, `branch`, `main` | Make a step on a branch, merge branches in one step, read a branch |
| `Replica::went_on` | Whether one branch holds steps another has not seen: whether others went on (D3027) |
| `Primitive::DeleteIds` | Deleting ids from an id list: a removal, apart from deleting characters (D3058) |
| `Footprint` | What a step writes, needs and removes, from its primitives alone (D3030) |

## How it works

- **A branch's steps.** A step joins a branch when it is made on it (or, for `From(heads)`, is one of the heads), and
  brings with it every step it had seen by its parents that
  the branch did not have, in the order the replica delivered them. A merge is a step on one branch whose parents
  include the other's heads, so it brings that branch in. The past is the parents', not the device's: one device may
  make a step on a branch and the next on main (D3056).
- **Kept up per branch in use.** Main's view is kept up as steps come; another branch's is made from the history
  (linear) the first time it is read or made on, then kept up too (`branches.rs`). Which branch a person is on is the
  host's: switching makes no step and changes nothing in the replica (D3057).
- **Restores.** `Branch::From(heads)` holds what the heads had seen. Reading it makes no step; the first step made on
  it starts the branch and names itself as its branch; the new branch's view is made from the history when it is
  first read (once per restore).
- **Crossed removals.** Each delivered step's footprint is indexed by the things it uses (writes or needs and does not
  remove) and by the first id of each range it removes. A step joining a branch is checked against the steps of the
  branch that use what it removes, and against those that remove what it uses: a pair made at once, neither seen by
  the other and neither refused, crosses. The removal's `DeleteIds` are held out of that branch; if it had been
  applied, the branch's content is made again from its steps. `BranchView::crossings` lists each removal with the
  steps it crossed; `Branch::after(removal)` holds the removal's past and the removal. Merging it back is repeating
  the removal in the merge step.
- **Offline work** (D3027). The kernel cannot tell a device without peers from one with a slow link; the host can.
  It puts work done without a peer on `Branch::From(main's heads)`, and moves to `Id(first step)` once that step is
  made. When the device meets the others, after receiving what they have, it asks `went_on(offline, Main)`: if main
  did not go on, one merge step joins the work to main as it is (main then holds what the branch holds, nothing else);
  if it did, the branch is one to offer (M9; until then the stand-in merges it by one step too). `went_on(Main,
  offline)` false says a branch is fully merged. A device with no offline steps just goes back to main. Two devices
  that were offline at once may both find that main did not go on and both join it: two merges at once, the stand-in's
  result anyway. It is exact because a branch holds every step its heads had seen: one went on iff one of its heads
  is not among the other's steps. Hosts that keep offline work on main get the stand-in of before.
- **Locks** (decision 21, #1014). A merge is made by the same path as every step (`make_after`), so the pending check
  of #1014 sees it as any step. What a merge touches is to be defined from the step, not from what a replica happened
  to have: the steps its other parents had seen that its parents on its own branch had not. A lock claim covering one
  branch derives it from the claim's parents, as agreed for #1014.

## Tests

- `tests/branches.rs`: the story's acceptance, a replica that was offline merges its work back as a branch or joins
  main when nobody else went on; a refused merge brings nothing in; a restore shows what the checkpoint had seen and makes no step; its first step starts a branch
  named by it; switching back and forth on one device loses nothing and changes no id; every replica holds the same
  branches, and keeps up one it read before; a merge is one step after both heads and the branch left stays; offline
  work on a branch is merged by one step; a branch named before its steps arrive takes them in.
- `tests/crossed_removals.rs`: a row removed while someone writes in it stays and the removal goes to a branch, in
  both orders of arrival (the removal applied first and then held out; the writing first); a removal crossing a new
  use (an id set as a value); a removal that saw the work, two removals at once, and refused work cross nothing;
  joining paragraphs while someone sets one is no crossing (D3034); a removal that starts a branch and is crossed
  there when main is merged in is still held by the branch after it; later steps that saw the removal stay; merging by
  repeating the removal; and Fable's case: one device writes in a row on a branch, removes it on main, and merges.
- The convergence harness (`e18-1-convergence.md`) restores, switches and merges, writes in rows, and checks that
  every replica and every replica opened again holds the same branches, each with the same content, heads and
  crossings, whether kept up step by step or made at once. A second property edits rows only, so that crossings are
  frequent.

## Design questions

Asked of a second opinion (Fable); the ones that shape the interface are decisions.

| Question | Fable | Choice |
| --- | --- | --- |
| How a step names its branch; format | A field on the step; any id accepted; amend format 1 | `branch: Option<Dot>`, main as none, format 1 amended (D3055); since #1021 a `Dot`, main named by the creating step (`e18-1-creating-step.md`) |
| How a branch's content is read | Views kept up per branch in use; check them against a branch made at once | As Fable said (D3056) |
| The past of a step | Found that the version vector, device chain included, misses crossings after a merge; suggested a device id per branch | Parents only, by a walk pruned by Lamport timestamp (D3056); a device id per branch rejected, see D3056 |
| What counts as a crossed removal | `DeleteIds` split; per branch; once crossed, always crossed | As Fable said (D3058) |
| Offline work | On main: the stand-in is the same, and a branch per lost link would follow every blip | A branch is the host's to choose; `went_on` built in review (Fable: a bool, general in its two branches; the set can come with the offer) |
| A crossed removal's branch | (review) `Id(removal)` is the branch the removal started, where it can be held out itself | `Branch::after(removal)`; `Id` holds only steps made on it (D3058, Fable agreed) |
| Restores | A third kind of branch, from heads | `Branch::From(heads)` (D3057) |
| Where the active branch lives | In the host; `make` takes the branch | In the host; `make` stays main's, `make_on` takes the branch (D3057) |
| The seam for locks | Merge on the path of every step; define what it touches from the step | As Fable said; not built |

## Assumptions

- **Words.** "Branch view" is the kernel's word for what a replica holds of one branch, as "views" of lists and
  parents (D3049); the glossary has none. "Crossing" names a removal and the work it crossed, as P2P decision 14 does
  ("a removal crosses an edit").
- A branch may be named by any dot. `Branch::Id` of a dot that started no branch holds nothing; nothing refuses it.
- A refused step (D3042) joins a branch but passes on nothing it had seen and is no head of it: a merge refused by
  the rights check brings nothing in, and the next step does not follow it. Whether one step had seen another does
  not walk through a refused step either.
- Main's id was implicit until #1021 brought the creating step, which names it (D3055, `e18-1-creating-step.md`).
- Holding out takes only a removal's `DeleteIds`; its inserts and sets stay (D3058).
- A crossing stays listed after the removal is repeated; when it stops being listed comes with the offer (M9).
- Checking whether one step had seen another walks parents back to the other's Lamport timestamp: it is called only
  for steps that touch the same thing, and costs the steps made in between. Review found where that adds up: every
  later write in a row whose removal was held out walks back to the removal (it had seen it), and removing a row walks
  back to each step that ever wrote in it, so a long-lived crossed row costs the history since the crossing on each
  write, per branch in use. To measure before M2's cost guards; one walk per joining step over all candidates, or
  tombstones that know their deleters (D3056), would bound it.
- Making a branch's content again after a crossing is found late is linear in the branch (D3056).
- Two people restoring one checkpoint get two branches; decision 20 read this way, to confirm with the owner.

## Left for later tasks

- When a crossing stops being listed, how both authors are told, and how a branch is offered (M9, mock-ups).
- Which steps others made meanwhile, for the offer (M9): `went_on` says only whether.
- Branches for two moves of one thing at once and for loops of parents (P2P decision 12): they stay merged by the
  later set (D3037, D3049) until the domain asks (M4, M5).
- Removals of objects, bibliography entries, names, layouts (M3+): whatever the domain lowers to `DeleteIds` crosses
  by the same rule; a removal by register (a thing's "exists") would need a footprint of its own.
- What a merge touches, for the pending check, and a lock claim on one branch (#1014). Undo units and checkpoints
  following the branch (#1012).
- Keeping the branch a person is on across opening is the host's.
- Tombstones that know their deleters, if making a branch again ever costs too much (D3056).

## Mutants

`cargo mutants` on the eight changed source files (`branch.rs`, `branches.rs`, `footprint.rs`, `history.rs`,
`content.rs`, `primitive.rs`, `replica.rs`, `step.rs`): 183 mutants, 121 caught, 57 unviable, 5 missed. Two were
removed from the code: renaming a restored checkpoint's view to its new branch was only a cache (dropped: the new
branch is made from the history once), and finding a step by any of its dots was looser than parents need (now by
last dot only). The three left are in `History::has_seen`'s pruning, which changes only how far the walk goes, not
its answer: `step.lamport < lamport` to `<=` (a step with the same timestamp cannot have the other in its past, save
at the saturated maximum) and to `==`, and `||` to `&&` (walking a step twice). No guard counts work in memory
(`e18-1-convergence.md`, cost guards), so no test sees them.

After review (`Branch::after`, `went_on`, refused steps pass nothing on): `branch.rs`, `branches.rs`, `history.rs`,
`replica.rs`, 150 mutants, 99 caught, 48 unviable, 3 missed: the same three in `History::has_seen`'s pruning.
