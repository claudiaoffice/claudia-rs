# E18.1 · No step names a character a claim hid

Task #1115, on top of #1052 (`e18-3-editing-text.md`) and the locks of #1014 (`e18-1-locks.md`). #1052's convergence
property found that replicas could diverge for good. Carl types "x"; Ana receives it, Ben does not. Ana's lock session
holds the words around the "x" and she types "y" after it. Ben, not knowing the "x", claims those words, and when Ana
receives the claim, Carl's step turns pending and hidden on every replica (D3062, D3063). Her session's result inserts
"y" after the "x", but its parents, main's heads, leave the hidden step out. Ben receives the result before Carl's step,
finds no "x" to insert after, and drops the "y" (D3044: applying is total). After the release Ana shows "worldxy" and
Ben "worldx".

The root cause is a broken invariant: **every id a step names is created by a step in its parents' past**, or by the
step itself. The fix is Fable's, which the owner agreed on 2026-12-18 (Taiga #1115, its comment): the kernel keeps the
invariant where steps are made.

| Item | What it is |
| --- | --- |
| `Replicated::anchor`, `Session::keep_only` | Before its result is made, a session leaves out what its branch no longer holds |
| `Replicated::first_not_held`, `MakeError::NotFound` | `next_step` refuses a step naming an id its branch does not hold |
| `UndoError::Held` for a hidden unit, `UndoError::NotFound` | An undo of a hidden step waits; one whose reversal names a hidden id is refused |
| `Sequence::first_missing`, `Content::first_missing`, `named_ranges`, `NamedRange` | Which ids of sequences a step names, and whether a branch holds them |
| `BranchView::hidden_behind` | The claim a step of the branch is hidden behind |

## How it works

- **The result goes around hidden characters** (`replica/sessions.rs`, `replicated.rs`). `end_session` first asks
  whether the result was made before, by an ending that failed or a crash, as it always did. If not, it anchors a second
  session made from the live one: the kept characters the branch does not hold leave its locked text, and the undo and
  redo snapshots with it. A tombstone counts as held. If the character before the stretch is not held, the nearest
  character before it that the branch holds takes its place, or the head of the text when there is none. That
  predecessor is read in a throwaway view of every step delivered, each named by its last dot (a refused head passes on
  nothing), since the branch's own view does not show the hidden step. If the result is empty then, no step is made.
  Otherwise that session is saved with the result's id, and only then does it replace the live one; then the result is
  made.
- **Why the session is saved anchored.** `made_before` tells the result from another step by its payload. Anchored
  again later, after a release or another claim changed what is hidden, the result could differ, and recovery would
  make it twice. Saving the session as its result is made keeps the recomputed payload the same
  (`a_result_that_left_out_a_hidden_character_is_recovered_once_after_the_release`). The saved session's format does
  not change: it holds the slots it held, minus some.
- **The guard** (`replicated.rs`). `next_step` refuses a step whose primitives name an element of a sequence that
  neither its branch, nor any branch it merges, nor the step's own dots hold: an insert's `after`, every dot of a
  delete's or a revive's ranges, for texts and id lists (`MakeError::NotFound { id }`, the first one). The content of a
  branch is what its heads had seen, so the invariant follows. It also catches a stale caret or text anchor of a host.
  A merge may name what a merged branch holds: a removal repeated after the work it crossed (decision 14). Ranges are
  checked a step chunk at a time.
- **Undo.** A unit hidden behind someone's claim waits for the release, as a unit touching what a claim holds does
  (D3071): `reversal` answers `UndoError::Held { claim }` before inverting it. A unit that was shown but whose reversal
  names a hidden id, such as the revive of a delete of the "x", is refused by the guard, mapped to
  `UndoError::NotFound { id }`; after the release it goes through.
- **A device apart** (D3120). A session moved onto `Branch::From(H)`, H being main's heads, is anchored against that
  branch's content, so a character hidden on main is not held there either. The hidden step is not added to H.

## The costs

- After the release the text reads "worldyx", not "worldxy": both inserts go after the "d", and the later stands first
  (D3033).
- A delete of a hidden character in the session is lost: the character shows again at the release.
- Typed after one's own Enter that turned pending behind someone's claim, the words go after the character before the
  break, so they end at the end of the paragraph above, before the break: "¶hello worldyx?¶¶second line" instead of
  "¶yx" in a paragraph of its own (`a_session_types_on_after_characters_a_claim_hid` in composes' `at_once.rs`). This
  follows from the rule, since a result may not name the hidden break; it is larger than the "worldyx" Fable
  expected, and the coordinator is told.
- Re-anchored to a held character, the result is pending behind the claim that holds it, so the claimant's own window
  marks it as waiting (D3120's lost lock) until the release.
- The throwaway view is built from the whole history, linear in it, and only when the character before the stretch is
  hidden. The guard costs a lookup per id named, a step chunk at a time for ranges.

## Second opinion (Fable)

Asked on the choices beyond its verdict, Fable agreed to anchor the session in place, without a change of the saved
session's format, on four conditions, all taken: anchor a second session and take it in only once saved; anchor the undo
and redo snapshots too; check for an empty result after anchoring; anchor again on every ending not made yet. It agreed
on the sequence predecessor over the insert's origin, since the origin may lie before characters that stand between. For
the throwaway view it proposed the branch's heads with the hidden steps' last dots, built without caching; built from
every step delivered instead, the view also serves a branch of a device apart, where the hidden step is no pending step
of the branch, and the predecessor is still checked against the branch. It agreed on the guard's scope and on the union
with merged branches, and chose `UndoError::Held` for a hidden unit, with `NotFound` kept for a reversal naming hidden
ids.

## Assumptions

- A step's own dots may be named by its later primitives (an insert after a character an earlier insert of the step
  made): they count as created by the step (`the_inserts_of_a_step_take_its_dots_one_after_the_other`).
- `Revive.of`, `Set.replaces`, a key's thing and `Value::Id` are not checked: they name steps and things, not elements
  of sequences. A revive of a delete not here yet commutes with the delete (`Deletes::revive`), and the inverse of a
  set reads shown content (Fable).
- A range named partly by the branch and partly by a merged branch is refused; no step makes one today.

## Decisions

Amendments proposed, for the owner (marked as proposed in the files until agreed): D3068 gains that a result names
only characters its branch holds; D3044 and D3023 get the invariant as a note; D3120's lost-lock paragraph gains the
reorder at the release. D3063 stays as it is.

## Tests

- Composes: `a_result_typed_after_a_character_a_claim_hid_ends_the_same_everywhere` (the repro: Ana equals Ben, and
  the result is pending on Ana) and the property's seed in `proptest-regressions/typing/convergence.txt`.
- Kernel, `tests/locks/hidden_anchors.rs`: the insert after a hidden character, the delete variant, a hidden character
  before the stretch, an undo of a delete of the hidden "x", an undo of a hidden step, a step naming an unknown id and
  a partly unknown range, a merge naming what a merged branch holds.
- Kernel, `session/tests.rs`: a result made on `From(H)` while apart. `tests/recovery.rs`: recovered once after the
  release.
- Kernel, `tests/convergence/named_ids.rs`: three devices, sessions, claims and syncs in any order; every step made
  names only what its parents' past or itself created, and all end identical. On the kernel before the fix it fails at
  once.
