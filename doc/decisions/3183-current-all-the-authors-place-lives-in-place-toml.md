---
id: D3183
title: "Where the author works lives in the document's folder as place.toml"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Offline and back, for the first P2P cut (Taiga #1063)"
supersedes: []
superseded-by: []
---

# D3183 · Where the author works lives in the document's folder as place.toml

The document's folder gains `place.toml`, TOML naming its format first and written atomically as `openings.toml` is
(D3086), never in `document.jsonl`. It holds:

- `branch`: `"main"`, or the dot of the author's branch kept after "both wrote" (D3057, D3180), dots written as D3110
  writes them; with `merging`, the author's offline branch that waits to be merged into main (D3182);
- `has_met`: whether a connection of this document ever caught up here, or it came as a first replica (D3181);
- `[apart]`, while the device is apart: `on = "main"` with `from`, the heads H its offline branch starts from, and
  `started`, that branch's first step once made (D3120, stored before the live session is ended); or `on = "kept"`, apart
  on the kept branch, where the author stays and its sessions claim nothing;
- `[[others]]`: each branch another device wrote while apart, as its note named it (`branch`; `author`, the author of
  the first of its steps this device lacked at the meeting, so that their presence can name them later; and `name` once
  known), so that the note survives a reload and a restart (D3184).

The branch is kept apart from being apart, so a device on a kept branch can go apart again. The place is read after
crash recovery, so that an apart H includes the recovered result. An offline branch whose first step was made but not
stored before a kill is found again by that step: the author's step that starts a branch of its own on exactly H. A
place file that cannot be read, or of a newer format, keeps the document closed and is left as it is, as the folder's
other files are (D3086). A device that goes apart while its merge waits starts its offline branch from that branch's heads
too. When the place cannot be stored, the document closes until the program restarts, as when its store fails (D3093): a device
that went apart without it would forget its branch at a kill.

**Notes.** The owner's answer to the design skeleton's Q5, 2026-12-18 ("Agreed"). Rejected: fields in `openings.toml`,
which is about openings not closed cleanly. `merging` and `[[others]]` follow from D3182's waiting merge and the owner's
answer of 2026-12-20 (D3184); a place file without them reads as before. Amends D3086's list of the folder's files.
Taiga #1063.

Amended by D3228 (Taiga #1211, 2026-12-24): `came_as_a_file` says that the file came from elsewhere and the document met no device since;
an offline branch not started yet starts from main as it is when the document opens.
