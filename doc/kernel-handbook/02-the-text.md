# 2 · The text

## The problem

Chapter 1 gave every character a dot, and an insert says "right after this character". Two questions are left.

**Two inserts at one place.** Ana and Ben both have "ab". Ana types "X" after "a". At the same time Ben types "Y" after
"a", and then "Z" after his "Y". Both "X" and "Y" go "right after `a`". Which comes first? Each laptop gets the other's
steps in a different order, yet both must end with the same text. And Ben's "YZ" was typed as one word; it must not
end up as "YXZ".

**A delete under an insert.** Ana has "hi". She deletes the "i". At the same time Ben types "!" after the "i". When
Ben's step arrives at Ana's laptop, the character it goes after is gone. Where does the "!" go?

## What the kernel does

### A text is a sequence of dots

A text is a **sequence**: its characters, each named by its dot, in an order every replica agrees on (D3044). A text
lives under a key, such as the document's body or the words of a table box (D3046).

The primitive `Insert { sequence, after, text }` puts the characters of `text` right after the character `after`, or at
the start when `after` is none. The characters of one insert stay together as one **step chunk**: consecutive dots of
one step.

### Deleted characters stay, as tombstones

`Delete` does not take a character out. It marks it deleted, and the sequence keeps it as an invisible **tombstone**.
Its dot is never used again. So in the second problem:

1. Ana's "hi" is `A1` `A2`.
2. Ana deletes `A2`, in step `A3`. On her laptop the "i" becomes a tombstone; the text shows "h".
3. Ben's "!" (`B1`, after `A2`) arrives. `A2` is still in the sequence, so the "!" goes right after it.
4. Ana's laptop shows "h!". Ben's laptop, which applies the delete after its own insert, shows "h!" too.

![Figure 1](figures/tombstone.svg)

**Figure 1.** Ana's deleted "i" (`A2`) is a tombstone: invisible, but still in the sequence. Ben's "!" was inserted
after it and keeps its place. Both laptops show "h!".

A tombstone also lets an undo bring a deleted character back with its old dot (chapter 7).

### Two inserts at one place: the later stamp first

Every step has a **stamp**: its Lamport timestamp and its opening id (chapter 4 explains the timestamp; for now it is a
number that is greater than that of every step its author had seen). All characters of a step chunk share their step's
stamp (D3043). Stamps are compared by timestamp first, then by opening id.

The rule for an insert is (D3033):

> Go to the character `after`. Then move right past every step chunk there whose stamp is greater than yours, and past
> what was inserted after those step chunks. Insert here.

In words: of the inserts at one place, the one with the greater stamp stands first, and each insert keeps what was
typed after it right behind it.

Worked through on the first problem. The document's creating step had timestamp 1 (chapter 5), so:

| Step | Who | What                | Dots      | Stamp    |
| ---- | --- | ------------------- | --------- | -------- |
| `A1` | Ana | "ab" at the start   | `A1` `A2` | (2, Ana) |
| `A3` | Ana | "X" after `A1`      | `A3`      | (3, Ana) |
| `B1` | Ben | "Y" after `A1`      | `B1`      | (3, Ben) |
| `B2` | Ben | "Z" after `B1`      | `B2`      | (4, Ben) |

Ana and Ben had both seen "ab" (timestamp 2), so both "X" and "Y" get timestamp 3. They tie, and the opening id decides.
In the examples Ben's opening id is the larger one, so (3, Ben) is greater than (3, Ana).

On Ana's laptop, in the order she sees the steps:

1. "X" after "a": the next step chunk is "b", (2, Ana), smaller than (3, Ana). Stop. Text: "aXb".
2. Ben's "Y" after "a": the next step chunk is "X", (3, Ana), smaller than (3, Ben). Stop. Text: "aYXb".
3. Ben's "Z" after "Y": the next step chunk is "X", (3, Ana), smaller than (4, Ben). Stop. Text: "aYZXb".

On Ben's laptop, in his order:

1. "Y" after "a": "b" is smaller. Text: "aYb".
2. "Z" after "Y": "b" is smaller. Text: "aYZb".
3. Ana's "X" after "a": the next step chunk is "Y", (3, Ben), greater than (3, Ana): move past it. Next is "Z", (4,
   Ben), inserted after "Y", also greater: move past. Next is "b", smaller. Stop. Text: "aYZXb".

![Figure 2](figures/concurrent-inserts.svg)

**Figure 2.** Ana's "X" and Ben's "Y" both go right after "a"; Ben then types "Z" after his "Y". Each laptop applies the
three inserts in a different order, and both end with "aYZXb": Ben's greater stamp puts "Y" first, and "Z" stays
behind "Y".

The order does not depend on the order of arrival, and Ben's word stays whole. This is the spike's worked example, kept
as the test `the_worked_example_of_the_spike` in `src/replication/sequence/tests.rs` (the test gives the "a" and the "b"
stamps of their own, which changes nothing here).

The same rule keeps whole words apart. In `two_people_typing_in_one_box_at_once_keep_both_words` (`tests/text.rs`), a
table box holds "[]"; Ana types "ana" and Ben types "ben" after the "[" at once; both laptops end with "[benana]". The
property test `words_typed_at_one_place_at_once_never_interleave` tries it with one keystroke per step, words of one to
five keys, and any order of delivery.

### Step chunks and the tree

A step's insert is one step chunk. A step chunk is split when someone types into its middle or deletes part of it, and
pieces join again when one continues the other. Typing in a lock session (chapter 9) makes a whole burst of typing one
step, so step chunks stay long.

The step chunks sit in a B+ tree. Each node counts the visible characters below it, so the kernel finds the dot at a
position, and the position of a dot, in one step per level of the tree (P2P design, decision 10). A screen needs
positions to draw; steps never carry them.

Two sequences are equal when they hold the same characters, tombstones included, in the same order, however they are
cut into step chunks. Step chunk boundaries depend on the order of arrival, so they cannot count.

### Ids instead of characters: rows and columns

A table's rows are a sequence too, of ids with no characters (`Sequence<()>`). `InsertIds` inserts a number of new
ids, which take the step's dots like characters; `DeleteIds` deletes them, again as tombstones. They are ordered,
deleted and kept by the same code (D3046). Deleting rows is a **removal**, which chapter 6 treats differently from
deleting characters.

## Why this way

**Positions instead of dots.** Chapter 1 showed how "insert at 2" goes wrong. Rewriting positions against each other
(operational transformation) is what a central server does. claudia's devices meet as equals, so the text names
characters, never places.

**Removing deleted characters for good.** Ben's "!" would then name a character that is not there. The kernel would
have to drop it (applying is total: an insert after a missing character changes nothing), and Ben's typing would be
lost. An undo of Ana's delete could only insert new characters with new dots, and everything attached to the old ones
(anchors, marks, proposals) would be lost with them.

**Ordering by time.** The time on a step is for people only (D3022). Clocks on laptops disagree, and a laptop with a
clock an hour fast would always win. The Lamport timestamp needs no clock.

**Another order at one place.** The greater-stamp-first rule is the one the spike and Weidner's Articulated use (RGA on
step chunks), and the kernel keeps it (D3033). One effect: what you insert after a character you see lands right after
it, in front of what was already there.

**A timestamp per character.** The spike gave each character its own timestamp but read only the first character's.
Step chunks are ordered as wholes, so one timestamp per step is enough (D3043).

**Fugue.** Fugue interleaves less than RGA when someone types backwards (each keystroke before the previous one).
Lock sessions mostly prevent that case: the typing of a session becomes one step chunk (D3033).

**Rows as a second kind of sequence.** One generic sequence serves both texts and id lists, so the subtle code
exists once (D3046).

## Decisions and tests

- D3033: concurrent inserts at one place: greater stamp first, step chunks never interleave.
- D3043: one Lamport timestamp per step, shared by its characters.
- D3044: a replica applies the primitives; inserts take the step's dots in order; applying is total.
- D3046: texts and id lists are sequences, named by keys.
- D3074: the id in a stamp is an opening id; read it so where D3033 and D3043 say device.
- Tests: `src/replication/sequence/tests.rs` (`the_worked_example_of_the_spike`,
  `a_deleted_character_still_anchors_inserts`, `concurrent_inserts_at_one_place_are_ordered_alike_in_either_order`),
  `tests/text.rs` (`two_people_typing_in_one_box_at_once_keep_both_words`,
  `words_typed_at_one_place_at_once_never_interleave`), `tests/registers_and_id_sequences.rs`
  (`rows_take_the_steps_dots_and_are_deleted_like_characters`).
