# The kernel handbook

How claudia's kernel (`crates/claudia-core`) lets several people edit one document on their own devices, offline or
together, and end with the same document. Each chapter takes one problem, shows it going wrong on a small example,
works through what the kernel does on the same example, and then says which other ways were weighed and why they were
left. Every rule here is a decision in `doc/decisions/`, cited by number, and every example agrees with the code; where
a test shows the example, the chapter names it.

The handbook describes the design as it stands. A few decisions were still open when it was written; they are listed
at the end, so a reader knows what may change.

## The kernel in one page

A document lives as a **replica** on every device that has it; no replica counts for more than another. People change
a document by **steps**. A step carries its command, which the kernel never reads, and the same command lowered into a
few **merge primitives** the kernel understands: insert into a text or an id list, delete from one, set a register,
revive what an undo brings back. Every thing a step makes is named by a **dot**, a device's id and a counter, so
devices never need to agree on names.

Steps travel in any order. Each names the steps its author had seen, and waits until those are here before it is
applied. Two steps that did not see each other are **concurrent**; where they meet (two inserts at one place, two
values for one property) a **stamp** (a Lamport timestamp and the device id) decides, the same way on every replica.
Applying never fails, so replicas that have the same steps hold the same document.

On top of that sit the parts that make claudia more than a merging engine: **branches** that people restore and merge on
purpose, a removal that would destroy someone's work **held out** onto a branch of its own, **undo** that reverses only
your own steps and never overwrites a colleague's, **locks** that hold a part while someone types in it, and
**pending** steps that wait, on every replica alike, until a lock ends. Below it all, a **store** keeps every step
before anyone is told of it.

## Reading order

Read in order: each chapter builds on the ones before.

| Chapter                                                     | The problem it answers                                               |
| ----------------------------------------------------------- | -------------------------------------------------------------------- |
| [1 · Ids and steps](01-ids-and-steps.md)                    | How a step names what it changes, without positions and without a central counter |
| [2 · The text](02-the-text.md)                              | Where two inserts at one place go; what happens to deleted characters |
| [3 · Registers, lists and holders](03-registers.md)          | Who wins when two people set one property; lists and holders         |
| [4 · History and causal order](04-history-and-causal-order.md) | Steps that arrive in any order; what "made at once" means          |
| [5 · The creating step, branches and main](05-branches-and-main.md) | A document's beginning; restoring a checkpoint; work done offline |
| [6 · Merging and crossed removals](06-merging-and-crossings.md) | Bringing a branch back; a removal that meets someone's work      |
| [7 · Undo](07-undo.md)                                      | Undoing your own steps without overwriting a colleague's             |
| [8 · Locks and pending steps](08-locks.md)                  | Holding a part; a step made inside a lock nobody knew about          |
| [9 · Lock sessions](09-lock-sessions.md)                    | Typing without a step per keystroke                                  |
| [10 · The store](10-the-store.md)                           | Never telling anyone about a step the disk did not keep              |
| [11 · Paragraphs](11-paragraphs.md)                         | Where a paragraph is in a flat text, and the edge cases at its start |

## The people and the notation

The examples follow the tests (`crates/claudia-core/tests/`):

- **Ana** and **Ben** edit, each on a laptop of their own; **Carl** appears where a third replica is needed.
- A **dot** is written with its device's letter and its counter: `A1` is the first counter on Ana's device, `B2` the
  second on Ben's. A step that inserts several characters is written by its range, `A1`–`A5`.
- Unless a chapter says otherwise, the document was created on a device of its own, as in the tests
  (`tests/document/mod.rs`): its **creating step** `N1` holds nothing and has Lamport timestamp 1, so Ana's and Ben's
  dots count from 1 and their first steps have timestamp 2. Chapters 5 and 11 let Ana create the document.
- A **stamp** is written as (Lamport timestamp, device): (3, Ben).
- In the tests Ben's device id is the larger one. So where two stamps have the same timestamp, Ben's is the greater:
  his insert stands first (chapter 2) and his set wins (chapter 3), while Ana's claim wins (chapter 8), since for claims
  the smaller stamp wins.
- `¶` stands for a paragraph break, the character U+2029.

The words are the glossary's (`doc/glossary.md`) and the vocabulary's (`doc/vocabulary.md`).

## How we know it converges

The examples show single cases. The convergence harness (`crates/claudia-core/tests/convergence/`) plays random
scenarios: three to five replicas typing, deleting, setting, moving, removing rows, restoring, switching and merging
branches, claiming and releasing, undoing and redoing, with steps passed in random orders, some twice, about one in
seven refused. At the end every replica, and every replica opened again from its store, must hold the same content,
branches, crossings, pending steps and undo stacks. Its failures shrink to their smallest case and are kept as
regression seeds (D3040).

## Decisions covered

| Chapter | Decisions                                                                     |
| ------- | ----------------------------------------------------------------------------- |
| 1       | D3007, D3008, D3013, D3020, D3021, D3022, D3023, D3024, D3038, D3041, D3042, D3044, D3046 |
| 2       | D3033, D3043, D3044, D3046                                                     |
| 3       | D3037, D3046, D3047, D3048, D3049                                              |
| 4       | D3010, D3022, D3029, D3042, D3043                                              |
| 5       | D3027, D3036, D3055, D3056, D3057                                              |
| 6       | D3030, D3034, D3036, D3037, D3056, D3058                                       |
| 7       | D3030, D3031, D3059, D3065, D3071, D3072                                       |
| 8       | D3012, D3030, D3032, D3060, D3061, D3062, D3063, D3064, D3065, D3066, D3069, D3070 |
| 9       | D3028, D3065, D3067, D3068, D3069                                              |
| 10      | D3025, D3035, D3050, D3051, D3052, D3053, D3054, D3067                         |
| 11      | D3034, D3045, D3055, D3073                                                     |

Left out, as not about the kernel's design: the gate, toolchain, lints, coverage and licences (D3000–D3004); the
protocol's framing, versions, method shapes, typed answers and generated types (D3005, D3006, D3009, D3011, D3014,
D3015); the PyO3 loop, the conformance harness and the golden files (D3016–D3018); and the order in which the first
milestone's tasks were built (D3026). D3040 (proptest for the property tests) is named above only as tooling.

## Still open when this was written

These decisions were undecided when the handbook was written. The handbook treats them as made; the owner may still
change them.

- D3044: a replica applies the merge primitives of its steps; inserts take the step's dots in order (chapters 1, 2).
- D3047: position keys are fractions with the device and the item's number (chapter 3).
- D3049: lists and holders are views over registers; a loop is broken at the holder set last (chapter 3).
- D3068: a lock session holds the character before its stretch; its result is made unchecked, once (chapter 9).
- D3069: lock times are set by the host: idle, longest and pause (chapters 8, 9).
- D3070: of two releases of one claim, the smaller stamp counts (chapter 8).
- D3071: a refused unit is passed over and stays done (chapter 7).
- D3072: undoing a removal held out of the branch revives nothing (chapter 7).
- D3073: characters before the first visible paragraph break belong to its paragraph (chapter 11).

## Where to go next

- `doc/decisions/`: each decision in full, with what it rejected.
- `doc/implementation-notes/e18-1-*.md`: what was built for each task, the assumptions made, and what was left for
  later.
- `crates/claudia-core/src/replication/`: the code; its module comments cite the same decisions.
