# E18.3 · The text model: paragraphs, chunks and anchors

Task #1051, the first of Step 2 of the first P2P cut. A new crate, `crates/claudia-composes`, the engine of composes
(D3124). The edits of #1052 build on it, and the document host of #1043 uses it.

| Item | What it is |
| --- | --- |
| `Sequence::elements` (`claudia-core`) | Every element in order, tombstones included, as an `Element`: dot, value, `is_visible` |
| `paragraphs(&Sequence<char>) -> Vec<Paragraph>` | A text's paragraphs in order, each named by its break, with its visible characters as chunks (D3124) |
| `Paragraph { id, chunks }` | The break's dot, and the paragraph's visible characters without its break |
| `Chunk { first, text }` | Visible characters standing together with consecutive dots of one opening; the k-th is `first` plus k |
| `Anchor::{Head, After(dot)}` | A place in a text: the head, or right after a character, visible or deleted (D3123) |
| `Anchor::offset_in(&Sequence<char>)` | The anchor's offset in visible characters, breaks counted; `None` for a character not here |
| `Anchor::at(&Sequence<char>, offset)` | The anchor at an offset: the head at 0, else after the visible character before it |

## Reading paragraphs

`paragraphs` walks the text once through `Sequence::elements`, tombstones included. A visible break starts a
paragraph. Characters before the first visible break wait and go first into that break's paragraph (D3073). With no
visible break, they form one paragraph named by the first deleted break, as `Sequence::paragraph_of` names it. That
paragraph is empty when nothing is visible. A text that never held a break has no paragraphs. A visible character joins
the chunk before it when its dot is that chunk's next one. A break always ends a chunk, so the head's characters and
those after the first break are two chunks even when their counters follow each other. A tombstone ends no chunk.

**Why the kernel read.** `Sequence::elements` was private. With the kernel's other public reads (`id_at` per visible
character), the model sees only visible characters. That is enough for everything but one case of D3073: a text that
shows nothing but still holds its breaks, all deleted, as after undoing an empty compose's creating step. It is one
empty paragraph named by its first break, a tombstone, and no visible character leads to that break. So this task made
`elements` public, read-only, yielding an `Element` (its dot, its value, `is_visible`), in a commit of its own. The
coordinator of the P2P cut agreed. It also makes reading O(n) where `id_at` per character was O(n log n).

The model is a pure function of a `Sequence<char>` and holds no state of its own. A cache can go behind the same
functions later. It reads the history's characters only: provisional ids (D3120) are the document host's.

## Anchors

An anchor is protocol 4's text anchor (D3008, D3122): after a character, or the head. It sticks to the character before
it, so what anyone types right after that character comes after the anchor. It stays at the tombstone when its
character is deleted, and is right after the character again when an undo revives it. Nothing is written to keep an
anchor valid. D3123 says why there is no `Before` side.

`at` then `offset_in` gives the offset back. `offset_in` then `at` does not always give the anchor back: an anchor
after a tombstone reads back as the anchor after the visible character before it.

## Tests

The kernel's `tests/text.rs` checks `Sequence::elements`: in order, and a deleted element shows as not visible.
`tests/text/` of the new crate is one test binary on content made by kernel replicas: Ana creates a compose with its first break, and
Ben receives it. They make steps and exchange them.

- `paragraphs.rs`: worked examples (two steps of one opening as one chunk, chunks cut by another opening and by a delete,
  a tombstone that cuts none, the head, a deleted first break, no visible break, nothing visible, no break ever). A property checks each replica's paragraphs
  against the kernel after every random event (edits with breaks, inserts at the head, undo of any unit including the
  creating step, exchanges).
- `anchors.rs`: worked examples (offset of a visible character, of the head, of a tombstone, of a character not here;
  offset to anchor; another's typing right after the anchor's character; a revived character). A property takes an
  anchor at every offset and then goes on editing on both replicas. After every event, it checks that every anchor
  still resolves within the text, that no character visible then and now has changed sides, that anchors keep their
  order, and that every offset reads back as itself. After a last exchange, both replicas give every anchor the same
  offset.

The coverage floor of the crate is 98% (D3003), the lowest floor in `coverage.toml`.

## Assumptions

- Offsets count the kernel's `char`s (Unicode scalar values), paragraph breaks included. The browser, which counts UTF-16
  code units, converts.
- A paragraph's chunks hold no paragraph break, so a paragraph's text is its chunks' texts joined.
- The text of a compose always held a break, made by its creating step (D3055). A text that never held one has no
  paragraphs, and its characters are in none.
- Tombstones are never pruned. If they are one day, anchors after pruned characters must be re-anchored first (D3123).

## Not done

- **A right-sticking anchor** (`Before`), for a selection's end or a presence mark that should not take in typing at
  its end, has no user in the cut (D3123).
- **A paragraph-relative offset** (paragraph id and offset in it), which the browser's text view may want, is not built.
