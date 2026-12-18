---
id: D3093
title: "A store that fails closes its document until the program restarts"
status: undecided
applies-to: all
date: 2026-12-18
round: "E18.2 Server shell: the document host (#1043)"
supersedes: []
superseded-by: []
---

# D3093 · A store that fails closes its document until the program restarts

*The owner, 2026-12-18 (the design skeleton's Q10):* when a write to a document's store fails, the document closes
until the program restarts: its windows and connections are closed, and opening it again in the same run is refused.

How it is built:

- The document host passes on what the kernel delivered before the failure (D3050), then ends. It closes its replica
  and store, not cleanly: its opening stays on the list of openings not closed cleanly (D3074, D3090), for recovery at
  the restart (Taiga #1045). Its windows' and connections' channels close.
- `documents` marks the document as failed: a window that attaches is refused with `Error::StoreFailed`, which says to
  start claudia again; a connection finds no document host. Other documents go on.
- The failure is logged once, without the error, which names the document's file (coding standards §6).

**Notes.** A store that failed a flush refuses every later write until it is opened again, and the system may still
hold the failed line in its cache, which a store opened again in the same run would read and write after (D3087). Going
on reading-only would keep windows open on a replica that can no longer take a step, and steps from connections would
pile up in memory. *Rejected: opening the store again at once,* for that reason. Telling the window why it is closed
(a protocol 4 close code) is Taiga #1042's and #1048's.
