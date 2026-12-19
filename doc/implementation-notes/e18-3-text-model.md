# E18.3 · The text model: paragraphs, text chunks and text anchors

Task #1051, the first of Step 2 of the first P2P cut. A new crate, `crates/claudia-composes`, the engine of composes
(D3124). The edits of #1052 build on it, and the document host of #1043 uses it.

| Item | What it is |
| --- | --- |
| `Sequence::elements` (`claudia-core`) | Every element in order, tombstones included, as a `SequenceElement`: dot, value, `is_visible` |
| `paragraphs(&Sequence<char>) -> Vec<Paragraph>` | A text's paragraphs in order, each named by its break, with its visible characters as text chunks (D3124) |
| `Paragraph { id, chunks }` | The break's dot, and the paragraph's visible characters without its break |
| `TextChunk { first, text }` | Visible characters standing together with consecutive dots of one opening; the k-th is `first` plus k |
| `TextAnchor::{Start, After(dot)}` | A place in a text a view holds: the start of the text, or right after a character, visible or deleted (D3123) |
| `TextAnchor::offset_in(&Sequence<char>)` | The text anchor's offset in visible characters, breaks counted; `None` for a character not here |
| `TextAnchor::at(&Sequence<char>, offset)` | The text anchor at an offset: the start at 0, else after the visible character before it |

## Reading paragraphs

`paragraphs` walks the text once through `Sequence::elements`, tombstones included. A visible break starts a
paragraph. Characters before the first visible break wait and go first into that break's paragraph (D3073). With no
visible break, they form one paragraph named by the first deleted break, as `Sequence::paragraph_of` names it. That
paragraph is empty when nothing is visible. A text that never held a break has no paragraphs. A visible character joins
the text chunk before it when its dot is that text chunk's next one. A break always ends a text chunk, so the
characters at the start of the text and those after the first break are two text chunks even when their counters follow
each other. A tombstone ends no text chunk. Protocol 4 sends a `TextChunk` under the same name (D3135), and a
`Paragraph` as a `TextParagraph`.

**Why the kernel read.** `Sequence::elements` was private. With the kernel's other public reads (`id_at` per visible
character), the model sees only visible characters. That is enough for everything but one case of D3073: a text that
shows nothing but still holds its breaks, all deleted, as after undoing an empty compose's creating step. It is one
empty paragraph named by its first break, a tombstone, and no visible character leads to that break. So this task made
`elements` public, read-only, yielding a `SequenceElement` (its dot, its value, `is_visible`), in a commit of its own.
The coordinator of the P2P cut agreed. It also makes reading O(n) where `id_at` per character was O(n log n).

The model is a pure function of a `Sequence<char>` and holds no state of its own. A cache can go behind the same
functions later. It reads the history's characters only: provisional ids (D3120) are the document host's.

## Text anchors

A text anchor is protocol 4's text anchor (D3008, D3122): after a character, or the start of the text. It is a place a
view holds: the caret, a selection's ends, presence, a lock's ends, a typing command's `after`. What holds an object in
text, and what a reference to a heading points at, are not text anchors, and never sit at a tombstone (D3123). A text
anchor sticks to the character before it, so what anyone types right after that character comes after the text anchor.
It stays at the tombstone when its character is deleted, and is right after the character again when an undo revives
it. Nothing is written to keep a text anchor valid. D3123 says why there is no `Before` side.

`at` then `offset_in` gives the offset back. `offset_in` then `at` does not always give the text anchor back: a text
anchor after a tombstone reads back as the text anchor after the visible character before it.

## Tests

The kernel's `tests/text.rs` checks `Sequence::elements`: in order, and a deleted element shows as not visible.
`tests/text/` of the new crate is one test binary on content made by kernel replicas: Ana creates a compose with its
first break, and Ben receives it. They make steps and exchange them.

- `paragraphs.rs`: worked examples (two steps of one opening as one text chunk, text chunks cut by another opening and
  by a delete, a tombstone that cuts none, the start of the text, a deleted first break, no visible break, nothing
  visible, no break ever). A property checks each replica's paragraphs against the kernel after every random event
  (edits with breaks, inserts at the start of the text, undo of any unit including the creating step, exchanges).
- `anchors.rs`: worked examples (offset of a visible character, of the start of the text, of a tombstone, of a
  character not here; offset to text anchor; another's typing right after the text anchor's character; a revived
  character). A property takes a text anchor at every offset and then goes on editing on both replicas. After every
  event, it checks that every text anchor still resolves within the text, that no character visible then and now has
  changed sides, that text anchors keep their order, and that every offset reads back as itself. After a last
  exchange, both replicas give every text anchor the same offset.

The coverage floor of the crate is 98% (D3003), the lowest floor in `coverage.toml`.

## Assumptions

- Offsets count the kernel's `char`s (Unicode scalar values), paragraph breaks included, the unit of character ids
  (D3013) and of `PreviewData.caret` (D3120). The browser, which counts UTF-16 code units, converts at protocol 4's edge
  (#1053).
- A paragraph's text chunks hold no paragraph break, so a paragraph's text is its text chunks' texts joined.
- The text of a compose always held a break, made by its creating step (D3055). A text that never held one has no
  paragraphs, and its characters are in none. Texts without breaks, such as a cell's words or a text box, will need a
  read of their own (D3124, Taiga #1114).
- Tombstones are never pruned. If they are one day, text anchors after pruned characters must be moved first (D3123).

## Not done

- **A right-sticking text anchor** (`Before`), for a selection's end or a presence mark that should not take in typing
  at its end, has no user in the cut (D3123, Taiga #1110).
- **A paragraph-relative offset** (paragraph id and offset in it), which the browser's text view may want, is not built.
