# E18.1 · Text sequence as runs in a B+ tree, paragraphs as markers

Task #1010, on top of #1009 (`e18-1-ids-and-steps.md`). It brings the first sequence of the replication layer
(D3021) and the first merge primitives (D3022), in `crates/claudia-core/src/replication/`.

| Item                          | What it is                                                                                  |
| ----------------------------- | ------------------------------------------------------------------------------------------- |
| `Sequence`                    | A character sequence: characters named by dots, tombstones kept, RGA order on step chunks (D3033)  |
| `sequence/chunk.rs`             | A step chunk: characters of one step with consecutive dots, all deleted or none                    |
| `sequence/tree.rs`            | The B+ tree of step chunks; nodes count the visible characters below them (P2P design, decision 10) |
| `Primitive`, `DotRange`, `Primitives` | Insert a text after a dot; delete ranges of dots; the payload of M1's steps (D3044)  |
| `Replica`                     | A history and the text its applied steps make (D3044)                                       |
| `PARAGRAPH_BREAK`            | U+2029, the paragraph break (D3045)                                                        |

## How it works

- **Order.** An insert goes right after its anchor, past every step chunk there with a greater (Lamport timestamp,
  device): those were inserted at the same place and win, or came after such a winner. All characters of a step chunk
  share their step's timestamp (D3043), so a step chunk is passed whole. Proof sketch: what was inserted after a
  character always has a key at least as great, since it is the same step or a later one.
- **Step chunks.** A step's insert is one step chunk. It is split when typed into or partly deleted, and pieces join
  again when one continues the other (same device, next dot, same timestamp, same state). Keystrokes of separate steps
  stay separate step chunks: they have separate timestamps. Lock sessions (D3028) make typing one step per session, so
  step chunks stay long.
- **Tree.** Leaves hold up to 16 step chunks and are linked; inner nodes hold up to 16 children; each node counts its
  visible characters. Position to dot walks down, dot to position walks up from the leaf a map of first dots names: one
  step per level. Two arenas, leaves and inner nodes, so no access can meet the wrong kind of node.
- **Applying.** `Replica::make` and `receive` deliver through the history, then apply each delivered step that was not
  refused, in order. A step's inserts take its dots from its id on; a delete uses none (D3044). Everything is total:
  an anchor or a target not here, or dots already taken, change nothing.
- **Equality.** Two sequences are equal when their characters, tombstones included, are, however cut into step chunks:
  step chunk boundaries depend on the order of arrival.

## Tests

- `sequence/tests.rs` (unit): the spike's cases (one step chunk per insert, splitting, letter-by-letter delete,
  tombstones anchor, concurrent order, the worked example "aYZXb"), deletes across step chunks and of dots not here,
  counters at the greatest value, and positions against dots. The tree against a plain list (the spike's version 1, the
  order written out per character) after every edit, with `check()` of every rule of the tree: as a property test (up to
  300 edits of three devices with random anchors, timestamps and ranges), and as the spike's 3,000 seeded edits.
- `tests/text.rs`: dots of a step's inserts, delete-only and replace steps, receiving, refused steps, Enter, joining
  (the paragraph break stays as a tombstone, D3034), a split paragraph typed in at once.
- The convergence properties first written in `tests/text_convergence.rs` (replicas that type, replace and split
  paragraphs at once end with the same text, also with refused steps) are now the convergence harness's,
  `tests/convergence` (#1016, `e18-1-convergence.md`); D3033's property, two words typed a keystroke per step at one
  place at once never interleave, moved to `tests/text.rs`.
- **Cost guard.** `check()` asserts after every edit that the depth is at most 2 + log₈(step chunks): every leaf holds a
  step chunk and every inner node but the root is at least half full. Lookups are one step per level, so this counts the
  work of a lookup, not its time.

## Design questions

Asked of a second opinion (Fable); the two that shape the interface are decisions.

| Question | Fable | Choice |
| --- | --- | --- |
| How the payload grows (D3041 left it open) | Keep the parameter; a wrapper applies; span from the primitives | `Replica` + `Primitives` (D3044) |
| Do primitives name their sequence now? | No, #1011 decides how sequences and registers are named | One sequence per replica |
| Element type: `char` or generic for row and column ids? | `char`; generic later is mechanical | `char`, paragraph break U+2029 (D3045) |
| Node merging in the tree | Not needed: no leaf empties | Not built; the bound above holds without it |
| Does a delete use a dot? | No, the step's id names it | No (D3044) |
| Reading a character's paragraph now (a third count) | No: nothing reads it in M1; model questions open | Only the paragraph break (D3045) |
| Untrusted anchors and targets | Ignore per primitive; record the threat | Ignored; threat below |

Fable thought the depth bound holds only in the peak number of step chunks, since step chunks join; it holds in the
current number, because a leaf never empties, so there are never more leaves than step chunks.

## Assumptions

- A step that inserts nothing still uses one dot, its id.
- The inserts of a step may anchor on characters of the same step's earlier inserts, never on later ones; two inserts
  of one step at one place: the later goes first (equal keys, so it stops at the earlier step chunk).
- An insert that is passed over (its anchor is not here) still uses its dots; nothing will ever have them.
- A step's inserts that together take more than 2³² − 1 dots go past its span (which saturates); the device's next
  steps then find their dots taken and insert nothing. The same on every replica, and no real step comes near it.
- Characters are kept as `Vec<char>`, four bytes each; a `String` per step chunk would be smaller but slower to cut. No
  measurement asks for either yet (coding standards §14).
- Tombstones are a flag per step chunk. Undo (#1012, D3031) needs "visible only if every delete of it is undone": the
  flag becomes the set (or count) of the steps that deleted the step chunk, and step chunks join only when those are
  equal. Everything reads it through `StepChunk::deleted`, `visible_len` and `is_continued_by`.

## Left for later tasks

- **Threat (M9):** an anchor or delete target outside a step's causal past is here on some replicas and not on others
  when the step is applied, so a dishonest peer can make replicas differ. Honest steps only name what they had seen,
  which causal delivery makes sure is here. M9 checks steps from peers.
- Primitives name no sequence (#1011); the command joins the payload with the shared domain (M3); a replica built
  from storage (`History::replay` plus applying, #1015).
- Row and column ids (#1011) may reuse the sequence by making it generic over what a step chunk holds.
- What a paragraph holds (M3, D3045). The characters before the first paragraph break: done in #1027
  (`e18-1-first-paragraph-break.md`, D3073); a character's paragraph in one step per level: #1075 (M3).
- Locks' "n words around the cursor" and global positions with tombstones (the spike's `around`, `global_index`): #1014.
- The key risk of E18.1 (replicas that diverge) stays with #1016; no `must_not_break_` test here.

## Mutants

`cargo mutants` on the six changed files: 285 mutants, 233 caught, 37 unviable, 4 timeouts (endless loops, which count
as caught), 11 missed. Seven of the missed were the spike's rule that a step chunk put in front of a leaf's first step
chunk goes to the end of the leaf before, to join a run it continues: with runs of one step it saves almost nothing, so
it went, with the backward leaf links only it used. One was a leaf's capacity off by one; a test now fills a leaf. After
that, on `sequence.rs` and `tree.rs`: 183 mutants, 160 caught, 9 unviable, 11 timeouts, 3 missed, each equivalent:

- `split_leaf`, `len / 2` to `len % 2`: a full leaf keeps one step chunk and gives the rest away. Every rule of the tree
  still holds (a leaf only has to hold one step chunk), and nothing but the shape changes.
- `attach_after`, `children.len() > MAX_CHILDREN` to `>=` or `==`: an inner node split at 16 children instead of 17
  (`>=`), or only at exactly 17, which is the only count above 16 it can reach one child at a time (`==`). A test
  that tells `>=` apart needs 17 leaves under one node, which depends on how leaves split; not worth its weight.
