# 1 · Ids and steps

## The problem

Ana and Ben edit one document, each on their own laptop. The text is empty. Ana types "hi". Ben, who has not seen
it yet, types "yo". Later each laptop gets the other's typing, and both must end with the same text.

The first question is how a step says *where* it changes something. The obvious answer is a position: "insert 'hi'
at 0" and "insert 'yo' at 0". It breaks at once. Say Ana then types "!" after her "i", "insert at 2". On Ana's laptop
that is right. On Ben's laptop, which got Ana's "hi" after its own "yo", the text is "hiyo" or "yohi"; position 2 is
somewhere else, and the "!" lands in the wrong word.

```
Ana's laptop:   hi      → insert "!" at 2 → hi!
Ben's laptop:   yohi    → insert "!" at 2 → yo!hi      ✗
```

The second question is who hands out names. The Python predecessor numbered things itself: the next row was "the
largest row number plus one". Two laptops that cannot talk to each other both pick the same "next" number, and two
different rows get one name.

## What the kernel does

### One kind of id: a dot

Every thing in a document is named by a **dot**: the id of the opening that made it, and a counter in that opening
(D3024, D3074). An **opening** is one time a replica is opened, until it is closed or the program stops, a crash
included. Every time the host opens a replica it draws a new random 64-bit **opening id**, never used again, and
passes it into the kernel, which makes no randomness of its own. The counter starts at 1 in each opening and goes up
by one, without gaps.

In this handbook a dot is written with the first letter of its author: `A1` is the first counter of the opening Ana
works in, `B1` the first of Ben's. When Ana closes the document and opens it again, her new opening's dots are
written `A'1`, `A'2`, and so on.

When Ana types "hi", her opening names the two characters `A1` and `A2`. Ben's "yo" becomes `B1` and `B2`. Neither had
to ask the other; the opening ids differ, so the dots differ. Ana's "!" is not "at position 2" but "after `A2`", and
`A2` is the "i" on every laptop, whatever came in around it:

```
Ana's laptop:   h  i         → insert "!" after A2 →  h  i  !
                A1 A2                                 A1 A2 A3

Ben's laptop:   y  o  h  i   → insert "!" after A2 →  y  o  h  i  !
                B1 B2 A1 A2                           B1 B2 A1 A2 A3
```

Where "yo" and "hi" stand relative to each other is the next chapter's question; here it matters only that "!" lands
after "i" on both.

The same dots name rows, columns, objects, styles and branches. Characters are not special.

### A step: what happened, and the same thing in primitives

A **step** is one command as it happened (glossary). It carries:

| Field     | What it is                                                                                   |
| --------- | -------------------------------------------------------------------------------------------- |
| `id`      | Its first dot                                                                                 |
| `author`  | The user who made it                                                                          |
| `time`    | Whole seconds of UTC on the author's device, for people to read, never for order (D3022)     |
| `parents` | The steps its author had seen last (chapter 4)                                                |
| `lamport` | Its Lamport timestamp (chapter 4)                                                             |
| `branch`  | The branch it was made on (chapter 5)                                                         |
| `undoes`  | The step it reverses, if it is an undo (chapter 7)                                            |
| `payload` | The command, and the command **lowered** into merge primitives                               |

The kernel never reads the command. It merges and checks only the **merge primitives** (D3022), a short list that every
app lowers its commands into:

| Primitive               | What it does                                                         |
| ----------------------- | -------------------------------------------------------------------- |
| `Insert`                | Insert characters into a text, right after a character or at the start |
| `InsertIds`             | Insert new ids into an id list, such as rows or columns              |
| `Delete`                | Delete characters from a text                                        |
| `DeleteIds`             | Delete ids from an id list: a **removal** (chapter 6)                |
| `Set`                   | Set a register, or clear it (chapter 3)                              |
| `Revive`, `ReviveIds`   | Undo a delete (chapter 7)                                            |

Each primitive names what it changes by a **key**: a property and the thing it belongs to, or the document itself, such
as "the body of the document" or "the colour of paragraph `A7`" (D3046). Chapter 3 says more.

So "Ana types 'hi' at the start of the body" is, for the kernel:

```
Step A1   author: Ana   payload: Insert { body, after: none, "hi" }
```

### A step uses as many dots as it makes things

A step's id is its first dot. It **uses** that dot and, if it makes more than one thing, the dots after it (D3041). A
step that inserts five characters uses five dots; the characters take them in order (D3044). A step that only
deletes or sets uses one dot, its id, which names the delete or the set (for undo, chapter 7).

Worked through on Ana's laptop, in an empty body:

1. Ana types "hello" in one step. The step is `A1`; it uses `A1`–`A5`; the characters are h=`A1`, e=`A2`, l=`A3`,
   l=`A4`, o=`A5`.
2. Ana deletes "el". The step is `A6` and uses only `A6`. The text is "hlo"; the "e" and "l" stay as tombstones
   (chapter 2).
3. Ana's next step will be `A7`.

The test `a_step_that_only_deletes_uses_one_dot` in `tests/text.rs` is exactly this. A step with two inserts takes
the dots one after the other: in `the_inserts_of_a_step_take_its_dots_one_after_the_other`, one step inserts "ab" at
the start and "c" after `A2`, and the "c" is `A3`.

How many dots a step uses (its **span**) is computed from its primitives; it is never stored beside them (D3041,
D3044).

### Checked where it is made; applied everywhere

A command is **checked** only on the device where the step is made: rights, locks, the app's rules, and the wording of
a refusal (D3023). Once made, a step is **applied** by every replica, and applying never fails and gives the same
result everywhere. An insert after a character that is not here, a delete of dots that are not here, and an insert
whose dots are taken already all change nothing; they do not raise an error (D3044).

There is one exception to "applied": the **rights check** on receipt (D3038). Every replica asks it, for every step,
whether the author was allowed to make it. Until M9 it allows everything; M9 fills it in with signatures and roles. A
step the check refuses is **delivered but not applied** (D3042): it is kept, passed on, counted in the version vector
and the history's heads, and moves the Lamport clock (chapter 4), but it changes no text and no register. This holds on
its author's replica too.

Worked through: Ana is a viewer, and the rights check refuses her deletes. She deletes "hello" anyway.

1. Ana's laptop makes the step and runs the same check on it. It is refused, so the text stays "hello".
2. Ben's laptop receives the step, runs the check, and refuses it too. Its text stays "hello".
3. Both histories hold the step and know it was refused.

That is the test `a_refused_step_changes_the_text_nowhere_also_where_it_was_made` in `tests/text.rs`.

### What clients see

Clients (the web client, the desktop client) get these ids as opaque values. They keep them, send them back, and
compare them only for equality; they never make one (D3007). Commands name places by ids, never by numbers: "after this
character", "this row" (D3008). For characters there is one allowance: on the wire a text travels in text chunks,
consecutive characters of one opening (protocol 4's `TextChunk`, not the kernel's step chunk of chapter 2), and a
character's id is its id series and a counter, so a client may compute the counter of the k-th character of a text
chunk, and only that. It never compares counters of different id series and never orders by them (D3013, D3135).

## Why this way

**Positions.** A position names a place in one replica's state, and that state differs between replicas until they
meet. Every step would have to be rewritten against every step it crossed (operational transformation), which needs a
central server or a lot of bookkeeping. A dot never moves: it names the same character everywhere (D3007).

**Ids made the way each part of the app found convenient.** The Python core made ids in at least eight ways: slugs,
"largest plus one", random ids checked against those in use. All of them assumed one numbering authority, and one bug
(CODE-56) was an id given out twice. With an opening id in every dot, two openings never make the same id (D3024,
D3074).

**One id per device and document.** That was the first design (D3024), and it breaks as soon as a replica's file
travels, because the id would be kept in the store and travel with it. Worked through:

1. Ana's replica holds her steps up to `A2`, made under her id `A`. She mails its file to Ben.
2. Ana types "x": `A3`. Ben opens the file he got, goes on counting under `A`, and types "y": also `A3`.
3. When they meet, each takes the other's `A3` for the step it has already: a step whose first dot is here is
   ignored (chapter 4). Ana's replica never shows "y", Ben's never shows "x", and no error says so. They never agree
   again.

A store restored from a backup does the same: it counts on from yesterday and gives out ids that were sent today. No
check for such files catches every case; a new id at every opening rules them out (D3074). Ids taken from the
hardware were rejected too: two replicas on one machine would share one, as would cloned virtual machines, and they
would let a machine be followed.

**One id for all documents.** A relay that sees the ids in dots could then follow a device from one document to the
next. An opening id is used in one opening of one replica, so it gives nothing to follow (D3024, D3074).

**What a new id per opening costs.** Undo reaches back only to the start of the opening (chapter 7), as office
programs lose undo on closing. Each opening that makes a change adds one entry to every version vector (chapter 4).
The owner accepted both (D3074).

**A CRDT library.** Loro, Automerge, yrs and others merge text well. They offer none of what claudia needs besides
merging: steps held back by a lock (chapter 8), lock sessions (chapter 9), a signature by the author on every step,
and branches that people offer and merge on purpose (chapters 5 and 6). The kernel is our own, grown from the spike in
`spikes/peer-text`, and reads those libraries for ideas (D3020).

**An app model beside the kernel.** In Python, apps kept their own model and the server read it directly. Here the
kernel holds the whole state in a few generic data structures (sequences and registers, keyed by ids), and apps only
lower commands into them and read through views (D3021). "Applying always succeeds" is then a property of the kernel,
tested once, instead of a promise each app keeps.

**Applying that may fail.** Python's `apply` changed the model or raised. Between devices, a step that one replica
refuses and another applies splits them for good. So the check happens once, where the step is made, and applying is
total (D3023).

**A refused step left out.** A refused step that is not counted in the version vector would be offered again by every
device forever, and every step after it would wait for it forever (D3042).

**A span stored beside the payload.** It could disagree with the primitives. Computed from them, it cannot (D3041,
D3044).

## Decisions and tests

- D3007, D3008, D3013: ids are opaque to clients; places are named by ids; counting within an id series.
- D3020: our own kernel, grown from the spike.
- D3021: two layers; the kernel holds the state in generic data structures.
- D3022: a step is its command plus merge primitives; the time is for people.
- D3023: checked where made, applied everywhere.
- D3024: one kind of id, a dot.
- D3074: the id in a dot is drawn anew at every opening of a replica; supersedes D3024 in part.
- D3038, D3042: the rights check on receipt; a refused step is delivered but not applied.
- D3041, D3044: a step is generic over its payload; inserts take the step's dots in order.
- D3046: a primitive names what it changes by a key (chapter 3).
- Tests: `tests/text.rs` (`the_inserts_of_a_step_take_its_dots_one_after_the_other`,
  `a_step_that_only_deletes_uses_one_dot`, `a_refused_step_changes_the_text_nowhere_also_where_it_was_made`),
  `tests/history.rs` (`the_counters_of_an_opening_go_on_without_gaps_one_per_dot`).
