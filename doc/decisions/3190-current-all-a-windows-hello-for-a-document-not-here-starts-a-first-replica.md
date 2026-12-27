---
id: D3190
title: "A window's hello for a document not here starts a first replica, made on the disk only when its creating step comes"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 A first replica from another device, for the first P2P cut (Taiga #1062)"
supersedes: []
superseded-by: []
---

# D3190 · A window's hello for a document not here starts a first replica, made on the disk only when its creating step comes

How a device gets a document it does not have from another device (the design skeleton's Q6):

- **What starts it.** A window's `hello` for a document id the data folder does not hold. `documents` opens a document
  host for that id with no folder, store or replica yet, and its diallers dial the device addresses given (D3161,
  D3164). Headless tests open one directly (`Documents::open_first_replica`).
- **The window waits.** Its welcome waits until a connection has caught up, up to a time limit; otherwise the `hello`
  fails with `not_found`, as for any document not here.
- **Nothing on the disk until the document comes.** The document's folder and file are made only when its creating
  step arrives from another device, so a typo in a link leaves nothing on the disk.
- **Any device that has it.** A replica never needs the author of a step: the device dialled may itself have got the
  document as a first replica (the chain of three, D3162).

**Notes.** Agreed by the owner on 2026-12-18 ("Agreed, option (a)", the design skeleton's Q6, Taiga #1062). Why: the
link is what Ana gives Ben. *Rejected:* (b) a command-line flag `--fetch <id>`, then windows as usual. How the cut
reads the details is D3191.

Extended, 2026-12-23, by D3220: the file made is a claudia file in the working folder, called as the document is.

Proposed to be superseded in part, 2026-12-27, by D3212, not yet agreed: a first replica starts when an offer that was accepted names
its document, not at a window's `hello`. What stands: nothing on the disk until the document comes, and any device that has it.
