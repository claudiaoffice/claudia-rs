# E18.4 · A step made on top of a hidden step waits with it

Task #1116, before #1060 (syncing locks between devices), on top of #1115 (`e18-1-no-hidden-anchor.md`) and #1117
(the author's view). Once claims travel between devices, a claim can reach a device after the device built on a step
the claim hides. Ana claims "lo wo"; Ben, not knowing it, types "X" after "hello"; Carl receives the "X", not the
claim, and types "Y" after it. When the claim reaches Carl, the "X" is hidden on every replica (D3063). Before this
task the "Y" still counted as made and as a head, but applied nowhere, since what it names is hidden: Carl's words
vanished, no pending step told anyone, his next keystroke after them was refused (`MakeError::NotFound`, #1115's
guard), and a removal made on the "Y" counted as having seen the "X", so it crossed nothing at the release.

The owner decided on 2026-12-20, after Fable's second opinion, that every step with a hidden or waiting step among
its parents waits with it, a change elsewhere included. D3063 is amended accordingly.

| Item | What it is |
| --- | --- |
| `BranchView::held_back` | Every step of a branch held back until a release, with every claim it waits for: hidden behind a claim, or with a held-back step among its parents |
| `BranchView::hiding` | Every claim each hidden step is hidden behind, so that a release of one of several makes the view again |
| `BranchView::lifts_for` (`branch/lifting.rs`) | What an author's view lifts, read from the kept view before it is built |

## How it works

- **Which steps wait.** A step made on a branch waits when a step it had seen is held back there, behind every claim
  that step waits for. Judged inductively on joining: the walk from the step through what is not here yet (what a
  merge brings in) collects the claims of every held-back step here that it meets. Only the step joining can be
  pending, as the steps a merge brings in were made on other branches. A held-back step joins alone: it is not
  applied, is no head, and passes on nothing it had seen. The branch is then closed under parents: no head has a
  held-back step in its past, and #1115's "a branch holds what its heads had seen" stays true.
- **What is reported.** `pending()` lists it as `Pending::Hidden`, behind the claim it touched itself, else the
  smallest it waits for. An undo answers `UndoError::Held`; a step naming its characters is refused until the
  release.
- **The release.** The view is made again when the lock stream judges a step otherwise or hides a hidden step behind
  other claims (`is_judged_otherwise`); what waits follows from that. Released, a step that waited only for its
  parents is judged by itself: it keeps its own timestamp, so a set it made after seeing the hidden step's still
  replaces it.
- **The author's view.** Lifting is decided before the view is built, from the kept view: the author's held-back
  steps that wait for no claim of this replica (D3075), each with the held-back steps in its past, which it shows
  with it. Carl's view lifts his "Y" and shows the "X" with it; both are marked as waiting with his step. Ben's view
  lifts his "X" only. Marked are the dots of the steps the author's view applies and the kept view does not.

## The costs

- Everything a device made between receiving a step and receiving the claim that hides it waits, a change elsewhere
  included (`a_step_after_a_hidden_one_waits_with_it_though_it_touches_nothing_held` replaces the test that said it
  shows). On the device itself, the claim's arrival takes the hidden steps out of the heads, so the window is the
  claim's delay. Its author's window shows it, marked.
- Judging a step walks only through what is not here yet; lifting walks back from each lifted step through
  held-back steps only. A release of one of several claims makes the view again, since the claims checked on the
  replica's own claim change.

## Assumptions

- The claim reported for a step waiting behind several is the smallest id; any fixed choice would do.

## Tests

`tests/locks/built_on_hidden.rs`: the must-not-break test (both wait on every replica, both show after the release,
only the "X" counts as made after it), a replica with the claim first judges alike, the author's view marks both,
another author's view shows only its own, building on the waiting step and undoing it wait for the release, and a
step made on a step made after the hidden one waits too. `pending.rs`: a set elsewhere waits and keeps its stamp.
`hidden_characters.rs`: a delete of a character a claim then hid waits with it, so its undo answers `Held`.
`tests/convergence/named_ids.rs`: at every point, on every device, a step of main with a hidden parent is hidden and
no head is hidden; it fails on main without this change (seed committed).

## Mutants

`cargo mutants` on `branch.rs` and `branch/lifting.rs`, the lines this task changed: two survive, both equivalent.

- `mark_brought`, `&&` to `||`: it would also record what every other joined step brings in, and the step itself.
  `into_shown` reads only the entries of lifted steps and those shown with them, and a step is already shown with
  itself; only memory changes.
- `held_back_before`, walking on through shown steps too: a branch is closed under parents, so no shown step has a
  held-back step in its past, and the walk finds nothing more; only time changes.
