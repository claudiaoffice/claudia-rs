---
id: D3124
title: "The text model lives in claudia-composes and reads a text as paragraphs of chunks"
status: current
applies-to: composes
date: 2026-12-18
round: "E18.3 composes: text, reading text and anchors (#1051)"
supersedes: []
superseded-by: []
---

# D3124 · The text model lives in claudia-composes and reads a text as paragraphs of chunks

**Where.** The text model is the crate `crates/claudia-composes`, the engine of composes in the coding standards'
layering (§3). It sits above `claudia-core` and depends on nothing else. Later, `claudia-server` depends on it. It reads
from the kernel's content and knows nothing of the network, the store or the protocol. This is the name the
architecture note `doc/notes/p2p-cut-architecture.md` proposed and the owner agreed. Its coverage floor is 98%, the
lowest floor in `coverage.toml` (D3003).

**What it reads.** `paragraphs(&Sequence<char>)` is a pure function of a text, holding no state of its own. It returns
the text's paragraphs in order:

- A paragraph is named by its break (D3045) and holds its visible characters, the break left out. The characters before
  the first visible break come first in the first paragraph (D3073).
- When no break is visible, the text is one paragraph, named by `Sequence::paragraph_of`: the first break of the
  sequence, a tombstone. A text that never held a break has no paragraphs.
- A paragraph's characters are **chunks**: visible characters that stand next to each other with consecutive dots of one
  opening. The k-th character of a chunk is named by its first dot with the counter k more. A chunk may hold the
  characters of several steps of one opening, since an opening's counters go on from step to step. A deleted character,
  another opening's character or a paragraph break between two characters ends a chunk. Protocol 4 sends a chunk as a
  `TextRun` (D3013).

The model reads the history's characters only. Provisional ids and the characters of a live lock session live in the
document host and the typing window, not here (D3120, "What it changes").

**Notes.** *Why a crate.* The task (#1051) offered a crate for composes or a domain layer (#1035). The architecture note
already named the crate, and a crate keeps the engine apart from the server, as the layering wants. Moving the code into
a domain layer later is a move, not a rewrite.

*Words.* The task's "runs" are chunks. In the glossary, a run is a stretch written by one author. The vocabulary's
*Chunk* says that the text model's chunk may span steps of one opening, where the kernel's spans one step.

*Costs.* `paragraphs` reads every visible character's dot with one `Sequence::id_at` each, so it takes O(n log n) for n
characters, with the kernel's public reads only. A text that shows no character at all but still holds tombstone breaks
reads as no paragraphs. By D3073 it is one empty paragraph named by its first break, but the kernel's public reads
cannot find that break without a dot. Both wait for a kernel read of the whole sequence (deferred work).

*Tests.* `crates/claudia-composes/tests/text/paragraphs.rs`, on content made by kernel replicas. Its property has two
replicas edit, insert at the head, delete breaks and undo, the creating step included. After every event it checks
each replica's paragraphs against the kernel: every visible character once, in order, with its dot and the paragraph
`paragraph_of` names. The paragraphs must be the visible breaks, and a chunk may end only for a reason.

*Second opinion (Fable).* Agreed on the crate, the floor and a pure function. On chunks, it agreed to widen the
vocabulary's word rather than add one, as long as the difference ("one opening", not "one step") is said explicitly. It
recommended a public kernel read of the whole sequence for the empty text and the cost.
