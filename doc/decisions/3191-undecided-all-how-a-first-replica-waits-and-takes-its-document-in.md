---
id: D3191
title: "How a first replica waits and takes its document in: 10 s for a window, the creating step first, open until the program stops"
status: undecided
applies-to: all
date: 2026-12-20
round: "E18.9 A first replica from another device, for the first P2P cut (Taiga #1062)"
supersedes: []
superseded-by: []
---

# D3191 · How a first replica waits and takes its document in: 10 s for a window, the creating step first, open until the program stops

The readings the cut takes of D3190, where it leaves them open:

- **Only in a program that dials others.** A window's `hello` for a document not here starts a first replica only
  when the command line names at least one `--device`; without one nothing could bring it, and the `hello` fails with
  `not_found` at once, as before.
- **The time limit is 10 s** per window, from its `hello` (`FIRST_REPLICA_WITHIN`): ten of D3164's one-second dial
  attempts, and a whole catch-up of a cut-sized document.
- **Before the document comes**, the document host answers each connection as a replica that holds nothing: an empty
  have message, an empty last part of catch-up (which subscribes the connection to live steps), and caught up. It
  keeps each connection's first have message, whether it said caught up, and up to 64 presences and previews that
  came, as the other end sends its presence before its steps (D3162). Lock entries that come before any step are not taken in, and the empty have it answers with says so; it
  answers a lock catch-up with nothing. It serves no fingerprint and makes no step.
- **The creating step first.** The first frame of steps must begin with the document's own creating step: a step whose
  dot is the id dialled for, with no parents, starting main (D3055, D3110). Anything else closes that connection
  "malformed", takes nothing in, and the first replica waits on for another connection.
- **The document comes.** With that frame the folder is made and the document opened empty (D3090), every connection
  is taken over as it stands, under the key it had, keys going on after every one given before, a caught up said before is told again, as if
  said then, so that the device acknowledges and counts the document met (#1063), the presences kept are handed in, and the
  frame is taken in step by step as any other. A folder whose opening fails is removed again, as for a create.
- **When a window is welcomed.** Once the document has come, a connection has said caught up, and no frame of steps
  waits to be taken in. A caught up said by a device that had nothing yet counts too: what comes later from it comes
  as live steps, so such a window may be welcomed with the first part only, and is sent the rest as events.
- **It stays open until the program stops**, like every document host (D3091), with its diallers, also when nothing
  ever comes: a window that comes later waits again, and a document that comes later is taken in. A typo then costs one
  dial per device every 30 s, which the other end closes "not here" (D3164), and nothing on the disk.

**Notes.** Proposed by Taiga #1062, not yet agreed by the owner. *Rejected:* ending a first replica's document host
when its time limit passes, which would end its diallers too (#1132 starts them once per document and run) and make a
later window wait on a dialler resting 30 s after "not here"; refusing a caught up from a device that had nothing,
which would leave a third device of a chain unable to welcome a window until a new connection.

Proposed to be superseded in part, 2026-12-27, by D3212, not yet agreed: gone is the first point, the tie to `--device`. The ten
seconds are for a window that asks for a document while it is being fetched. The rest stands.
