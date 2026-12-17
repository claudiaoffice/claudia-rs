---
id: D3031
title: "Undo per user and device; tombstones revived"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3031 · Undo per user and device; tombstones revived

Each user has undo and redo stacks per device: you undo what you did on this device. An undo is a new step, and stacks are derived from the history. Undoing a delete revives the deleted characters' tombstones, so they come back with their old ids; a character is visible only if every delete of it has been undone. Undoing a register sets the earlier value back only if the register still holds your value; otherwise the undo is refused by footprint (D3030) and consumes nothing; Ctrl-Z then skips that unit and undoes the topmost one allowed (D3059). An undo is checked against the steps of the branch it is made on that are not in the undone step's past (D3059). Snapshots carry the undo units, so undo survives packing. A pending step can be undone like any other.

**Notes.** The P2P design had no decision on undo. Reviving keeps anchors, marks and proposals on the characters; a re-insert would make new ids. Characters typed and deleted within one lock session have no tombstones (D3028). In Python snapshots lost the undo of every step before them. Grilling of #1008, Q13 and Q13b. Amended 2026-12-16 with the owner: the check covers the undo's own branch only, not every step the replica knows, and a refused unit is skipped instead of blocking the stack (E18.1, Taiga #1012). Superseded in part, 2026-12-17, by D3059: gone is "only if the register still holds your value"; an undo of a set is refused when a step of its branch that is not in the undone set's past set the same register, whether that set now stands or lost, as a set made at once that lost does, the undoing author's own later steps on the device that had seen it excepted. What stands: undoing a set sets back the value it replaced, and a refused undo makes no step, consumes nothing and is skipped (E18.1, Taiga #1083).

Superseded in part, 2026-12-17, by D3074: gone is "per device"; the stacks are per author and opening, so you undo what
you did in this opening of the replica, back to its start. What stands: an undo is a step, the stacks are derived from
the history, tombstones are revived, and the rest as amended above.
