---
id: D3034
title: "Joining paragraphs is not a removal that crosses work"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3034 · Joining paragraphs is not a removal that crosses work

Deleting a paragraph break (Backspace or Delete that joins two paragraphs) does not go to a branch when someone set a property of that paragraph at the same time. The joined paragraph keeps the first paragraph's properties; the concurrent write stays on the tombstoned break, in the history, and undoing the join revives it. The same holds for a mark set inside text that is deleted.

**Notes.** Clarifies P2P design, decision 14: a tombstone that undo can revive counts as kept, so nothing is lost and decision 12 needs no branch. Read literally, decision 14 would make an ordinary Backspace a branch, right in the M3 slice. Grilling of #1008, Q17. Amended 2026-12-16 with the owner, wording only: "paragraph marker" became "paragraph break" (Taiga #1022).
