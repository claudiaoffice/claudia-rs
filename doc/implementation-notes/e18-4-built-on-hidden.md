# E18.4 · A step made on top of a hidden step waits with it

Task #1116, before #1060 (syncing locks between devices), on top of #1115 (`e18-1-no-hidden-anchor.md`) and #1117
(the author's view). Once claims travel between devices, a claim can reach a device after the device built on a step
the claim hides. Ana claims "lo wo"; Ben, not knowing it, types "X" after "hello"; Carl receives the "X", not the
claim, and types "Y" after it. When the claim reaches Carl, the "X" is hidden on every replica (D3063). Before this
task the "Y" was still counted as made and as a head, but applied nowhere, since what it names is hidden: Carl's
words vanished, no pending step told anyone, and his next keystroke after them was refused (`MakeError::NotFound`,
#1115's guard).

The owner decided on 2026-12-20 (this thread's decision card) that such a step waits with the hidden step. D3063 is
amended accordingly.

| Item | What it is |
| --- | --- |
| `BranchView::waiting_with`, `BuiltOnHidden` | The steps of a branch made on top of hidden steps, with the claims and the hidden steps they wait with |
| `BranchView::judged` | How a step is pending: hidden with what it was made on, else as the claims it touches judge it |
| `BranchView::shown_with` | In an author's view, others' hidden steps shown because a lifted step of the author was made on them |

## How it works

- **Which steps wait.** A step that touches no held part waits when it names an id (as footprints count them: what it
  writes in, needs, removes or places after) that a hidden step in its past made, or that a step brought in by a
  hidden merge made. A step that only had seen the hidden step, naming nothing of it, does not wait: the rule fixes
  what is broken and no more. Waiting is transitive: a step naming what a waiting step made waits too, behind the
  same claims.
- **How it waits.** As a hidden step does: not applied, no head, it passes on nothing it had seen. `pending()` lists
  it as `Pending::Hidden` behind the smallest of its claims, so every replica names the same one. An undo of it
  answers `UndoError::Held`; a step naming its characters is refused until the release.
- **The release.** Its judgement follows the hidden step's: when the claim or its release arrives, the branch is made
  again from the history (`is_judged_otherwise` compares the claims' own judgements, which decide the rest). Released,
  it is not pending at all, since it touched no held part; its sets keep its own timestamp.
- **The author's view.** Carl's view lifts his "Y" with the "X" it was made on: both show, and `hidden_step_of` marks
  both with his step, since his window drew them. Ben's view shows his "X" and not Carl's "Y". As before, a step
  behind a claim of the replica itself is not shown there (D3075); a step made on such a step inherits the claim and
  is not shown either.

## The costs

- Judging a step walks back from its parents only as far as the steps already in the branch, so it stops at once for
  a step whose parents are shown; it reads further only past hidden steps and through what a merge brings in.
- A step that waits only because it named a hidden step is not told apart, in `Pending`, from one that touched the
  claim itself. The host learns its claim and tells its author as for any hidden step.

## Assumptions

- The claim given for a step waiting behind several is the smallest id; any fixed choice would do.
- A pre-existing question, not changed here: a step that set a register after seeing a step that is later made after
  a release (`Pending::After`) may lose to it, since the earlier step's set then stands at the release's timestamp
  plus one. Recorded for the owner.

## Tests

`tests/locks/built_on_hidden.rs`: the must-not-break test (both wait on every replica, both show after the release,
only the "X" counts as made after it), a replica that has the claim first judges alike, the author's view marks both,
another author's view shows only its own, building on the waiting step and undoing it wait for the release.
`hidden_characters.rs`: a delete of a character a claim then hid now waits with it, so its undo answers `Held`
instead of `NotFound`.
