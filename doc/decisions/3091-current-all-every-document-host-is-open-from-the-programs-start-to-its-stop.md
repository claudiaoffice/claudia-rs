---
id: D3091
title: "Every document host is open from the program's start to its stop, with or without windows"
status: current
applies-to: all
date: 2026-12-18
round: "E18.2 Server shell: the document host (#1043)"
supersedes: []
superseded-by: []
---

# D3091 · Every document host is open from the program's start to its stop, with or without windows

*The owner, 2026-12-18, "Agreed, option (c)" (Taiga #1043; the design skeleton, Q2):* when the program starts, it
opens every document in its data folder, recovering first (Taiga #1045). Each document host stays open, with its
connections, until the program stops, whether or not a window is open. A store that fails closes its document
earlier (D3093). So every replica stays current and passes
steps on, and what one person sees never depends on another's windows.

How it is built:

- **Start.** `Program::serve` opens every document before it serves: each folder of `<data>/documents/` whose name is
  a document's id and which holds `document.jsonl`. A document that cannot be opened is logged, without its id, and
  refused, with the reason, until the program restarts (D3093).
- **Windows.** A window **attaches** with one request, answered with what the replica has and followed by every event
  from then on, and **detaches** when it is dropped: only that window is dropped.
- **Stop.** When serving ends, `Documents::stop` tells every document host to stop and waits until each has closed its
  replica and store, cleanly if it can (D3090), and then its channels; their windows' channels close.
  Once the program stops, no document is opened again: a window that attaches is refused (`Error::Stopping`).
- **A panic** stays in its document (D3081): a watcher logs it and marks the document host ended; the next window to
  attach starts a new one from the store. A window starts a new one once at most: if that one ends before it answers
  too, as when it panics as it opens, the window is refused (`Error::DocumentHostEnded`). A new one is started only once the last has ended, so one store is never
  opened by two document hosts (`JsonLinesStore` refuses a second store on one file, D3087).

**Notes.** *Rejected by the owner:* (a) closing a document host with its last window, under which Ben closing a window
could put Ana's device apart, and which #1043 first built; (b) staying open once opened in a run. Going back to
opening on demand changes only `documents`. M2's load test measures the cost of a replica in memory and of one
connection per peer and document.

A step a connection passed in is dropped if the document host stops before it takes it; the connection catches up
again (D3162).

Second opinion (Fable), on the first form: the watcher and the retry, kept here.

Agreed by the owner on 2026-12-19, as written (decisions review, D3090–D3093 together: "Agree all four").
