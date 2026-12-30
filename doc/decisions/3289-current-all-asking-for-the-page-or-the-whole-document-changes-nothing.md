---
id: D3289
title: "Asking for the page or the whole document ends nobody's typing"
status: current
applies-to: all
date: 2026-12-30
round: "E18.10 Import, export, printing: slice L (Taiga #1239)"
supersedes: []
superseded-by: []
---

# D3289 · Asking for the page or the whole document ends nobody's typing

1. `page` and `snapshot` change nothing: no typing ends, no step is made, and the history has no line of it.
2. A snapshot has the text as its window holds it. What the window is typing is in it under its provisional ids, which that window knows and which
   `named` renames later, as always (D3120).
3. The text, the page and the version of a snapshot are read at one moment. The version counts steps, so it doesn't count
   words still being typed.
4. `paragraphs` ends the window's typing first, as before.

**Notes.** *Why.* Ana opens the print preview in the middle of a sentence. Her typing then splits in the history just because she looked.
D3120 says that a snapshot may show provisional ids later; now it does.

*For the preview.* What others are typing is not in a snapshot. An export lays it over the text (D3258), and the preview has to do the same.

Second opinion (Fable): no contradiction to D3120. It would leave the ids out of a snapshot; they stay, as every text in protocol 4 has them.
Agreed by the owner on 2026-12-30.
