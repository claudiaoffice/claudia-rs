---
id: D3093
title: "A store that fails closes its document until the program restarts"
status: current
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
- The failure is logged, without the error, which names the document's file (coding standards §6).
- A document that cannot be opened, at the start or later, is refused the same way until the program restarts, with
  the reason (`Error::Document`). Its document host ends at once, and every request sent to it, of any kind, is
  dropped with its channels, so that nothing waits on it.

**Notes.** A store that failed a flush refuses every later write until it is opened again, and the system may still
hold the failed line in its cache, which a store opened again in the same run would read and write after (D3087). Going
on reading-only would keep windows open on a replica that can no longer take a step, and steps from connections would
pile up in memory. *Rejected: opening the store again at once,* for that reason. *Rejected for a document that
cannot be opened: a document host that stays to answer attaches with the error,* the first form built, which matched
only attaches, so that another request ended its answering and every later attach waited for good (found by Taiga
#1049); and trying again at each window, which would read a damaged file again and again. Telling the window why it is closed
(a protocol 4 close code) is Taiga #1042's and #1048's. A panic between a write and its flush is not covered: the
document host started again after a panic opens the store again in the same run, which this decision refuses after
a failed write. The risk is small, as the store returns errors rather than panicking.

Agreed by the owner on 2026-12-19, as written (decisions review, D3090–D3093 together: "Agree all four").

Amended by D3225 (Taiga #1210, 2026-12-23): a write refused because somebody else changed the document's file closes the document
only until the file is opened again, and a document that could not be opened is tried again once its file changed.
