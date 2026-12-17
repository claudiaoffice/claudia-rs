# 5 · The creating step, branches and main

## The problem

So far every step went into one history that all replicas share. Three things need more.

**A document needs a name and a beginning.** When Ana clicks "New document", her laptop makes a document; Ben's gets
it later. Every later step must belong to *this* document, and if Ben's laptop is ever handed the first step of
another document, it must not mix the two.

**Going back.** Ana typed "ab", set a checkpoint, then typed "cd". She wants the document as it was at the checkpoint,
without losing "cd", and keeps typing there: "x", then "y". Where do "x" and "y" go, and what does every replica show
for "main" and for her new path?

**Working cut off.** Ana types on a train with no connection. Ben goes on typing in the office. When Ana is back, should
her work flow into main as if nothing happened? The glossary says it becomes a branch *if the others went on
meanwhile*. If nobody did, there is nothing to decide.

## What the kernel does

### The creating step names the document and main

"New document" on one device makes the **creating step**: a step after nothing (no parents) whose `branch` is its own
id (D3055). Its id names main on every replica, and, in the kernel, the document.

```
let mut ana = Replica::new(ana_opening);
ana.create(ana_author, time, primitives, &rights)   // the creating step
```

What it holds is the app's: for a compose, the insert of the first paragraph break into the body, so that a new
document holds one empty paragraph (chapter 11). The kernel inserts nothing itself.

Every other replica starts empty and receives the creating step first. A step after nothing is delivered only as the
creating step of an empty history; every other step comes after it.

Worked through:

1. Ana's laptop makes the creating step `A1`, holding the first paragraph break. Main is named `A1`.
2. Ana types "a" (`A2`). Its parent is `A1`, its branch `A1`.
3. Ben's empty laptop is handed `A2` first. It waits in the causal buffer: its parent is not here.
4. `A1` arrives. It is a creating step and the history is empty, so it is delivered; it frees `A2`. Ben has the same
   document, and main is `A1` there too.
5. Someone hands Ben's laptop the creating step of another document. It is a step after nothing, but Ben's history is
   not empty, so it waits forever and never mixes in.

Tests: `steps_that_arrive_before_the_creating_step_wait_for_it` and `a_second_documents_creating_step_never_mixes_in` in
`tests/creating_step.rs`. A replica refuses to make anything before it has a document (`MakeError::NoDocument`), and
refuses a second `create` while it has a document or is receiving one (`MakeError::HasDocument`).

In the other chapters' examples the document was created on a device of its own, with a creating step `N1` that holds
nothing, as the tests do (`tests/document/mod.rs`). That keeps Ana's and Ben's dots counting from 1.

### One document in two files

A replica can also reach another device as a file (glossary, *Device*). Worked through, in Figure 1:

1. Ana creates a document on her laptop, in a.claudia: its creating step `A1` names it. She is its owner, and adds
   Ben to its list of people as an editor: a user named "ben", with a password she chooses.
2. She mails Ben b.claudia, holding what her replica holds: `A1`.
3. Ben opens b.claudia as the user "ben". His program draws a new opening id, `B` (D3074), so his first step is
   `B1`. Ana goes on in a.claudia: `A2`.
4. Both files name the document `A1`. When the two replicas meet, they pass each other their steps: a.claudia gets
   `B1`, b.claudia gets `A2`, and both hold the same history. A replica handed the creating step of another document
   never mixes it in (step 5 above). Whether `A2` and `B1` stay on main or one of them is on a branch is the host's
   ("Work done cut off", below).

![Figure 1](figures/two-files.svg)

**Figure 1.** One document in two files. Both name the document by its creating step `A1`. Ana goes on in a.claudia
in her opening `A`, Ben in b.claudia in his opening `B`, so their steps never share a dot.

"Ana" and "Ben" are names the two users chose; with its password, a user's name stands for the keys the password
unlocks (glossary, *User*). The kernel knows neither names nor passwords: a step carries its author's id, and sealing
with those keys comes with M9 (chapter 10).

No id travels with the file, because no id outlives its opening. Had b.claudia carried Ana's id `A` for Ben to go on
counting under, his first step would have been a second `A2`, and the two replicas would never agree again (chapter
1, "One id per device and document"). Ben's opening draws its own id, so it can never reuse Ana's; nor can Ana's own
next opening of a.claudia, whose steps are `A'1`, `A'2`, and so on. The program need not tell a file it was handed
from one of its own. What must still stay behind is the program's list of its openings that did not close cleanly
(chapter 9); files that travel come with M9 (D3074).

### Every step names its branch

A **branch** is one path through the history. Every step carries `branch`: the id of the first step of the branch it
was made on (D3036, D3055). On main that is the creating step's id. A step that starts a branch names its own id; its
parents say where the branch starts.

The kernel speaks of a branch in three ways (D3057):

| `Branch`       | Means                                                                                     |
| -------------- | ----------------------------------------------------------------------------------------- |
| `Main`         | Main; also `Id` of the creating step                                                      |
| `Id(dot)`      | The branch whose first step is `dot`: the steps made on it, and what they had seen        |
| `From(heads)`  | A branch not started yet: what these heads had seen. A restored checkpoint is one          |

A branch **holds** the steps made on it and every step they had seen by their parents (D3056). Its content is what
those steps make, applied in the order the replica delivered them. Its heads are the parents of the next step made on
it. A refused step, and a step hidden behind a lock (chapter 8), is no head of its branch, so the next step does not
come after it.

### Restoring a checkpoint

A **checkpoint** is a set of heads (D3057). Restoring it is reading `Branch::From(heads)`, which makes no step. The
first step made on it starts a branch named by that step's id.

Worked through, as in the figure:

1. On main Ana types "ab" (`A1`–`A2`). The checkpoint is main's heads: `{A2}`.
2. She types "cd" (`A3`–`A4`). Main reads "abcd".
3. She reads `Branch::From({A2})`: "ab". Nothing was made; the history still has three steps.
4. She types "x" there. The step is `A5`, its parents `{A2}`, its branch `A5`: it starts branch `A5`, which reads "abx".
5. She types "y" on branch `A5` (`A6`). It reads "abxy". Main still reads "abcd".

![Figure 2](figures/branches.svg)

**Figure 2.** Main holds the creating step, "ab" and "cd". Restoring the checkpoint after "ab" makes no step. The first
step made there, `A5`, starts a branch named by its own id; the branch holds what `A5` and `A6` had seen, and reads
"abxy".

Tests: `restoring_a_checkpoint_shows_what_it_had_seen_and_makes_no_step` and
`the_first_step_on_a_restored_checkpoint_starts_a_branch_named_by_it` in `tests/branches.rs`.

### Switching is the host's

Which branch each person is on is not in the kernel: switching makes no step, and the host keeps it (D3057).
`Replica::make` makes a step on main, `make_on` on a branch the host names, and `branch` reads one. A replica keeps
main's content up to date as steps come, and another branch's from the first time it is read or made on (D3056).

### What a step had seen: its parents, not its opening

A branch holds what its steps had seen *by their parents*. An opening's previous step does not count, because the
opening may have made it on another branch (D3056).

Worked through, going on from step 4 of the restore, when the branch reads "abx": Ana switches back and forth on one
laptop. She types "0" on main, "y" on the branch, "1" on main, "y" on the branch, "2" on main, "y" on the branch. Her
counters run on across both branches, but main ends "abcd012" and the branch "abxyyy". Her step "1" on main follows
her first "y" in her opening, yet main does not hold that "y": the parents of "1" name only main's heads. The test is
`switching_back_and_forth_loses_nothing_and_changes_no_id` in `tests/branches.rs`.

### Work done cut off

The kernel cannot tell a laptop without a connection from one with a slow link; the host can. It puts work done without
a connection on `Branch::From(main's heads)`, which becomes `Id(first step)` once that step is made (D3027). When the
laptop meets the others again, after receiving what they have, the host asks `went_on(offline, Main)`: does main hold
steps the offline branch has not seen?

Worked through, both ways
(`a_replica_that_was_offline_merges_its_work_back_as_a_branch_or_joins_main_when_nobody_else_went_on` in
`tests/branches.rs`):

1. Ana and Ben both have "ab". Ana goes offline and types "x" on her offline branch: it reads "abx".
2. *Ben went on:* he typed "y" on main. Back online, Ana receives it. `went_on` says yes: main reads "aby", the branch
   "abx". The branch is one to offer for merging (until the offer exists in the window, the slice merges it at once,
   as a stand-in).
3. *Nobody went on:* `went_on` says no. One merge step brings the work into main as it is: main then holds what the
   branch holds and nothing else.

![Figure 3](figures/cut-off-work.svg)

**Figure 3.** The first way, with dots: "ab" is Ana's step `A1` (dots `A1`–`A2`); her "x" on the train is `A3` and
starts branch `A3`; Ben's "y" is `B1`, on main. After they meet, both replicas hold all four steps and read alike.

Merging is chapter 6.

## Why this way

**Branches named by counting.** In Python a restore made a branch named `restore-N`, counting up. Two devices restoring
at once both make `restore-4`. A branch named by the dot of its first step is unique without anyone counting (D3036).

**No step that names the document.** The first version of branches had no creating step: several devices started from
empty, and main was named by nothing. A document then has no stable name for syncing, for invitations or for its store,
and no place for the first rights of whoever made it (M9). The creating step gives one (D3055).

**The kernel writes the first paragraph break.** It would put an app's key into the kernel, which knows no app (D3046),
and chapter 11 shows it would not even stay first. The app's primitives go into the creating step instead (D3055).

**The past as a version vector.** "Everything this step's opening had made" includes the opening's own earlier steps.
Then Ana's "1" on main would have "seen" her "y" on the branch. Worse: a removal on main that had not seen her work on
the branch would count as having seen it, and a later merge would hide her work from a removal that never knew it
(Fable's finding during review; chapter 6). The parents are what the author saw on that branch (D3056).

**A new opening id per branch.** That would make version vectors exact again, but a replica would make steps under
several ids and would have to find them again after opening (D3056).

**The active branch in the replica.** It would not survive opening, so the host would keep it anyway, and the replica
would be a second source of it (D3057).

**Every lost connection a branch.** A branch per dropped link would follow every blip of a train's Wi-Fi. The host
decides when work is offline work, and the kernel answers only whether the others went on (D3027).

**Replaying a branch on every read.** Linear in the history each time. Views are kept up step by step instead, and
made again from the steps only when a removal turns out to cross work after it was applied (chapter 6, D3056).

## Decisions and tests

- D3027: offline work becomes a branch only if others went on.
- D3036: branches in the history; a branch's id is its first step's dot.
- D3055: a step names its branch; main is named by the creating step.
- D3056: a branch holds what its steps had seen by their parents.
- D3057: the host keeps which branch each person is on; a restore is a branch from heads.
- D3074: a new id at every opening, so a replica's file can travel without its ids.
- Tests: `tests/creating_step.rs`, `tests/branches.rs`; the convergence harness (`tests/convergence/`) checks that
  every replica holds the same branches, kept up step by step or made at once.
