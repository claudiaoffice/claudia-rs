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
| `Replicated::keep_held`, `Session::keep_only` | Before its result is made, a session leaves out what its branch no longer holds |
| `Replicated::first_not_held`, `MakeError::NotFound` | `next_step` refuses a step naming an id its branch does not hold |
| `EndError`, `RecoverError::NotFound` | `end_session` and `recover` tell a result the kernel would refuse from a store failure |
| `UndoError::Held` for a hidden unit, `UndoError::NotFound` | An undo of a hidden step waits; one whose reversal names a hidden id is refused |
| `Sequence::first_missing`, `Content::first_missing`, `named_ranges`, `NamedRange` | Which ids of sequences a step names, and whether a branch holds them |
| `BranchView::hidden_behind` | The claim a step of the branch is hidden behind |

## How it works

- **The result goes around hidden characters** (`replica/sessions.rs`, `replicated.rs`). `end_session` first asks
  whether the result was made before, by an ending that failed or a crash, as it always did. If not, it makes a second
  session from the live one that keeps only what the branch holds: the kept characters the branch does not hold leave
  its locked text, and the undo and redo snapshots with it. A tombstone counts as held. If the character before the
  stretch is not held, the nearest character before it that the branch holds takes its place, or the head of the text
  when there is none. That predecessor is read in a throwaway view of every step delivered, each named by its last dot
  (a refused head passes on nothing), since the branch's own view does not show the hidden step. If no step delivered
  holds the character before the stretch, which is not reached, the ending fails with `EndError::NotFound` rather than
  typing at the head.
- **It is saved as it is kept, result or not.** With a result, the kept session is saved with the result's id, and
  only then replaces the live one; then the result is made. With none, as when the only change was a delete of a
  hidden character, the kept session is saved and taken in before the release, if keeping changed it. `made_before`
  tells the result from another step by its payload, and a session kept again later, after a release showed what it
  left out, could differ: recovery would make the result twice, or make "delete x" after the session's own release
  (`a_result_that_left_out_a_hidden_character_is_recovered_once_after_the_release`,
  `a_session_left_with_nothing_to_make_makes_nothing_after_its_release_either`). The saved session's format does not
  change: it holds the slots it held, minus some.
- **The guard** (`replicated.rs`). `next_step` refuses a step whose primitives name an element of a sequence that
  neither its branch, nor any branch it merges, nor the step's own dots hold: an insert's `after`, every dot of a
  delete's or a revive's ranges, for texts and id lists. It refuses a set too whose `replaces` names a set that is no
  applied step of the branch or a merged branch: hidden, refused or not here. The error is `MakeError::NotFound { id }`,
  the first one. The content of a branch is what its heads had seen, so the invariant follows. It also catches a stale
  caret or text anchor of a host. A merge may name what a merged branch holds: a removal repeated after the work it
  crossed (decision 14). Ranges are checked a step chunk at a time.
- **A refused result is not "not ended".** `end_session` fails with `EndError`: `Store`, or `NotFound` for a result
  the guard would refuse, which keeping only what is held leaves unreached. It is told apart from `Ok(None)`, a
  session that cannot end yet, so composes does not take a broken invariant for a branch without heads;
  `TypingFailure::Make` documents `NotFound`.
- **Undo.** A unit hidden behind someone's claim waits for the release, as a unit touching what a claim holds does
  (D3071): `reversal` answers `UndoError::Held { claim }` before inverting it. A unit that was shown but whose reversal
  names a hidden id, such as the revive of a delete of the "x", is refused by the guard, mapped to
  `UndoError::NotFound { id }`; after the release it goes through.
- **A device apart** (D3120). A session moved onto `Branch::From(H)`, H being main's heads, keeps only what that
  branch holds, so a character hidden on main is not held there either. The hidden step is not added to H.

## The costs

- After the release the text reads "worldyx", not "worldxy": both inserts go after the "d", and the later stands first
  (D3033).
- A delete of a hidden character in the session is lost: the character shows again at the release.
- Typed after one's own Enter that turned pending behind someone's claim, the words go after the character before the
  break, so they end at the end of the paragraph above, before the break: "¶hello worldyx?¶¶second line" instead of
  "¶yx" in a paragraph of its own (`a_session_types_on_after_characters_a_claim_hid` in composes' `at_once.rs`). This
  follows from the rule, since a result may not name the hidden break; it is larger than the "worldyx" Fable
  expected, and the coordinator is told.
- Placed after a held character instead, the result is pending behind the claim that holds it, so the claimant's own
  window marks it as waiting (D3120's lost lock) until the release.
- The throwaway view is built from the whole history, linear in it, and only when the character before the stretch is
  hidden. The guard costs a lookup per id named, a step chunk at a time for ranges.

## Second opinion (Fable)

Asked on the choices beyond its verdict, Fable agreed to change the session in place, keeping only what its branch
holds, without a change of the saved session's format, on four conditions, all taken: keep a second session and take
it in only once saved; keep the undo and redo snapshots to what is held too; check for an empty result after keeping;
keep again on every ending not made yet. It agreed on the sequence predecessor over the insert's origin, since the
origin may lie before characters that stand between. For the throwaway view it proposed the branch's heads with the
hidden steps' last dots, built without caching; built from every step delivered instead, the view also serves a
branch of a device apart, where the hidden step is no pending step of the branch, and the predecessor is still checked
against the branch. It agreed on the guard's scope and on the union with merged branches, and chose `UndoError::Held`
for a hidden unit, with `NotFound` kept for a reversal naming hidden ids. The guard on `Set.replaces` came later, from
the coordinator's review.

## Assumptions

- A step's own dots may be named by its later primitives (an insert after a character an earlier insert of the step
  made): they count as created by the step (`the_inserts_of_a_step_take_its_dots_one_after_the_other`).
- `Revive.of`, a key's thing and `Value::Id` are not checked: they name steps and things, not elements of sequences or
  sets replaced. A revive of a delete not here yet commutes with the delete (`Deletes::revive`, Fable).
- A range named partly by the branch and partly by a merged branch is refused; no step makes one today.

## Decisions

Amendments proposed, for the owner (marked as proposed in the files until agreed): D3068 gains that a result names
only characters its branch holds; D3044 and D3023 get the invariant as a note; D3120's lost-lock paragraph gains the
reorder at the release. D3063 stays as it is.

## Tests

- Composes: `a_result_typed_after_a_character_a_claim_hid_ends_the_same_everywhere` (the repro: Ana equals Ben, the
  result is pending on Ana, and only the lock entries the typing hands out pass between them) and the property's seed
  in `proptest-regressions/typing/convergence.txt`.
- Kernel, `tests/locks/hidden_characters.rs`: the insert after a hidden character, the delete variant, a hidden
  character before the stretch, an undo of a delete of the hidden "x", an undo of a hidden step, a step naming an
  unknown id, a partly unknown range, the dots past its own and a text not there yet, a set replacing a hidden set, a
  merge naming what a merged branch holds, a result at the start of its stretch.
- Kernel, `session/tests.rs`: a result made on `From(H)` while apart; the cursor kept between the same characters.
  `tests/recovery.rs`: recovered once after the release; a session left with nothing to make makes nothing after its
  release, whichever write the device dies at.
- Kernel, `tests/convergence/named_ids.rs`: three devices type, in sessions too, undo and redo, type on the branch from
  main's heads, claim, release and sync in any order. Every step made names only what its parents' past or itself
  created, every session ends, a step after a visible character is never refused but for a held part, and all end
  identical. On the kernel before the fix it fails at once. A session moved onto a device apart's branch is not played:
  no public call moves one yet (D3120, #1044).
