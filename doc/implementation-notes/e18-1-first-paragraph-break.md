# E18.1 · Characters before the first paragraph break

Task #1027, part 1, on top of the creating step (#1021, `e18-1-creating-step.md`). Part 2, a character's paragraph in
one step per tree level, is Taiga #1075 (M3). In `crates/claudia-core/src/replication/sequence.rs`.

| Item | What it is |
| --- | --- |
| `Sequence::paragraph_of` | The paragraph a character belongs to, by its break's dot, the same on every replica (D3073) |

## The rule

D3045 puts a paragraph break at the start of its paragraph, so a character belongs to the visible break nearest before
it. D3073 says what the others belong to: characters before the first visible break belong to that break's paragraph;
with no break visible, all belong to the first break of the sequence, a tombstone; a text that never held a break has
no paragraph. A deleted character belongs to the paragraph where it stands, as a deleted break does after joining
(D3034). The kernel changes nothing for the rule: it is read, never kept, so it costs nothing to reverse.

## How such characters arise

Each is a test in `tests/paragraphs.rs`, with two replicas that exchange their steps both ways:

1. **An insert at the head** (`after: None`) goes before the first break: its key is greater than the creating
   step's (D3033). A UI that lowers "type at position 0" to the head does it.
2. **The first break deleted** while text after it stands: a first paragraph deleted whole while someone types in it,
   or Backspace that deletes an empty first paragraph's break. The text goes on into the next paragraph.
3. **An undo of the creating step**: it is on its author's undo stack, so undoing it deletes the first break. With
   nothing else, no break is visible, and the text belongs to the creating step's break, a tombstone.
4. **Enter at the very start of the first paragraph**, with the new break at the head (below).

## What Enter and Backspace at the start need (E18.3)

Enter at the start of a paragraph inserts the new break **before** that paragraph's break: at the head for the first
paragraph, else after the element before it. The new, empty paragraph comes above and the text keeps its paragraph's
id and style, as Word does with its paragraph mark at the end. Inserting after the break would move the text to the new
paragraph's id. Backspace at the start of the first paragraph does nothing; at the start of a paragraph below an empty
one, deleting the empty one's break keeps the text's id. From the kernel E18.3 needs:

- `paragraph_of`, total over tombstones (here);
- an insert at the head (`after: None`, there since #1010) and the element before a dot, tombstones included, as
  the anchor of a new break before a later paragraph's (not yet offered);
- registers keyed by a deleted break's dot stay readable (they do: D3034, nothing removes them);
- the convention that typing at a paragraph's start lowers to `after: Some(break)`, and `after: None` is only for Enter
  at the start of the first paragraph, so that the head stays empty in honest use.

## Tests

- `tests/paragraphs.rs`: a character's paragraph is the break before it; after joining, the second paragraph's
  characters and its deleted break belong to the first; a deleted character belongs where it stands; a character not
  here, and a text without breaks, have none; the four ways above, on both replicas.
- A property: Ana and Ben edit one compose at once (inserts at the head, deletes of breaks, breaks typed), exchanging
  their steps now and then; after a last exchange both ways the sequences are equal and every character has the same
  paragraph on both, the one a reading by positions alone gives, or one break for all when none is visible.

## Design questions

Asked of a second opinion (Fable) before building.

| Question | Fable | Choice |
| --- | --- | --- |
| Reading rule or an invariant the kernel enforces | Reading rule: an invariant cannot be decided alike on every replica and forbids the insert Enter at the start needs | Reading rule (D3073) |
| The first break always counting, deleted or not | Wrong where honest UIs go: text typed into a deleted empty first paragraph must go on into the next | Rejected |
| No break visible: none, the first break of the sequence, or the nearest | The first: the text is shown as one paragraph and needs one id | The first break of the sequence |
| Enter at the start: the new break before or after the first | Before; costs noted below | Before |
| Can honest UIs keep the first break from being deleted? | No: Backspace below an empty first paragraph, and undo, delete it | Not relied on |

## Assumptions

- The text layer (#1050, #1051) reads paragraphs through `paragraph_of` or the same rule, so that a paragraph's chunk
  of characters starts at the first visible character for the first paragraph.
- The cost of a walk is fine until the text app reads paragraphs while typing (M3, #1075). Until then a reader of
  every character's paragraph walks the text once itself rather than calling `paragraph_of` per character.

## Left for later tasks

- **Undo of the creating step.** Undoing "New document" deletes the first break; whether the creating step belongs on
  its author's undo stack is a question for undo (#1023's area), not changed here.
- **Orphans and Enter.** Characters at the head before the first break fall into the new paragraph when Enter at the
  start puts its break before them; a concurrent append to the end of the paragraph above lands in the new empty
  paragraph. E18.3 decides whether that needs more.
- **The element before a dot**, tombstones included, for Enter at the start of a later paragraph (E18.3).
- **A character's paragraph in one step per level** (#1075, M3).

## Mutants

`cargo mutants --in-diff` on the lines this task changed in `sequence.rs`: 11 mutants, 8 caught, 3 unviable, none
missed.
