# E18.1 · Per-author undo with footprints

Task #1012, on top of #1009, #1010, #1011, #1015, #1016 and #1013 (`e18-1-ids-and-steps.md`, `e18-1-text-sequence.md`,
`e18-1-registers.md`, `e18-1-storage.md`, `e18-1-convergence.md`, `e18-1-branches.md`). It brings D3031's undo, per
user and device, into `crates/claudia-core/src/replication/`.

| Item | What it is |
| --- | --- |
| `Step::undoes` | The step an undo reverses; none for a step done. A redo is an undo of an undo (D3059) |
| `Primitive::Revive`, `ReviveIds` | Revive the characters or ids of one delete, named by its step (D3031, D3059) |
| `Sequence::delete(range, by)`, `revive(range, of)` | A tombstone keeps its deletes; visible when all are revived |
| `Footprint::sets`, `overlap`, `Overlap` | The registers a step sets; how an undo meets a colleague's step (D3030) |
| `Stacks`, `Replica::stacks` | An author's undo and redo stacks on a device, on a branch, derived from its steps |
| `Replica::undo`, `redo`, `UndoError` | Make the step that reverses the topmost unit allowed now, or say why not |
| `Undone`, `PassedOver` | What an undo or a redo made, and the units above it it passed over (#1023, D3071) |

## How it works

- **Deletes per character.** A chunk's `deleted` flag became `Deletes`: each delete step's id with whether it was
  revived. A delete adds its id; a revive marks it revived (adding it if the delete has not come yet). Both only add,
  so the deletes are the same in any order, which a plain set with removal is not when a peer's revive comes before
  its delete (Fable). Chunks join only with equal deletes, so a revived chunk stays cut from its neighbours: the revived
  mark is state, and equality of sequences compares it.
- **Inverses** (`undo.rs`), in reverse order of the primitives: an insert's dots are deleted (the dots each
  primitive takes come from one function, `content::taken`, which `Content::apply` uses too); a delete is revived; a
  revive is deleted again, named by the redo; a set goes back to what its author saw: the value of the winner, by
  stamp and id, among the sets it replaced, found by id (they stood when it was made, so they are applied steps
  of the branch), or none.
  A removal held out of the branch the undo is made on (D3058) removed nothing there, so it revives nothing
  (proposal below).
- **Stacks** are folded on demand over the steps the branch holds of that author and device. The branch view keeps
  its steps by maker; one device's steps are delivered in the order made, so the fold is the same on every replica
  and after opening. Folding incrementally as steps join would not be: a merge can bring in an older step of the
  device after newer ones, at different times on different replicas.
- **The check.** The undo's inverse has a footprint; candidate steps are found through the indexes the branches
  keep (users and removers of things, from #1013, and now the setters of each register), then kept if the branch
  holds them, they are applied, the undone step had not seen them by parents, they are not the undoer's own later
  steps that had seen it unless they are units passed over above it, and their footprints meet (a held-out removal's
  removals do not count). Any left: the unit is passed over (below).
- **The seam for locks** (#1014). Undo and redo make their step by `make_after`, the path of every step, where the
  pending check will hold an undo while someone else holds the part.

## Passing over a refused unit (#1023)

Agreed with the owner on Taiga #1012 and written into D3059: a refused unit is skipped, not blocking. Task #1023
builds it (D3071, undecided):

- `Replica::undo` and `redo` share one walk (`Replicated::reversal`): from the top of the stack, a unit whose reversal
  meets something is passed over and stays on its stack; the first that meets nothing is reversed. The result,
  `Undone`, holds the step made and `passed_over`, top first, each unit with the steps its reversal would meet, so
  the window can say why. When every unit is passed over, `UndoError::Refused { passed_over }` names them all and
  no step is made; `Nothing` is an empty stack only.
- **A unit passed over is still done.** D3059 exempts the undoing author's later steps that had seen the undone step,
  which is sound only when they are undone already, as with a strict stack. With units passed over it is not: undoing
  a set beneath a newer set of the same register that was passed over would set the register back over the newer one,
  which stays done, and a later undo of the newer one would bring back the older value (Fable found it). So the units
  passed over above a unit are not exempt (`Undoing::still_done` in `Branches::meeting`): a unit beneath one is passed
  over too when its reversal would meet it, named by it. Characters never meet, so typing is undone in any order.
- **A held unit waits.** A unit someone else's claim holds is not passed over: the undo returns `UndoError::Held` and
  nothing beneath it is undone, as core.md says ("held while someone else holds the part") and the protocol's
  `waiting` reply expects. A hold ends; passing over it would reorder the user's undo for a moment's lock.
- **Redo passes over alike**: a redo is an undo of an undo (D3059), and both go through the same walk.
- **The check is per branch** (D3059): `tests/undo/work.rs` has Ana undo on main while Ben's set lives on his offline
  branch and Ben undo there while Ana's set stands on main; neither refuses nor changes the other. The code did this
  already (`BranchView::holds` in `meeting`); the test fails without it.

## Lock sessions and the undo unit

Agreed with the owner on Taiga #1012: while a lock session is live, undo works on the locked text, grouped by
word or pause; after release the whole session is one undo unit; Ctrl-Z with an empty local stack first releases the
session; redo is cleared at the first keystroke. Lock sessions come with #1014, so here the unit is a step, and a
batch is one step. The seam: a session's result is one step at release (D3028), so it is one unit with no change
here; the in-session stack lives on the device's locked text, outside the history, and #1014 builds it. Ctrl-Z with
an empty local stack calls the release, then `Replica::undo`. Redo cleared at the first keystroke: the session's
local stack does it while typing; in the history any new step done clears the redo stack.

## The footprint truth table

`tests/footprint.rs` ports the cases of the Python kernel's `test_footprint.py` (30) that make sense for ids:

- **Ported with the same answer (16):** same property; other property of the same box; another box; my undo removes
  the box they moved; they removed the box I moved; my undo removes the box they typed in; they removed the box whose
  words I set (now: whose words I revive); my undo puts back its words, they moved it; my undo removes the style they
  use; my undo changes a colour of the style they use; my undo needs the style they removed; my undo needs the box
  they removed (Python found it through the slide; here the box itself is removed); my undo needs the box they moved;
  nobody's work; my undo deletes the row they typed in (a cell keyed by the row); my undo deletes another row. Plus
  a set and a clear of one register, and the union test as `a_footprint_names_the_registers_it_sets_…`.
- **Changed answer, ported (3):** typing inside my passage, deleting across my passage, my undo puts back all its
  words while they typed: refused in Python, none here. With ids an undo deletes only its own characters and revives
  only its own delete; a colleague's characters keep their place and their deletes stand.
- **Vanished with ids (6):** typing at the start or end of my passage, deleting before my passage, typing in another
  paragraph, my undo types where they typed, my undo types where they cut a stretch around. They tested where spans
  of positions meet; there are no positions. Two are kept as "never meet" cases (another box's words; a revive inside
  their deleted stretch), and the `span_meets` test goes with them.
- **Left for the domain (5):** my undo removes the slide they worked on, removes the slide they typed on, removes the
  group whose member they moved, they renamed the slide I moved a box on, and the loop in "within". They need what
  holds what: the domain's parent property (D3049), which the kernel does not know. Crossed removals (#1013) leave
  nesting to M3+ alike; a `within` function given to `overlap` and to the crossing check would add it to both.
- **Left for M7 (1):** my undo deletes the column they typed in: a cell keyed by a row and a column needs a second
  dot in `Key` (`e18-1-registers.md`).

## Tests

- `tests/undo/main.rs`: an undo is a new step naming the one it reverses; undoing a delete brings back the same ids;
  my undo takes only my steps; two authors on one device have a stack each; a character deleted by two comes back
  only when both deletes are undone; a colleague's typing inside my passage stays; redo, and a new edit clears it;
  undo and redo of a delete back and forth; a batch is one unit; empty and refused steps are no units, and a refused
  undo undoes nothing; an undo naming a step on no stack changes none; every replica and a replica opened again derive
  the same stacks, and the redo survives opening; undoing an insert of nothing makes an undo of nothing.
- `tests/undo/work.rs`: a set is set back; refused, consuming nothing, over a colleague's later set, and over a set
  made at once that lost; another property does not meet; undoing rows a colleague wrote in is refused, another row
  is not; a row removal is undone with the same ids; an undo naming a row a colleague removed is refused; stacks
  follow the branch (a restored checkpoint's branch undoes its own step, then those before it, main untouched); my
  own step on another branch made at once counts as someone else's after a merge; a device undoes only its own work;
  work on another branch and a removal held out of the branch refuse nothing; redoing a removal held out of the branch
  removes nothing; another author's later set on my
  device refuses my undo; a set goes back to its own register's value when the step before set several.
- `tests/undo/skipping.rs`: a refused unit is passed over and the one beneath it undone, and named; when every unit
  is refused, nothing is undone and each is named from the top; a unit beneath one passed over is not undone through
  it (`must_not_break_`); a refused redo is passed over too. `work.rs`: an undo on main and one on an offline branch
  never touch each other; a set made at once that lost is passed over.
- `tests/undo/property.rs`: three authors type and delete at random with random syncs, then each undoes all
  (hiding only their own characters), leaving the text empty, then redoes all, bringing it back on every replica.
- `tests/storage.rs`: an undo whose store fails did not happen.
- `sequence/tests.rs`: deletes and revives in any order; the reference list now keeps deletes and revives.
- The convergence harness undoes and redoes, as writers and readers, on whatever branch the peer is on, and checks
  that every replica, and every replica opened again, has the same stacks of every author and device on every
  branch: core.md's "random interleavings by three authors replay to identical states and identical stacks".

The table of P2P decisions in `e18-1-convergence.md` names no undo decision; its line on undo now points here.

## Design questions

Asked of a second opinion (Fable); the one that shapes the interface is D3059.

| Question | Fable | Choice |
| --- | --- | --- |
| How an undo names its step | A field on `Step`, beside `branch`; the fold must be total | `undoes: Option<Dot>`, format 1 amended (D3059) |
| Tombstones as the set of deletes | Agreed; add/remove is order-dependent for a peer's revive made at once: keep revived marks | Deletes with revived marks (D3059) |
| Inverse of a set | The winner among what it replaced, among applied steps of the branch; one inverse per register | As Fable said, found by id alone (an honest set replaces only applied sets of its branch); losers not revived (D3059) |
| Which steps an undo is checked against | Those of the branch, a deviation from D3031's wording to confirm; exempt own steps only if they had seen the undone one | As Fable said (D3059) |
| Stacks per branch, refold on merges | Agreed; fold lazily | Folded on each read |
| Undo of `DeleteIds` and of merges | (asked with the inverses) | Undoable: `ReviveIds`; a merge's primitives are undone, the merging is not; an empty merge is no unit |
| Snapshots with undo units | None exist; record what is missing | Not built (below) |
| Undo of a removal held out of the branch (found in review) | Invert it to nothing: computed once by the maker, it travels as the undo's payload; any branch holding the undo holds the crossing too | Nothing revived; proposal, not a decision (no numbers left) |

## Assumptions

- **Words.** "Stacks", "unit", "revive" and "deletes" are the kernel's; the glossary has "undo" only as a behaviour.
- A refusal mostly lasts: the steps the undone step had not seen only grow (Fable). Since #1023 a refused unit is
  passed over instead of blocking the units beneath it. A colleague's undo of the step it meets is such a step too, so
  it does not make the unit undoable again, unlike Taiga #1023's example ("once Ben undoes his change"); the owner's.
- The walk computes the inverse and the check of each unit passed over, so an undo costs as many checks as units it
  passes over; the stacks are unbounded. To measure with M2's cost guards, as the fold.
- The stacks are unbounded; Python kept 200 units. A limit is a rule of the fold, the same everywhere, when wanted.
- Steps of the same author on another device count as a colleague's: "you undo what you did on this device".
- An undo on a restored checkpoint undoes work from before the checkpoint, as the branch holds it.
- A step undone on two branches and merged (each branch's undo applied) leaves one undo off every stack after the
  merge: its delete stays, so redoing the other one shows nothing. Rare; recorded, not handled (Fable).
- A merge may bring in an own step made after an undo on main, which then clears main's redo: deterministic.
- An undo of rows inserted is a removal: work made at once on another replica crosses it, and it is held out of the
  branch like any removal (D3058). The unit is consumed though nothing changed; the crossing tells.
- An undo whose inverse is empty (an insert passed over) is still made and consumes its unit.
- **Proposal for the owner (amends D3059's inverses).** The inverse of a step whose removals the branch holds out
  revives none of them. Before, the undo revived nothing visible and its redo, having seen the work the removal
  crossed, removed that row and the colleague's work with it. The rest of such a step is inverted as usual.
- A revived tombstone stays cut from its neighbours' chunks, its revived mark being state.

## Left for later tasks

- **Snapshots with undo units (D3031, D3035).** None exist yet (#1015 built none), so they are not built here. A
  snapshot must carry, per author, device and branch, the stacks; per unit, what its inverse needs: the inserted dots
  (from the step's primitives), the delete ranges, and, for a set, the computed value before, not all replaced
  values (Fable). Since stacks are unbounded, a snapshot needs a depth limit or it carries the whole history's
  primitives. With them, opening from a snapshot gives the same stacks: "a stale, foreign or missing snapshot changes
  only speed".
- Holding an undo while someone else holds the part (#1014), and the lock session's undo on its locked text.
- Nesting in the footprint (M3+), cells keyed by a row and a column (M7).
- Redaction of undo units (M9): the inverse of a step reads the step's primitives and its replaced sets' values.
- Cost: an undo folds the author's steps on the branch and walks parents for each candidate step that touches what
  it touches (`History::has_seen`), as crossings do. To measure with M2's cost guards; a cached fold per author and
  device, refolded only when a merge brings in an older step, would make it constant.

## Mutants

`cargo mutants` on the twelve changed source files (`undo.rs`, `footprint.rs`, `branches.rs`, `branch.rs`,
`replica.rs`, `history.rs`, `content.rs`, `sequence.rs`, `sequence/chunk.rs`, `sequence/tree.rs`, `primitive.rs`,
`step.rs`): 492 mutants, 369 caught, 94 unviable, 17 timeouts (endless loops, which count as caught), 12 missed.

- Killed by tests added after the run: `BranchView::holds` to true (work on another branch refused an undo),
  `holds_out` to false (a removal held out refused one), `own` by author or device instead of both (another author's
  later set on my device), an empty insert giving an empty delete, and reading the value before from any register
  of the replaced step.
- Removed: `Replica::reverse` checked that a replaced set was an applied step of the branch; it never is otherwise
  for an honest step (a set replaces only sets that stood), so the lookup is by id alone.
- Equivalent, as in `e18-1-branches.md`: three in `History::has_seen`'s pruning, which change only how far the walk
  goes.
- Equivalent, as in `e18-1-text-sequence.md`: `split_leaf`'s `/` to `%` and two in `attach_after`, which change only
  the tree's shape. `tree.rs` changed only in setting a chunk's deletes.

After the fixes, on `undo.rs`, `branches.rs`, `branch.rs` and `replica.rs`: 142 mutants, 97 caught, 42 unviable, 3
timeouts, none missed.

After #1023 (passing over a refused unit), `cargo mutants --in-diff` against `e18-1-creating-step` on `replica.rs`,
`replica/errors.rs`, `replicated.rs`, `replicated/branches.rs` and `undo.rs`: 14 mutants, 9 caught, 5 unviable, none
missed.
