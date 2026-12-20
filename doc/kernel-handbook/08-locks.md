# 8 · Locks and pending steps

## The problem

A **lock** is a part of a document a user holds for a while, so that nobody else changes it there (glossary). Ana is
typing in "lo wo" of "hello world", so her laptop claims those five characters. Ben's laptop learns of the claim and
will refuse him to type there. So far, easy.

The hard case is the one nobody could prevent. Ben types "X" after "hello", inside Ana's part, a moment before the
claim reaches him, or while he is offline. His laptop did not know; nothing refused him. What should every replica
do with his "X"?

- **Refuse it on receipt.** Replicas that got the claim first would refuse it; replicas that got the "X" first would
  have applied it. They would differ for good (chapter 1).
- **Apply it.** Ana's text changes under her fingers, which the lock was there to prevent.

And a second race: Ana and Ben claim overlapping parts at the same moment. Who holds the overlap?

## What the kernel does

### Claims and releases: a stream of their own

A claim and its release are **entries** of the **lock stream**, beside the history and never part of it (D3032,
D3060). An entry has an id (a dot on a counter of its own, so step counters keep no gaps), its author, its time, its
parents (the heads of the branch it was made on) and a Lamport timestamp on the same clock as steps. Making or
receiving an entry raises that clock, so a step made after a release is stamped after it.

Entries are delivered like steps: in order per opening, after the steps they follow, a release after its claim. Each
is stored before it is delivered or sent (chapter 10). They are never content.

A claim names no branch. It covers the branch of its first parent (D3061). A branch restored from a checkpoint and not
started yet takes no claim: nobody else can be on it.

### Of two claims at once, the earlier stamp wins

Two claims on one branch that hold a common id are decided pairwise (D3062): a claim **loses** to one of another
claimant that holds an id it holds, has the smaller stamp (Lamport timestamp, then opening id), and was not released
before it was made. A claim that lost holds nothing.

Worked through (`of_two_claims_at_once_the_smaller_stamp_wins_on_every_replica` in `tests/locks/main.rs`): both have
"hello world". Ana claims "lo wo"; Ben claims "worl" at the same moment. Both claims are stamped 3, and they share
"wo". Ana's opening id is the smaller, so on both laptops Ana's claim holds and Ben's lost.

Note the direction: for inserts and sets the greater stamp wins (chapters 2 and 3), for claims the smaller. A later
insert lands first and a later set wins, but the earlier claim holds, as the P2P design says (decision 24).

A claimant (one author in one opening) never beats their own claims. When a lock is handed over to a new session before
the old one's release, the new claim keeps holding
(`a_lock_handed_over_to_a_new_session_before_the_old_release_keeps_holding`).

### What a step touches

A step touches a held id when its footprint writes in, needs or removes it (chapter 6), or when one of its **places**
is that id: the character an insert goes after, the characters a delete or revive names (D3064). So typing right after
a held character touches the lock. An insert at the very start of a text goes after nothing, and touches only a claim
of the thing whose text it is.

### Where the step is made: refused

The kernel refuses a step that touches a held part on the device where it is made (D3065). `make`, `make_on`, `merge`,
`undo`, `redo`, `claim` and `begin_session` check the claims this replica knows on the branch: another claimant's, not
lost, not released, and no older than the longest session time (D3069). One held id refuses the whole step. The error
names the claim: `MakeError::Held { claim }`.

Worked through (`my_own_program_refuses_a_held_part` in `tests/locks/refusal.rs`). Ben's laptop knows Ana's claim on
"lo wo". Ben tries to type "X" after the "o", to delete the " ", to set a register of the "o", and to claim "orl":
each is refused with `Held`, and nothing is made. Outside the part he edits freely.

A claim older than the longest session time stops blocking: with that time at 60 seconds and Ana's claim made at time
0, Ben's step is refused at 60 and allowed at 61 (`an_expired_lock_stops_blocking`). Being present somewhere, with no
claim, never blocks anyone.

### Where nobody knew: pending

A step that touched a held part without knowing the claim is **pending** (glossary; D3063). It is decided from the
steps and the lock stream alone, the same on every replica. A step made on a branch is pending behind a claim when:

- the claim covers the branch and did not lose;
- it holds an id the step touches;
- it is not the step's own claimant's (author and opening);
- the claim had not seen the step by its parents;
- and the claim's release is not here, or the step is stamped at or before it.

Without the release, the step is **hidden**: not applied, no head, and it passes on nothing it had seen. So no step
made later may name its characters: one that does is refused, and a lock session's result goes around them (chapter 9,
Taiga #1115). An undo of a hidden step waits for the release. When the
release comes, the step counts as made **after** it: its sets stand at the release's timestamp plus one. Its text
keeps its own timestamp, since text merges by ids.

Worked through on the problem (`a_crossing_step_is_pending_on_every_replica_until_the_release` in
`tests/locks/pending.rs`):

1. Both have "hello world" (Ana's step, stamped 2). Ana claims "lo wo", stamped 3.
2. Ben, who has not received the claim, types "X" after the "o" of "hello". His step is stamped 3.
3. Ana's laptop receives the "X". Her claim covers main, holds the "o" the "X" goes after, is not Ben's, and had not
   seen his step. The step is hidden: Ana still sees "hello world".
4. Ben's laptop receives the claim. The same rule hides his own "X" on his own laptop: "hello world".
5. Carl's laptop, which gets everything, hides it too.
6. Ana releases, stamped 4. On every laptop the "X" shows: "helloX world". It counts as made at 5. Each replica's main
   lists the step as pending after Ana's claim, so both can be told.

![Figure 1](figures/pending-step.svg)

**Figure 1.** Ben's "X" goes after a character Ana holds, made before he knew of her claim. Every replica hides it
until her release, then shows it as made right after the release.

Where the step arrives before the claim, the replica shows it, and hides it when the claim comes
(`a_pending_step_waits_also_where_it_arrives_before_the_claim`). The protocol tells the window: a step's answer says
`waiting: true`, and events say when it waited and when it was let through (D3012).

**Pending sets count after the release.** In
`a_pending_set_counts_as_made_after_the_release_and_wins_over_the_claimants` Ana claims a thing; Ben, not knowing, sets
its colour to 2 (stamped 3); Ana then sets it to 1 (stamped 4). Without the lock, Ana's later stamp would win. With it,
Ben's set is pending, and once Ana releases, it stands at the release's timestamp plus one, after hers: the colour is 2.
Ana chose to lock and let go; Ben's set, made in good faith, comes after.

**Not pending:** the claimant's own steps, steps the claim had seen, steps made after the release, steps the rights
check refused, and anything behind a claim that lost.

**Merges are judged whole.** A merge touches what it brings in. If any of it is held, only the merge is pending, as
one; the steps it brings in are not judged on their own (`only_the_merge_is_pending_not_the_steps_it_brings_in`).

When a claim or a release is delivered, the branch views whose judgement it changes are made again from the history; a
step alone never changes how an earlier step is judged.

### What the author sees of a hidden step

A hidden step is hidden from everyone, its author included: the branch view does not apply it on any replica. But
the author's windows drew those words when they were typed, and they keep drawing them, marked as waiting, until the
release (glossary: pending step; D3120). The kernel gives the document host the branch's text as one author sees it,
`Replica::author_branch_view` (D3075): the author's own hidden steps shown, everyone else's hidden as before.

Worked through (`an_authors_hidden_words_stand_where_the_release_puts_them` in `tests/locks/author_branch_view.rs`):

1. Both have "hello world". Ana and Ben each begin a lock session on "lo w" at once, and each laptop receives the
   other's claim. Both are stamped 3; Ana's laptop has the smaller id, so her claim wins and his loses (D3062).
2. Ben types " red" after "lo". His host ends the session at once, since his claim lost; its result is hidden behind
   Ana's claim. His branch reads "hello world", and his window still shows " red", waiting.
3. Ana types " big" at the same place and lets go. Ben's laptop receives her " big" before her release.
4. Ben's branch reads "hello big world". His view reads "hello red big world": his " red" stands where it will stand
   once Ana's release comes, and `hidden_step_of` names his step for each of its four characters, so that the window
   marks them. Ana's view on Ben's laptop hides " red", as the branch does.
5. Ana's release reaches Ben's laptop. His branch reads "hello red big world", as his view did: nothing in his window
   moves.

The view is made by the branch view's own code, with the author's hidden steps taken as shown. That is what the
branch does with them once released, since text keeps each step's own timestamp. Sets do not, so the view gives texts
only. It is made only while the author has a hidden step there, and never kept.

**By the user, not the opening.** Ana sees her waiting words on every device and after reopening. One exception: a
step hidden behind a claim of the replica itself is not shown there. Ana's laptop types "X" inside the words her
desktop's live session holds. The desktop's claim hides the "X", since D3063 exempts only the claimant on its own
device. Her laptop's view shows the "X"; her desktop's does not, since its session shows those words
(`a_step_hidden_behind_this_replicas_own_claim_is_not_shown`). That holds also when another claim hides the step
too: the desktop's view leaves it out until its own claim is released
(`a_step_hidden_also_behind_this_replicas_own_claim_is_not_shown`).

**What is marked.** `hidden_step_of` names the hidden step a character waits with: the step that typed it, revived
it (Ben's undo of a delete, `an_authors_hidden_revive_marks_what_it_shows`) or brought it in (a merge,
`an_authors_hidden_merge_brings_in_what_it_had_seen`). A hidden delete leaves nothing to mark: those characters are
simply gone from the author's view.

**A step made on top of a hidden step waits with it** (Taiga #1116; proposed, D3063). Ana claims "lo wo"; Ben, not
knowing it, types "X" after "hello"; Carl receives the "X" before the claim and types "Y" after it. When the claim
reaches Carl, the "X" is hidden. The "Y" touches nothing Ana holds, yet it has the "X" among its parents, so it is
hidden with it, behind her claim, on every replica: pending, no head, and nothing is built on it until the release.
Carl's view shows "XY", both marked as waiting with his step, since his window drew them; Ben's view shows his "X"
only. After the release both show everywhere, and only the "X" counts as made after it
(`must_not_break_a_step_made_on_a_hidden_step_waits_with_it_on_every_replica` in `tests/locks/built_on_hidden.rs`).
A step with the "X" in its past waits even when it names nothing of it, such as a set elsewhere
(`a_step_after_a_hidden_one_waits_with_it_though_it_touches_nothing_held`): no head then has a hidden step in its
past, so a removal made later never counts as having seen what its author never saw applied.

**Building on it waits.** The branch does not hold a shown hidden step, so the author cannot undo it yet
(`UndoError::Held`), nor type next to or delete one of its characters (`MakeError::NotFound`, Taiga #1115).

### Two releases of one claim

A claim may be released twice at once: by its claimant and by an owner, or by its author in two openings. The release
with the smaller stamp counts, on every replica, for pending steps and for pruning (D3070).

### Pruning the lock stream

Claims pile up: every lock session makes one. A released claim is **pruned** when (D3032, D3066):

- every member device has acknowledged a version that contains the release (an `Acknowledged`: its step and lock
  version vectors, taken at once);
- this replica has every step and lock entry any member acknowledged;
- the claim made no step pending (such a claim is kept for good, since replaying the history needs it to place the
  pending step);
- and it beats no claim that is kept.

Before deleting entries, the store writes a **floor**: the lock version vector and the greatest timestamp. A pruned
entry is then never taken in again, no id is used twice, and no step is stamped at or before a pruned release, also
after opening again. Tests: `tests/locks/pruning.rs`.

## Why this way

**A lock version vector in every step.** It would say exactly whether a step's author had seen a claim. It changes the
step format, and it breaks once claims are pruned. Judging by parents and stamps needs neither; a step that knew of the
claim and ignored it is pending too, as a dishonest one should be (D3063).

**Writing each pending step's place into the history.** Replicas could write different ones. The place follows from
the release's stamp, which every replica has (D3032).

**Keeping every claim forever.** Thousands over a document's life. Pruning keeps only what replay needs (D3032, D3066).

**A claim covering every branch that holds its parents.** It would also cover branches merged or restored later, which
the claimant never saw (D3061).

**The first release to arrive counts.** It made pending steps count at different timestamps on different replicas; the
smaller stamp is the same everywhere (D3070).

**Judging the steps a merge brings in by their own stamps.** Once a replica prunes, that diverges; judging the merge as
a whole does not. And a hidden step must be no head, or a removal made there would "have seen" it and cross nothing
(D3063, Fable's findings).

**Leaving the refusal to each app.** An app could forget it. The kernel checks in the one path every step takes
(`make_after`), so no app can (D3065).

## Decisions and tests

- D3012: waiting is not an error; the protocol carries `waiting`.
- D3030: the footprint answers whether a step touches held ids.
- D3032: lock claims are kept in a stream of their own and pruned.
- D3060: claims and releases are entries of a stream on the history's clock.
- D3061: a claim covers the branch of its first parent.
- D3062: of two claims at once, the smaller stamp wins.
- D3063: a pending step is decided from the steps and the lock stream alone.
- D3064: what a step touches includes its places.
- D3065: the kernel refuses a held part where a step is made.
- D3066: a released claim is pruned when every member acknowledged it; the floor.
- D3069: the longest session time also bounds how long a claim refuses (chapter 9).
- D3070: of two releases of one claim, the smaller stamp counts.
- D3074: a claimant is an author in one opening; the same author in a later opening is another claimant.
- Tests: `tests/locks/main.rs`, `tests/locks/refusal.rs`, `tests/locks/pending.rs`, `tests/locks/pruning.rs`; the
  convergence harness claims, releases and prunes, and checks pending steps on every branch of every replica.
