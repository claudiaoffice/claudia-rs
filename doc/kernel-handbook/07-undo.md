# 7 · Undo

## The problem

Ana types "hello", then sets the document's colour to 5. Ben sees both and sets the colour to 6. Then Ana presses
Ctrl-Z.

- **Whose step?** Ana's Ctrl-Z must reverse *her* last step, never Ben's: undo is personal.
- **Not Ben's work.** Ana's last step is the colour. Setting it back would overwrite Ben's 6, which he set after seeing
  hers. That is not undoing; it is erasing a colleague.
- **Then what?** Should Ctrl-Z do nothing, and keep doing nothing until Ben's set goes away? Or go past the colour
  and undo the typing beneath it?

And a delete raises its own question: when Ana undoes deleting "ell", should "ell" come back as the same characters,
with whatever was attached to them, or as new ones?

## What the kernel does

### An undo is a step that names what it reverses

An undo is a new step, made like any other, whose field `undoes` names the step it reverses (D3059). A redo is an
undo of an undo; there is no third kind. Nothing is taken out of the history.

### Stacks per author, opening and branch, derived from the history

Each author has an undo stack and a redo stack per opening and per branch: you undo what you did in this opening of the
replica, on the branch you are on (D3031, D3059, D3074). The stacks are not kept anywhere. They are folded from the
steps the branch holds of that author and opening, in the order made: a step done goes on the undo stack and clears
redo; an undo takes the step it names off the undo stack and goes on the redo stack itself; a redo does the reverse.
Steps the rights check refused, and steps without primitives, are no units. Every replica, and every replica opened
again, derives the same stacks.

Two authors in one opening have a stack each; one author's steps in another opening are someone else's to this stack.

So undo reaches back only to the start of the opening. Worked through
(`a_new_opening_counts_from_one_after_the_stored_steps` in `tests/storage.rs`): Ana types "a" (`A1`) and closes the
document. She opens it again and types "b" (`A'1`). Her undo stack in this opening holds only `A'1`: Ctrl-Z can take
back "b", but not "a", which another opening made. Office programs lose undo on closing too; a person who dislikes
earlier work can still start a branch from an earlier state (chapter 5). The owner accepted this as the cost of a new id
per opening (D3074).

### Inverses: delete what you inserted, revive what you deleted

The undo step carries the inverse of the unit's primitives, in reverse order (D3059):

| Undone          | Inverse                                                                                    |
| --------------- | ------------------------------------------------------------------------------------------ |
| insert          | delete the dots the insert took                                                            |
| delete          | **revive** what that delete deleted                                                        |
| revive          | delete again (this is the redo of a delete)                                                |
| set             | set the register to the value its author saw: the winner among the sets it replaced, or none |

A deleted character keeps the id of every step that deleted it, each marked revived or not; it is visible again only
when every delete of it is revived (D3031, D3059). So the characters come back with their old dots.

Worked through (`undoing_a_delete_brings_back_the_same_characters` in `tests/undo/main.rs`):

1. Ana types "hello" (`A1`–`A5`) and deletes "ell" (`A6`). The text is "ho"; "ell" are tombstones deleted by `A6`.
2. Ctrl-Z makes `A7`, which undoes `A6`: revive `A2`–`A4` from the delete `A6`. The text is "hello", and the "h" is
   still `A1`.

Two deletes of one character (`a_character_deleted_by_two_comes_back_only_when_both_deletes_are_undone`): in "abc",
Ana deletes "b" while Ben deletes "bc". Ana's undo revives "b" from *her* delete only; Ben's delete still stands, so the
text is "a". Once Ben undoes his delete too, both see "abc".

### The check: never overwrite a colleague

An undo is checked where it is made, against the steps of its branch that the undone step had not seen (D3059). It
**meets** such a step when both set one register, or one removes a thing the other writes in or needs (the footprints
of chapter 6). Characters never meet: an undo deletes only the characters its own step inserted and revives only its
own deletes, so a colleague's typing beside or inside it is safe.

Worked through (`a_colleagues_typing_inside_my_passage_stays_when_i_undo_it`): Ana types "hello"; Ben types "XY"
after the "e", making "heXYllo". Ana's undo deletes her five characters and nothing else: the text is "XY".

The undoing author's own later steps in the same opening that had seen the undone step do not count, since they are
undone first, from the top of the stack. There is one exception, below.

### Ctrl-Z passes over a unit it may not undo

A unit whose undo would meet a step it had not seen is **passed over** (D3059, D3071). It stays on its stack, still
done, and Ctrl-Z undoes the topmost unit that meets nothing. The result names the units passed over, with the steps
each would meet, so the window can say why.

Worked through on the problem (`a_refused_unit_is_passed_over_and_the_one_beneath_it_undone` in
`tests/undo/skipping.rs`):

1. Ana types "hello" (`A1`, using `A1`–`A5`) and sets the colour to 5 (`A6`). Her undo stack, top first: `A6`, `A1`.
2. Ben, having seen both, sets the colour to 6 (`B1`). Ana receives it.
3. Ctrl-Z looks at `A6`. Its inverse sets the colour back to none. `A6` had not seen `B1`, and both set the colour:
   they meet. `A6` is passed over.
4. It looks at `A1`. Its inverse deletes `A1`–`A5`: characters, which meet nothing. Ctrl-Z makes `A7`, undoing `A1`.
5. The text is empty; the colour is Ben's 6. The undo stack holds `A6`, the redo stack `A7`. The result says `A6` was
   passed over because of `B1`.

![Figure 1](figures/undo-pass-over.svg)

**Figure 1.** Ana's Ctrl-Z passes over her colour (its undo would overwrite Ben's 6) and undoes her typing beneath it.
The colour stays done and stays on her stack.

This holds even when Ana's set won. If Ben set the colour at the same time as Ana and lost, his value stands as a loser
(chapter 3), and Ana's undo would replace what stands, his loser with it. So her undo meets his set, and the unit is
passed over (`an_undo_meets_a_set_made_at_once_that_lost` in `tests/undo/work.rs`).

When every unit is passed over, nothing is made and `UndoError::Refused` names them all, top first.
`UndoError::Nothing` means only that the stack is empty.

**A unit passed over is still done.** This is the exception to "own later steps do not count": a unit beneath one
that was passed over is checked against it (D3071). Worked through
(`must_not_break_a_unit_beneath_one_passed_over_is_not_undone_through_it`):

1. Ana sets the name to 1 (`A1`). Then, in one step, she sets the name to 2 and the colour to 5 (`A2`).
2. Ben sets the colour to 6 (`B1`).
3. Ctrl-Z: `A2` meets `B1` on the colour, so it is passed over.
4. Next is `A1`, whose undo sets the name back to none. `A2` set the name after it and is still done. Undoing `A1`
   would overwrite `A2`'s name 2 while `A2` stands. So `A1` meets `A2`, and is passed over too.
5. Nothing is undone; the error names `A2` (because of `B1`) and `A1` (because of `A2`). The name stays 2.

**A unit someone else holds waits.** If a unit touches a part someone else's lock holds (chapter 8), the undo is not
passed over: it returns `UndoError::Held` and nothing beneath it is undone (D3065, D3071). A lock ends soon; passing
over it would reorder the user's undo for a lock that lasts a moment.

### Undo and branches

Stacks and the check are per branch (D3059). An undo on main is never refused by a step on Ben's offline branch, and
the other way round (`an_undo_on_main_and_an_undo_on_an_offline_branch_never_touch_each_other` in
`tests/undo/work.rs`); they meet, if at all, when merged, as losers or crossings. A branch restored from a checkpoint
holds, and so can undo, the steps before the checkpoint.

The undo of a step whose removal is held out of the branch (chapter 6) revives none of the ids that removal named: it
removed nothing there (D3072). The inverse is computed once, by the replica that makes the undo, and travels as the
undo step's payload. Test: `redoing_a_removal_held_out_of_the_branch_does_not_remove_what_it_crossed`.

### What is one unit

One step is one unit, and a step may hold many primitives (a batch is one unit). A lock session's whole result is one
step, so one unit; inside a live session, undo works on the locked text instead (chapter 9).

## Why this way

**Global undo.** Ctrl-Z reversing the document's last step would undo Ben's work from Ana's keyboard. Undo is per user
and opening (D3031, D3074).

**Re-insert instead of revive.** Undoing a delete by inserting the text again makes new dots. Anchors, marks and
proposals on the old characters would be lost, and Ben's insert after a deleted character would no longer stand next to
it. Reviving the tombstones keeps the old dots (D3031).

**A plain set of deletes per character.** Adding a delete and removing it on undo looks simpler. But a peer's step may
carry a revive of a delete that is not here yet; removing a delete that is not there
yet, then adding it, leaves the character hidden on one replica and visible on another. Deletes with revived marks
only ever add, so any order gives the same result (D3059).

**Positions in the footprint.** The Python predecessor refused an undo when a colleague typed inside or next to the
undone passage, because spans of positions met. With ids, an undo touches only its own characters, so those cases
vanish (`tests/footprint.rs` ports the predecessor's table; `e18-1-undo.md` lists which answers changed or vanished).

**Checking against every step the replica knows.** A step on another branch is not in this branch's content, so it
cannot be overwritten here. The check covers the undo's own branch only (D3031, amended; D3059).

**Blocking on a refused unit.** The first version stopped at a refused unit: Ctrl-Z did nothing until the colleague's
step went away. A refusal mostly lasts, though: the steps a unit had not seen only grow (even Ben undoing his own set
adds one more step it had not seen), so the user would be stuck. The owner chose to pass over instead (D3059 amended,
D3071).

**Keeping the stacks outside the history.** Local undo state would differ between replicas and be lost on opening.
Derived stacks are the same everywhere, and passing over needs no new step and no local state (D3059).

**Reviving a removal held out.** Before D3072, undoing a removal held out of the branch revived ids that were never
removed there, changing nothing visible; but its redo, having seen the work the removal had crossed, removed the row
and the colleague's work in it.

## Decisions and tests

- D3030: the footprint decides whether an undo meets a step.
- D3031: undo per user; tombstones revived.
- D3059: an undo names its step; deletes kept per character; stacks and checks per branch.
- D3065: an undo held by someone else's lock waits.
- D3071: a refused unit is passed over and stays done; supersedes D3059 in part (the exemption of own later steps).
- D3072: undoing a removal held out of the branch revives nothing; supersedes D3059 in part (that one inverse).
- D3074: undo is per author and opening, back to the opening's start; supersedes D3031 in part (per device).
- Tests: `tests/undo/main.rs`, `tests/undo/work.rs`, `tests/undo/skipping.rs`, `tests/undo/property.rs` (three authors
  undo everything, leaving the text empty, and redo it on every replica), `tests/footprint.rs`.
- Not built yet: snapshots carrying undo units (D3031, D3035); no snapshots exist so far (`e18-1-undo.md`).
