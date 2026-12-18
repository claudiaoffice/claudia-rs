---
id: D3091
title: "A document host ends when no window holds its channel; a window that finds it ending waits and starts a new one"
status: undecided
applies-to: all
date: 2026-12-18
round: "E18.2 Server shell: the document host (#1043)"
supersedes: []
superseded-by: []
---

# D3091 · A document host ends when no window holds its channel; a window that finds it ending waits and starts a new one

A window **attaches** to a document's document host with one request, answered with what the replica has (its version
vector) and followed by every event from then on, and **detaches** when it is dropped. The windows' channel of
requests is held strongly only by windows, attached or attaching; `documents` holds it weakly. So the document host
ends exactly when its last window has detached and no window is attaching: its channel of windows' requests closes.
It then closes its replica and store, cleanly if it can (D3090), and then its other channels. Steps from connections
still waiting are dropped with them: a connection catches up again (D3162).

`documents` keeps, for each document, the document host it started last and a flag its watcher sets once that task
has ended, after a panic too. A window that finds no window holding the channel any more, or whose request is not
answered, waits until that document host has ended and starts a new one; so does a window that finds the flag set,
though a window of a document host that panicked may still hold its channel. So one store is never opened by two
document hosts, and the store's file is closed before it is opened again (`JsonLinesStore` refuses a second store on
one file, D3087).

Connections do not keep a document host open: it ends with its last window, and the connection's channel closes.
Taiga #1059 decides whether a connection on a document with no window starts and keeps one.

**Notes.** *Rejected: the document host telling `documents` that it ends.* That is a second path racing the first: a
window could attach between the message and the end. *Rejected: ending when the core has no window attached, and
dropping the attach requests still waiting,* the first form built: right, but it needs a retry for every request
dropped, and `documents` held the channel strongly, so the channel never closed and the loop had a branch that never
ran. With the channel held by windows alone, a window that is attaching keeps the document host open until it is
answered.

A document host that panics is found by its watcher, which logs it with no id or content (coding standards §6); its
windows' channels close with it, and the next window to attach starts a new document host from the store. Its
opening stays on the list (D3090). Second opinion (Fable): agreed; it proposed the watcher and the retry.
