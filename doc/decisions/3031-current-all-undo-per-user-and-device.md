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

Each user has undo and redo stacks per device: you undo what you did on this device. An undo is a new step, and stacks are derived from the history. Undoing a delete revives the deleted characters' tombstones, so they come back with their old ids; a character is visible only if every delete of it has been undone. Undoing a register sets the earlier value back only if the register still holds your value; otherwise the undo is refused by footprint (D3030) and consumes nothing. An undo is checked against every step the replica knows that is not in the undone step's past. Snapshots carry the undo units, so undo survives packing. A pending step can be undone like any other.

**Notes.** The P2P design had no decision on undo. Reviving keeps anchors, marks and proposals on the characters; a re-insert would make new ids. Characters typed and deleted within one lock session have no tombstones (D3028). In Python snapshots lost the undo of every step before them. Grilling of #1008, Q13 and Q13b.
