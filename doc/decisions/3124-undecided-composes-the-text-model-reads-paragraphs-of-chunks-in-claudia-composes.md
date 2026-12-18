---
id: D3124
title: "The text model lives in claudia-composes and reads a text as paragraphs of chunks"
status: undecided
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
- When no break is visible, the text is one paragraph named by the first break of the sequence, a tombstone, as
  `Sequence::paragraph_of` names it. When nothing is visible at all, that paragraph is empty. A text that never held a
  break has no paragraphs.
- A paragraph's characters are **chunks**: visible characters, one after the other in what the text shows, with
  consecutive dots of one opening. The k-th character of a chunk is named by its first dot with the counter k more. A
  chunk may hold the characters of several steps of one opening, since an opening's counters go on from step to step.
  A chunk ends where the next visible character's dot does not follow its last one, and at a paragraph break. A
  tombstone between two characters ends none, since nobody reading the text sees it. Protocol 4 sends a chunk as a
  `TextRun` (D3013).

The model reads the history's characters only. Provisional ids and the characters of a live lock session live in the
document host and the typing window, not here (D3120, "What it changes").

**Notes.** *Why a crate.* The task (#1051) offered a crate for composes or a domain layer (#1035). The architecture note
already named the crate, and a crate keeps the engine apart from the server, as the layering wants. Moving the code into
a domain layer later is a move, not a rewrite.

*Words.* The task's "runs" are chunks. In the glossary, a run is a stretch written by one author. The vocabulary's
*Chunk* says that the text model's chunk may span steps of one opening, where the kernel's spans one step.

*The kernel read.* `paragraphs` walks the text once through `Sequence::elements`, tombstones included, which this
task made public (agreed with the coordinator of the P2P cut). The tombstones are needed for D3073. A text that shows
nothing but still holds its breaks, as after undoing an empty compose's creating step, is one empty paragraph named by
its first break. Visible characters alone cannot name that break. The walk is O(n) in the text's elements, tombstones
counted.

*Tests.* `crates/claudia-composes/tests/text/paragraphs.rs`, on content made by kernel replicas. Its property has two
replicas edit, insert at the head, delete breaks and undo, the creating step included. After every event it checks
each replica's paragraphs against the kernel: every visible character once, in order, with its dot and the paragraph
`paragraph_of` names. The paragraphs must be the visible breaks, and a chunk may end only for a reason.

*Second opinion (Fable).* Agreed on the crate, the floor and a pure function. On chunks, it agreed to widen the
vocabulary's word rather than add one, as long as the difference ("one opening", not "one step") is said explicitly. It
recommended a public kernel read of the whole sequence for the empty text and the cost, which this task added.
