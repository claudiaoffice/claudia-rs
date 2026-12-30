---
id: D3265
title: "A step is kept once the one before it in its opening is, and delivered once what it follows is; the file gives the order"
status: current
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: the keeper (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3265 · A step is kept once the one before it in its opening is, and delivered once what it follows is; the file gives the order

A locked document can't see what a step follows (D3188). So storing no longer waits for it.

- **Kept.** A step or lock entry is kept, as it came, once the one before it in its opening is kept. Then it goes to every other
  connection. The *have* (D3162), catch-up and passing on count what is kept. The kernel's `Keeper` does this. Of a step it knows only
  which dots it takes.
- **Delivered.** A kept step is delivered once its parents are. For a lock entry it is the steps it follows, and for a release its claim
  too. Acknowledgements, the text and the history count what is delivered.
- **The order.** Of what can be delivered, what was kept first goes first. So the file gives the order of delivery: a document opened
  again has it as it was live. A file may hold a step before one it follows. Out of place is only what comes before the one before it in
  its opening, or twice: then the file counts as damaged.
- **Buffer shares** (D3163) count only what waits for the one before it in its opening. A kept step that waits has its bytes in the file and
  its id in memory. It stays when the connection that brought it goes.
- **Asking anew.** While kept steps or entries wait, every connection caught up is asked anew after 2, 4, 8, 16 and 32 seconds, and then no
  more until something else waits or somebody connects. That begins it anew, but never puts it off. A device could name parents that never existed.
- **One's own opening.** A step or entry of this device's own opening that comes from outside is passed over if it can't be delivered at once.
  It would take the id of the next one made here. So is one that follows a step or claim of this opening that is not made yet.

The protocol between devices becomes 0.3, as catch-up no longer promises that each step comes after what it follows. An older claudia may
call a file with such a step damaged. The format stays 3, as E18.9 raises it anyway.

**Notes.** Changes D3050 (a step was stored just before it was delivered), D3162 (what *have* counts, asking every 2 seconds) and D3163
(what fills a buffer share). *Example.* Ben's step follows Ana's, and reaches Carol first. Her device keeps it and passes it on, but shows
it only once Ana's is there. *A release kept before its claim* must not be lost at opening: opening and receiving use the same code. The
design is `doc/notes/e18-9-keeper.md`, agreed on 2026-12-29. Second opinion: Fable. Agreed with the
owner on 2026-12-29.

Changed in part by D3279 (2026-12-30): what its opening didn't sign, or what doesn't follow the one before it, is passed over and not kept.
