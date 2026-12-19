---
id: D3124
title: "The text model lives in claudia-composes and reads a text as paragraphs of text chunks"
status: current
applies-to: composes
date: 2026-12-18
round: "E18.3 composes: text, reading text and anchors (#1051)"
supersedes: []
superseded-by: []
---

# D3124 · The text model lives in claudia-composes and reads a text as paragraphs of text chunks

**Where.** The text model is the crate `crates/claudia-composes`, the engine of composes in the coding standards'
layering (§3). It sits above `claudia-core` and depends on nothing else. Later, `claudia-server` depends on it. It reads
from the kernel's content and knows nothing of the network, the store or the protocol. This is the name the
architecture note `doc/notes/p2p-cut-architecture.md` proposed and the owner agreed. Its coverage floor is 98%, the
lowest floor in `coverage.toml` (D3003).

**What it reads.** `paragraphs(&Sequence<char>)` is a pure function of a text, holding no state of its own. It returns
the text's paragraphs in order:

- A paragraph is named by its break (D3045) and holds its visible characters, the break left out. The characters before
  the first visible break come first in the first paragraph (D3073).
- When no break is visible, the text is one paragraph named by the first break of the sequence, a tombstone, as
  `Sequence::paragraph_of` names it. When nothing is visible at all, that paragraph is empty. A text that never held a
  break has no paragraphs.
- A paragraph's characters are **text chunks** (`TextChunk`): visible characters, one after the other in what the
  text shows, with consecutive dots of one opening. The k-th character of a text chunk is named by its first dot with
  the counter k more. A text chunk may hold the characters of several steps of one opening, since an opening's counters
  go on from step to step. A text chunk ends where the next visible character's dot does not follow its last one, and
  at a paragraph break. A tombstone between two characters ends none, since nobody reading the text sees it. Protocol 4
  sends a text chunk as a `TextRun` and a `Paragraph` as a `TextParagraph` (D3013).

The model reads the history's characters only. Provisional ids and the characters of a live lock session live in the
document host and the typing window, not here (D3120, "What it changes").

**Notes.** *Agreed* with the owner on 2026-12-18 (Taiga #1051), as written.

*Why a crate.* The task (#1051) offered a crate for composes or a domain layer (#1035). The architecture note
already named the crate, and a crate keeps the engine apart from the server, as the layering wants. Moving the code into
a domain layer later is a move, not a rewrite.

*Words.* The task's "runs" are text chunks. In the glossary, a run is a stretch written by one author. The owner chose
the names on 2026-12-18: a *text chunk* may span steps of one opening, where the kernel's *step chunk* spans one step,
and each has its own entry in the vocabulary. `Paragraph` stays, being the glossary's word.

*Texts without breaks.* A text that never held a break has no paragraphs. In a compose this never happens, since the
creating step inserts the first break (D3055). Other texts may hold no break, such as a cell's words or a text box:
they will need a read of their own when they come (Taiga #1114).

*The kernel read.* `paragraphs` walks the text once through `Sequence::elements`, tombstones included, each a
`SequenceElement`, which this task made public and read-only (agreed with the coordinator of the P2P cut). The
tombstones are needed for D3073. A text that shows nothing but still holds its breaks, as after undoing an empty
compose's creating step, is one empty paragraph named by its first break. Visible characters alone cannot name that
break. The walk is O(n) in the text's elements, tombstones counted.

*Tests.* `crates/claudia-composes/tests/text/paragraphs.rs`, on content made by kernel replicas. Its property has two
replicas edit, insert at the start of the text, delete breaks and undo, the creating step included. After every event it
checks each replica's paragraphs against the kernel: every visible character once, in order, with its dot and the
paragraph `paragraph_of` names. The paragraphs must be the visible breaks, and a text chunk may end only for a reason.

*Second opinion (Fable).* Agreed on the crate, the floor and a pure function. On chunks, it first agreed to widen the
vocabulary's word rather than add one, as long as the difference ("one opening", not "one step") was said explicitly;
the owner's names later made that two words. It
recommended a public kernel read of the whole sequence for the empty text and the cost, which this task added.

Proposed amendment, 2026-12-19 (Taiga #1113), not yet agreed by the owner: wording only, protocol 4 sends a text
chunk as a `TextChunk`, no longer a `TextRun` (D3135).
