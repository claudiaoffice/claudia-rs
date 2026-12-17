# 3 · Registers, lists and holders

## The problem

Not everything in a document is text. A paragraph has a style, a box has a colour, a slide has a place in its deck,
an object sits inside a group. Each of these is one value, and two people can set it at once.

Ana makes a box red. At the same moment Ben, who has not seen her step, makes it blue. Both laptops must show the
same colour once they meet. Whoever lost should be told, so they can look. And if Ana sets the colour while Ben sets
the box's *size*, nobody lost anything: both values should simply stand.

## What the kernel does

### A register per property of a thing

A **register** holds one value: the colour of box `A1`, the style of paragraph `A7`, the title of the document. A
register is named by a **key**: a property (a string the kernel never reads, such as `"colour"`) and the thing it
belongs to, by its dot, or the document itself (D3046). The colour of `A1` and the size of `A1` are two registers, so
setting one never touches the other.

A register, like a text, is there, empty, until something is written to it; no step creates it. A text and a register
with the same key are two different things, since the kind of primitive says which one is meant.

A value is small: an integer, a text, a thing's id, a position key, or bytes the app encodes. There are no floating
point numbers, since they have no total equality (D3048).

### A set names the sets it replaces

The primitive is `Set { register, value, replaces }` (D3048). `value` is the new value, or none to clear the register.
`replaces` lists the steps whose sets of this register the author saw standing when they made the step. Applying a set
removes those and adds itself.

The register keeps every set that **stands**. Of those, the one with the greatest stamp (Lamport timestamp, then opening
id) gives the value (D3037). The others are its **losers**: sets made at once with the winner, each without seeing it.

Worked through on the problem. The box is `A1`; both laptops have it.

1. Ana sets the colour to red, in step `A2`, stamp (3, Ana). Nothing stood, so `replaces` is empty.
2. Ben sets it to blue, in step `B1`, stamp (3, Ben). He had not seen Ana's set, so `replaces` is empty too.
3. Ana's laptop receives Ben's set. Two sets stand: red (3, Ana) and blue (3, Ben). The timestamps tie; Ben's opening id
   is the larger, so blue wins. Red is a loser.
4. Ben's laptop receives Ana's set: the same two sets stand, the same one wins. Both show blue, and both know Ana's red
   lost.
5. Later Ana, who now sees both, sets green, `A3`. Her `replaces` names `A2` and `B1`. Applying it removes both: green
   stands alone, and nobody lost.

The register after each step on Ana's laptop:

```
after A2:   stands { A2 red (3,Ana) }                       value red
after B1:   stands { A2 red (3,Ana), B1 blue (3,Ben) }      value blue, loser A2
after A3:   stands { A3 green (4,Ana) }                     value green, no loser
```

The tests are `of_two_sets_made_at_once_the_later_wins_and_the_other_is_told` and
`a_set_made_after_seeing_both_leaves_nobody_lost` in `tests/registers_and_id_sequences.rs`; the tie broken by the
opening id is `an_equal_timestamp_is_won_by_the_greater_opening` in `src/replication/register.rs`. Setting another
property of the same box at once leaves both values standing
(`different_properties_of_one_thing_set_at_once_both_stand` in `tests/registers_and_id_sequences.rs`).

**Losers are state, not events.** A loser stays until a set that saw it replaces it. The app reads the losers to tell
their authors, and remembers whom it told. `Registers::setting` builds a set that replaces whatever stands on the
replica, so an app need not collect `replaces` itself.

**The time on a step decides nothing.** In `the_time_for_people_decides_no_set`, Ana's clock is decades ahead of
Ben's, and Ben's set still wins because its stamp is greater.

### Lists: a position key in a register

A deck of slides is a list. A thing's place in a list is a register of the thing, holding a **position key** (D3049).
The kernel keeps no list of its own; `Registers::ordered(property)` reads every thing whose register of that property
holds a position key, sorted by key, then by the thing's dot.

A position key is a fraction, written as bytes in base 256 and compared byte by byte (D3047). To place items between two
neighbours, `PositionKey::between` takes the shortest digits between the neighbours' keys, then appends the opening
id, then the item's number in the move, then one final byte.

Worked through in decimal, which is easier to read. Slide P has key 0.3 and slide Q has 0.4. Ana moves three slides to
between P and Q in one step; at the same moment Ben moves two other slides to the same place.

```
P        0.3
Ana's    0.35 · Ana · 1      0.35 · Ana · 2      0.35 · Ana · 3
Ben's    0.35 · Ben · 1      0.35 · Ben · 2
Q        0.4
```

Both chose "0.35". After that, every key of Ana's move starts with Ana's opening id and every key of Ben's with Ben's,
so all of Ana's slides sort before all of Ben's (her id is the smaller), each group in its own order. The two moves
never interleave. The tests are `moves_of_two_devices_to_one_place_at_once_never_interleave` in
`src/replication/position_key.rs` and `things_moved_by_one_step_stand_together_in_their_list` in
`tests/registers_and_id_sequences.rs`.

A thing is in the list while its register holds a key; clearing the register takes it out.

### Holders: an id in a register, loops broken when read

An object's **holder** (glossary: the slide, paragraph or group it is at) is a register of the object holding the
holder's id. A style's parent style is the same kind of register. The code calls both a parent register:
`Registers::parent` reads it, and `Registers::children` reads the things a given thing holds (D3049).

Every thing has one such register, so a chain of holders either ends or runs into one loop. Loops can happen: Ana puts
group X into group Y while Ben puts Y into X. Neither step is wrong on its own laptop. The kernel breaks the loop when
it is read, the same way everywhere:

> On a loop, the thing whose holder was set last (by the stamp of the winning set, then by the thing's dot) reads as
> having none. A thing that only leads into a loop keeps its holder.

Worked through: X is `A9`, Y is `B9`. Ana sets X's holder to Y, and Ben sets Y's holder to X, both with the same Lamport
timestamp. On both laptops Ben's set is the later (his opening id is the larger), so Y reads as having no holder, and X
stays in Y. Following holders always ends. The test is
`a_loop_of_parents_made_at_once_is_broken_the_same_way_everywhere` in `tests/registers_and_id_sequences.rs`.

## Why this way

**A branch for every two sets at once.** The P2P design (decision 12) first had concurrent sets go to a branch.
For one property that is too much: the losing value is not lost work. It stays in the history, the loser is known, and
undo can bring it back. So the later set wins, its loser is told, and no branch is made. Branches stay for removals
(chapter 6), moves and merges of table boxes (D3037).

**Telling the loser when a set is applied.** It is not the same everywhere. Say Ana sets red (3, Ana), then green
(4, Ana), which replaces red. Ben sets blue (3, Ben) at once with both.

- A laptop that gets red, blue, green: when blue arrives, red loses, so "tell Ana". Then green arrives and wins, so
  "tell Ben".
- A laptop that gets red, green, blue: green replaced red before blue came; blue loses, so only "tell Ben".

Ana is told on one laptop and not on the other. The sets that stand after all three are the same on both, green and
blue, so losers kept as state give one answer (D3048).

**Asking the history who saw what.** Whether one set's author saw another could be answered by walking the history,
for every set. `replaces` carries what the author saw in the step itself, which costs a few ids and no walk (D3048).

**A list or a tree the kernel keeps.** A list of slots (Kleppmann's move for lists) never interleaves, but a slot
belongs to one list. If Ana moves a box to another slide while Ben moves it up in the stack of the first slide, it could
end up at a slot of a list it is no longer in. A position key in a register is valid in any list, and a move to another
holder is two sets in one step: the holder and the place (D3047, D3049).

**Random suffixes on keys.** Other systems end a key with random digits so two keys never tie. The kernel makes no
randomness of its own; the opening id already differs, and it also keeps one move's items together (D3047).

**Refusing a loop.** A step that closes a loop is not wrong where it is made: only the two together loop. Refusing it
on receipt would split replicas (chapter 1, D3023). The loop is repaired when read, the same on every replica (D3049).

## Decisions and tests

- D3037: the same property set twice at once: the later stamp wins; no branch.
- D3046: keys name sequences and registers; kinds never collide.
- D3047: position keys are fractions with the opening id and the item's number (D3047 says device; D3074).
- D3048: a set names the sets it replaces; the value and its losers.
- D3049: lists and holders are views over registers; a loop is broken at the holder set last.
- D3074: the id in a stamp and a key is an opening id; read it so where D3037 and D3047 say device.
- Tests: `tests/registers_and_id_sequences.rs`, `src/replication/register.rs`, `src/replication/position_key.rs`,
  `src/replication/registers/tests.rs`.
