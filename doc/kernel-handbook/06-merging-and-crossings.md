# 6 · Merging and crossed removals

## The problem

**Bringing a branch back.** Chapter 5 left Ana with an offline branch that reads "abx" while main reads "aby". Someone
decides to take her work into main. That must be one thing that happens, at one point in the history, the same on
every replica.

**Removing what someone is working in.** Ana and Ben share a table with two rows. Ana deletes the first row. At the
same moment Ben, who has not seen that, types 5 into a cell of the first row. Every rule so far lets both steps apply:
the row goes, and Ben's 5 sits in a register of a row nobody can see. Ben's work is lost without anyone deciding so.
The P2P design calls this a removal that **crosses** someone's work (decision 14), and says that no work is lost
silently (decision 12).

Text has the same shape, and the opposite answer. Ana joins two paragraphs (deletes the break between them) while Ben
sets the second paragraph's style. Should an ordinary Backspace send anything to a branch?

## What the kernel does

### A merge is one step

A **merge** is one step on the branch merged into, whose parents include the heads of the branches merged
(D3036, D3055). It brings in, in the order the replica delivered them, every step it had seen that the target did not
hold yet (D3056). It may carry primitives of its own, like any step.

Worked through on the offline work of chapter 5 (`offline_work_on_a_branch_is_merged_by_one_step_when_others_went_on`
in `tests/branches.rs`):

1. Main reads "aby"; Ana's offline branch reads "abx". Main's head is Ben's "y"; the branch's head is Ana's "x".
2. Ana calls `merge` onto main with her branch. The kernel makes one step on main whose parents are both heads.
3. Main now holds "x" too. Both "x" and "y" went after "b" at timestamp 3, and Ben's stamp is the greater (chapter 2),
   so main reads "abyx" on every replica. (The test accepts either order; it checks that both letters stay and that
   both replicas agree.) The branch itself is left as it was, still reading "abx": a branch merged stays
   (D3036).

A merge is checked like every step: it waits for locks on what it touches (chapter 8), and a merge the rights check
refuses brings nothing in (`a_refused_merge_brings_nothing_in`).

### Footprints: what a step uses and removes

To see a crossing, the kernel needs to know what each step touches. It computes a **footprint** from a step's
primitives alone (D3030, D3058):

| Part      | What                                                                                 |
| --------- | ------------------------------------------------------------------------------------ |
| writes    | The thing of every key the step changes: box `A1` for a set of its colour            |
| needs     | Every id the step sets as a value: the style a paragraph is given, a group it is put in |
| removes   | The ids of its `DeleteIds`: the rows or columns it deletes                           |

Deleting characters removes nothing (D3034). Inserting after a deleted id needs nothing: the insert stays visible
(chapter 2). The same footprint serves undo (chapter 7) and locks (chapter 8).

### A crossing is held out of the branch

A removal R **crosses** a step T when (D3058):

- both are on the branch, and neither was refused;
- neither had seen the other by their parents (chapter 5);
- R removes a thing T writes in or needs, and T does not remove it itself.

Every replica computes this alike, over the steps a branch holds. On that branch, R's `DeleteIds` are **held out**:
the row stays. The rest of R applies. R goes to a branch of its own, `Branch::after(R)`, which holds R's past and R,
whole. The branch lists the **crossing** (R and the steps it crossed), as a register lists its losers: both authors are
to be told.

Worked through on the table (`a_row_removed_while_someone_writes_in_it_stays_and_the_removal_goes_to_a_branch` in
`tests/crossed_removals.rs`):

1. Ana inserts two rows, `A1` and `A2`, in step `A1`. Ben has them.
2. Ana removes row `A1` (step `A3`). On her laptop the table has one row.
3. Ben sets the cell of row `A1` to 5 (step `B1`). Its footprint writes `A1`.
4. They exchange steps. On Ana's laptop `B1` arrives after her removal was applied. `A3` and `B1` are concurrent, and
   `A3` removes what `B1` writes in: a crossing. Main's content is made again from its steps, with `A3`'s removal held
   out. Two rows, and the 5.
5. On Ben's laptop `A3` arrives after his set. The same rule holds it out at once. Two rows, and the 5.
6. On both, main lists the crossing `A3` → `{B1}`, and `Branch::after(A3)` reads one row and no 5.

![Figure 1](figures/crossing.svg)

**Figure 1.** Ana's removal of row `A1` and Ben's 5 in that row were made at once. Main keeps both rows and the 5,
holding the removal out; the branch after the removal holds Ana's removal whole, with one row. Both are told.

Once crossed, always crossed: T counts whether or not its own removals are held out, so arriving steps never undo a
crossing. Later steps that had seen R stay where they were made: Ana's 5 in the *second* row, made after her removal,
stays (`later_steps_that_saw_the_removal_stay_where_they_were_made`).

Some removals cross nothing (all in `tests/crossed_removals.rs`):

- A removal made after seeing Ben's 5 crosses nothing; Ana saw the work and removed it anyway
  (`a_removal_that_saw_the_work_crosses_nothing`).
- Two removals of one row at once cross nothing (`two_removals_of_one_row_at_once_cross_nothing`).
- Work the rights check refused is no work (`work_that_was_refused_is_not_crossed`).

### Bringing a removal back: repeat it

To take Ana's removal into main after all, one merges `Branch::after(A3)` into main and repeats the removal in the
merge step's primitives. The merge step had seen Ben's 5, so its removal crosses nothing, and the row goes. The P2P
design's reason: a removal is easy to repeat (decision 14). Test: `a_removal_is_merged_by_repeating_it_after_the_work`.

### Characters and properties: no branch

**Joining paragraphs** deletes a paragraph break, which is deleting a character, not a removal (D3034). If Ben set the
second paragraph's style at the same time, his set stays on the break's tombstone, in the history; the joined paragraph
takes the first paragraph's properties, and undoing the join revives the break with Ben's style on it. Nothing is lost,
so nothing goes to a branch. The same holds for a mark set inside text that is deleted.
Test: `joining_paragraphs_while_someone_sets_one_is_no_crossing`.

**Two sets of one property** at once are settled by the later stamp, with a loser (chapter 3), never by a branch
(D3037).

## Why this way

**Let the removal win.** Ben's 5 would vanish and nobody would know. That is the loss decision 12 rules out.

**Let the work win, silently.** Ana's removal would not happen, and she would not know why the row is back. The
crossing names both, so both can be told; the removal waits on a branch, ready to repeat.

**Hold out all of R.** R may also insert characters or rows in the same step, and later steps may insert after them.
Holding out R's inserts would drop those later inserts too, since an insert after an id that is not here is passed
over. So only `DeleteIds` are held out (D3058).

**Every deleted character a removal.** Read literally, decision 14 would make an ordinary Backspace that joins two
paragraphs a branch whenever someone set a property there, right in the first milestone's typing. A tombstone that undo
can revive counts as kept (D3034).

**The removal's branch named by R's id.** If R itself started a branch (say, a restore), that is the branch R is held
out of once main is merged into it. `Branch::after(R)` holds R's past and R, so no work R had not seen can enter it,
and nothing crosses R there (D3058; `a_removal_crossed_on_the_branch_it_started_is_held_by_the_branch_from_it`).

**The past as the device's steps.** Ana writes in row `A1` on a restored branch, then removes row `A1` on main, then
merges the branch. Her removal had not seen the writing by its parents, though her device made it first. Counted by
device, the merge would hide her own work from her removal. Counted by parents, the removal is held out
(`a_merge_that_brings_in_work_a_removal_had_not_seen_holds_the_removal_out`; D3056).

**Scanning the whole history for crossings.** A footprint index finds the steps that use or remove a thing, so finding
a crossing costs the steps on that thing, not the history (D3058).

## Decisions and tests

- D3030: one footprint per step is the kernel's conflict vocabulary.
- D3034: joining paragraphs is not a removal that crosses work.
- D3036: a merge is one step; a crossed removal is held out and put on a branch of its own.
- D3037: the same property set twice at once: no branch.
- D3056: a branch holds what its steps had seen by their parents.
- D3058: a removal is a delete of ids; one that crosses work is held out of the branch.
- Tests: `tests/crossed_removals.rs`, `tests/branches.rs`; the convergence harness's second property
  (`replicas_that_remove_rows_while_others_write_in_them_end_identical`) makes crossings frequent.
