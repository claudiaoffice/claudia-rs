# 4 · History and causal order

## The problem

Steps travel between laptops in any order. A relay may pass some on before others; a laptop may get half of what
another has and the rest an hour later. Two things go wrong if a replica applies each step as it comes.

**A step before what it builds on.** Ana types "hi" (`A1`–`A2`), then a space after the "i" (`A3`), then "you" after
the space (`A4`–`A6`). Ben's laptop gets "you" first. It goes after `A3`, which is not there yet. Applying is total
(chapter 1), so the insert would change nothing, and "you" would be lost for good on Ben's laptop.

**Which of two steps came first.** Chapters 2 and 3 settled concurrent inserts and sets by a stamp that is "greater
than that of every step its author had seen". Something has to give steps such numbers without a shared clock, and
something has to tell "Ben had seen Ana's step" from "Ben made his at the same time".

## What the kernel does

### Parents: what the author had seen

The **history** is all the steps of a document. Each step names its **parents**: the steps at the frontier of what its
author had seen when they made it, its **heads** (D3029). A head is named by its last dot.

Worked through, with the steps of the problem and one of Ben's. The document's creating step is `N1` (chapter 5).

| Step    | Who | What               | Parents      | Lamport timestamp |
| ------- | --- | ------------------ | ------------ | ----------------- |
| `N1`    |     | creates the document | none       | 1                 |
| `A1`    | Ana | "hi"               | `N1`         | 2                 |
| `A3`    | Ana | " " after `A2`     | `A2`         | 3                 |
| `A4`    | Ana | "you" after `A3`   | `A3`         | 4                 |
| `B1`    | Ben | "!" after `A2`     | `A2`         | 3                 |
| `A7`    | Ana | "." after `A6`     | `A6`, `B1`   | 5                 |

Ben had received only Ana's "hi" when he typed "!", so his parent is `A2`. Ana had then made `A3` and `A4`, and
received `B1`, so her heads were `A6` and `B1`, and `A7` names both.

![Figure 1](figures/history-graph.svg)

**Figure 1.** The history of the table above. Each step points to its parents. `A3` and `B1` are concurrent: neither
had seen the other. `A7` came after both. Both laptops end with "hi! you.": Ben's "!" and Ana's " " both go after
`A2`, and Ben's stamp (3, Ben) is the greater (chapter 2).

Two steps are **concurrent** when neither had seen the other by its parents, directly or through other steps. That is
the meaning of "made at once" in every chapter of this handbook; it has nothing to do with the clock.

### The Lamport timestamp

A step's **Lamport timestamp** is one more than the greatest timestamp its replica has delivered (D3043). Since a step's
parents were delivered before it was made, its timestamp is greater than each parent's. A step has one timestamp,
however many dots it uses.

Its **stamp** is the timestamp and the opening id. Steps ordered by stamp give one order that every replica agrees on,
and in which every step comes after its parents. Where two concurrent steps compete for one place (chapter 2) or one
register (chapter 3), the greater stamp wins.

### The causal buffer: wait for what you build on

A received step is **delivered** (taken into the history, applied, passed on) only when every step it builds on is
here: it must be the next step of its opening, and each of its parents must be here. Until then it waits in the
**causal buffer**. Each delivery may free steps that waited for it.

Worked through on Ben's laptop, which has `N1` and gets Ana's three steps in reverse order:

1. `A4` ("you") arrives. Ben has no step of Ana's; `A4` is not the next one, so it waits. Buffer: `A4`.
2. `A3` (" ") arrives. Still not the next. Buffer: `A4`, `A3`.
3. `A1` ("hi") arrives. It is Ana's first step and its parent `N1` is here: delivered. That frees `A3`, which frees
   `A4`. Delivered, in order: `A1`, `A3`, `A4`. The buffer is empty and the text is "hi you".

![Figure 2](figures/causal-buffer.svg)

**Figure 2.** The three arrivals on Ben's laptop. A step waits until it is its opening's next and its parents are here;
one delivery can free several.

The test `a_step_received_before_its_parents_waits_in_the_causal_buffer` in `tests/history.rs` does exactly this (with
steps that are only their spans: 2, 1 and 3 dots).

### Dropping what waits, and the limits on a step

A device that sends steps that never become ready, such as steps after parents that never exist, would fill the
causal buffer for good. The kernel does not decide what to drop, as it knows no connection: it gives the program
`Replica::is_waiting` and `Replica::drop_waiting` (and `is_lock_waiting`, `drop_waiting_locks` for the lock stream's
own buffer, chapter 8). A step dropped was never stored or delivered, so the version vector still lacks it and another
device's catch-up offers it again; when it comes again, it is taken in as if for the first time. The document host
keeps which connection brought each waiting step and drops one connection's **buffer share** when it reaches 1,000
steps or 16 MiB, or when the connection closes (D3163, D3166).

Two limits hold for every step and lock entry, the same on every device (D3163): at most 4 MiB sealed
(`SEALED_LIMIT`) and at most 1,024 parents (`PARENTS_LIMIT`), both in `claudia_core::storage`. Other devices refuse a
step over them; so the kernel never makes one: `make`, `merge`, `undo`, a lock session's result, `claim` and `release`
fail with `Limit(OverLimit::Bytes(n))` or `Limit(OverLimit::Parents(n))`, the step not made and its counter free for
the next (D3078). Otherwise its maker would have a step no one takes, and every later step of the opening would wait
behind it everywhere. Reading a store does not check them: a store holds what this device delivered.

The tests are in `tests/limits/` (`waiting.rs`, `making.rs`).

Because one opening's steps always arrive in counter order, "is this dot here?" is one comparison. A step received
twice is delivered once. A step whose first dot is taken already is ignored whole.

### Version vectors: what a replica has, in one small value

A **version vector** says, for each opening, the greatest counter a replica has from it. After the table above, Ana's
replica has `{N: 1, Ana: 7, Ben: 1}`. Because counters have no gaps and steps are delivered in counter order, this
names every step the replica has.

Every opening that makes a step adds an entry, and a new opening starts at counter 1. Had Ana closed the document after
`A7` and opened it again to type one more step, `A'1`, her replica would have `{N: 1, Ana: 7, Ben: 1, Ana': 1}`. An
entry is 16 bytes: about 160 KB after 10,000 openings that changed something. An opening that only reads makes no dot
and adds nothing (D3074).

Version vectors are computed when needed, not stored in steps (D3029). Two replicas compare them to find what the
other is missing: the store reads "every step not in this version vector" (chapter 10). The protocol hands clients the
version vector as an opaque `version` string, compared only for equality (D3010).

### A refused step still counts

A step the rights check refused (chapter 1) is delivered like any other: it is in the history, the version vector and
the history's heads, it is passed on, and it moves the Lamport clock. Only its primitives are not applied (D3042). It is
no head of its branch, though: the next step made on the branch does not name it as a parent (chapter 5). Tests:
`a_refused_step_is_kept_and_passed_on_but_never_applied` and `a_refused_step_still_moves_the_lamport_clock` in
`tests/history.rs`.

What it inserted is there as inserted and deleted at once, so that what others wrote beside it, before it was refused, keeps
its place (D3197, `tests/refused_inserts.rs`).

### A cut-off: refused from some step on

When Ben is removed, his steps up to the last one Ana knew count, and what comes after is refused on every replica (D3197). The
kernel is given a `CutOff` that names that step for each of Ben's openings, and judges its history again. Say Ben typed " one"
and " more" after Ana's "Hello", and the cut-off names " one": the text is "Hello one", and " more" is kept and passed on
(`must_not_break_what_comes_after_a_cut_off_goes_and_the_rest_stays` in `tests/cut_offs.rs`). Several cut-offs are worked out
alike in any order, and a claim Ben had not released ends for good (D3268).

## Why this way

**Apply as it comes.** As the problem showed, an insert after a character that has not arrived would be lost. With the
causal buffer, an honest step's anchors are always here when it is applied.

**Order by the clock.** The time on a step is whole seconds from the author's laptop, which may be wrong by hours. It
is for people only and never orders anything (D3022). The Lamport timestamp needs no clock and always puts a step after
what its author had seen.

**A revision number.** The Python server numbered steps on main ("main:12"). With no server to hand out numbers, two
laptops would both make step 13. A version vector names what a replica has without anyone counting for everyone
(D3010).

**A version vector in every step.** It would tell at once whether one step had seen another, but it grows with the
number of openings that ever edited the document, on every step. Parents name only the heads, usually one or two
(D3029). Whether one step had seen another is a walk over parents, which stops at steps stamped before the one looked
for (chapter 5).

**A timestamp per character.** One per step is enough, since step chunks are ordered as wholes (D3043).

**Checking received timestamps.** A dishonest device could send a timestamp that is not above its parents'. Every
replica takes the same value, so replicas still agree; checking it comes with signatures in M9 (D3043).

**Hashes as parents.** Naming parents by hashes of their bytes would make a history tamper-evident. That comes with the
Merkle roots of the cryptography paper (M9), not through the parents (D3029).

**A limit on the causal buffer.** Built with sync, which offers a dropped step again (above; D3163, Taiga #1028).

## Decisions and tests

- D3010: a version instead of a revision.
- D3022: the time on a step is for people only.
- D3029: a step's parents are the heads its author had seen; version vectors computed when needed.
- D3042: a refused step is delivered and moves the clock.
- D3197, D3268: cut-offs.
- D3043: one Lamport timestamp per step; the stamp orders steps.
- D3074: the id in a dot and a stamp is an opening's, so a version vector has an entry per opening.
- D3163, D3078: waiting steps dropped by id; a step over the limits is never made.
- Tests: `tests/history.rs` (`a_new_step_names_the_heads_its_author_had_seen_as_parents`,
  `a_new_step_is_stamped_after_everything_its_author_had_seen`, `steps_are_ordered_by_lamport_timestamp_then_opening`,
  `a_step_received_before_its_parents_waits_in_the_causal_buffer`, `a_step_received_twice_is_delivered_once`),
  `tests/causal_delivery.rs` (property tests: a step's stamp is above its parents', the heads are the steps nothing
  follows, a history replays to itself).
