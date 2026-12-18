# E18.1 · Registers, position keys, parents, row and column ids

Task #1011, on top of #1009 and #1010 (`e18-1-ids-and-steps.md`, `e18-1-text-sequence.md`). It brings the rest of
M1's sequences and registers (D3021) and their primitives (D3022), in `crates/claudia-core/src/replication/`.

| Item                       | What it is                                                                                   |
| -------------------------- | -------------------------------------------------------------------------------------------- |
| `Key`                      | The name of a sequence or register: an opaque property of a thing, or of the document (D3046)                |
| `Content`                  | A replica's sequences and registers by key: texts, id lists, registers; applies a step's primitives       |
| `Sequence<T>`              | The sequence of #1010, generic: `Sequence<char>` for texts, `Sequence<()>` for rows and columns |
| `Primitive`                | `Insert`, `InsertIds`, `Delete`, `Set`, each naming what it changes (D3046)                     |
| `Register`, `Value`        | The sets that stand, the value with the greatest stamp, and the losers (D3037, D3048)        |
| `Registers`                | All registers, with the views `ordered`, `children` and `parent` (D3049)                     |
| `PositionKey`              | Fractions in base 256 with the device and the item's number, made by `between` (D3047)       |

## How it works

- **Sequences and registers.** A primitive names what it changes by a key; the primitive's kind says whether it is a
  text, an id list or a register. Each is made by its first write. A delete goes to the text and the id list of its key; dots
  are never used twice, so only one has them.
- **Registers.** A set carries the step ids of the sets of its register its author saw standing (`replaces`); applying
  removes those and adds itself. The standing set with the greatest stamp, then step id, is the value; the others are
  the losers (D3037): state that stays until a set that saw them replaces them. `Registers::setting` builds a set that
  replaces what stands on the replica, so the domain's lowering need not.
- **Position keys.** `between` finds the shortest digits between two neighbours, then appends the opening id, the
  item's number and 0x80. The items one step places at one spot share a beginning no other opening's keys have, so
  moves made at once do not interleave. A list sorts by (key, item's dot).
- **Parents.** A parent is a register holding an id. `parent` walks up from the thing; on a loop, the thing whose
  parent was set last (stamp of its winning set, then its dot) reads as having none. A thing leading into a loop keeps
  its parent. Following parents therefore always ends.
- **Rows and columns.** `InsertIds` inserts `count` ids into an id list, taking the step's dots like characters; they
  are ordered, deleted and kept as tombstones exactly as characters, by the same code.
- **Equality.** Two contents are equal when every sequence and register is, registers with their losers.

## Tests

- `register.rs` (unit): later stamp wins in either order, ties by device, a set that saw the value replaces it, clear,
  a step setting a register twice, a `replaces` not here.
- `registers/tests.rs` (unit): list order with equal keys, which registers a list holds, moves, children, parents,
  self-loops, a loop broken at the parent set last, a thing leading into a loop, a loop closed by one step.
- `position_key.rs` (unit and property): keys between two keys stand between them (any bytes ending in non-zero), the
  middle of an empty list, edge cases (neighbours that differ by one digit, a key continued by zeros, an upper key not
  above the lower), and two devices' three-item moves to one place never interleaving.
- `tests/registers_and_id_sequences.rs`: sets where made and received, losers on both replicas, a set that saw both leaves no loser,
  refused sets, a multi-item move, a parent loop made at once, rows and their dots, dots across texts and id lists,
  inserts past a step's last dot.
- The convergence properties first written in `tests/container_convergence.rs` (replicas that set, move, reparent
  and edit rows at once end with equal contents, losers included; following parents ends; every list is strictly
  ordered by (key, dot)) are now checks of the convergence harness, `tests/convergence` (#1016,
  `e18-1-convergence.md`).

## Design questions

Asked of a second opinion (Fable); the ones that shape the interface are decisions.

| Question | Fable | Choice |
| --- | --- | --- |
| How a primitive names what it changes | Property strings and a thing; kinds by primitive | `Key { property, thing }` (D3046) |
| What a register holds | A small enum; ids and positions typed; no floats | `Value` with clear as `None` (D3048) |
| How "the loser is told" stays deterministic | `replaces` on the wire, not an ancestry walk | `replaces`; losers as state (D3048) |
| Fractional keys or Kleppmann's slots | Fractions: valid in any list | Fractions with the device (D3047) |
| Lists and parents: stored or views | Views; a deviation from D3022 to confirm | Views over registers (D3049) |
| The loop rule | The parent set last; ties by dot; walk until a repeat | As Fable said (D3049) |
| Rows and columns | Generic sequence; delete to both maps | `Sequence<()>`, delete to both (D3046) |
| A primitive naming what is not here | Ignore | Ignored, see the assumptions |

## Assumptions

- **Words.** The kernel says "parent" for what the glossary calls an object's *holder* (and avoids "parent" for);
  "parent" also names a step's causal past (D3029). The kernel's word follows core.md and D3021 ("a parent
  register"); the glossary changes only with the owner. The kernel no longer says "container" for a text, id list or
  register, since the glossary's container is an object (Taiga #1022).
- The kernel knows no existence of things in M1 (add and remove come with sets, later): a set of any key makes its
  register; a parent naming a thing never seen reads as that id; the domain decides.
- A thing is in a list while its register holds a position key; clearing the register (`Set` with `None`) takes it
  out. Moving a thing to another holder is the domain's lowering: a parent set and a position set, in one step.
- `between` with an upper key not above the lower one ignores the upper key; neighbours from peers may be anything.
- **Threat (M9):** a `replaces` naming a set outside the step's causal past removes it on replicas that have it and
  not on those that receive it later, so a dishonest peer can make replicas differ, as with anchors (#1010). Honest
  steps only name what their author saw, which causal delivery puts here first.
- A step's span saturates at `u32::MAX` dots, but its inserts can add up to more (two `InsertIds` of `u32::MAX`
  cost a few bytes). `Content::apply` passes over what a step inserts past `Step::last`, so the device's next step
  never reuses a dot; found in review.
- An `InsertIds` with a huge count costs nothing to store (the elements are empty) but equality and a full walk
  count each id; a peer's limits come with the wire decoder (M2).

## Left for later tasks

- Branches for loops of parents and for two moves of one thing at once (#1013); undo of a set reads
  `Register::winning` (#1012); footprints from keys and `Value::Id` (#1014); storage of steps with keys (#1015);
  convergence across all sequences and registers together with texts and branches (#1016, which owns the key risk of E18.1; no
  `must_not_break_` test here).
- Cells keyed by a row id and a column id (M7): `Key` gains a second dot.
- An index of children per holder, and of a thing's registers, when a measurement asks for it: `ordered` scans the
  registers of one property, `children` reads each one's parent.

## Mutants

`cargo mutants` on the eleven changed source files: 305 mutants, 233 caught, 52 unviable, 16 timeouts (endless
loops, which count as caught), 4 missed, each equivalent:

- `PositionKey::between`, `*upper > lower` to `>=`: an upper key equal to the lower one, kept, makes the same digits
  as none: both run out at the same place, where the digit 128 goes.
- `split_leaf`, `len / 2` to `len % 2`, and `attach_after`, `>` to `>=` and to `==`: the three equivalent mutants of
  the step chunk tree that #1010's note explains; making the tree generic did not change them.
