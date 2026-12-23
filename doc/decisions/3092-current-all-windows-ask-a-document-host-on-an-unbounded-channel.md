---
id: D3092
title: "Windows ask their document host on one unbounded channel; connections on a bounded one"
status: current
applies-to: all
date: 2026-12-18
round: "E18.2 Server shell: the document host (#1043)"
supersedes: []
superseded-by: []
---

# D3092 · Windows ask their document host on one unbounded channel; connections on a bounded one

The windows of a document share one channel of requests to its document host, unbounded; the connections share
another, bounded (64 requests), so that a connection sending a long catch-up waits for the document host instead of
filling its memory. The document host serves the windows' channel first (D3081). Each window's channel of events is
bounded (64 events) and filled without waiting; a window whose channel is full has fallen behind and is detached, and
its channel is closed once it has read what is in it (D3081).

**Notes.** A window detaches when it is dropped, and a `Drop` cannot wait for room in a bounded channel: a detach
lost would leave the document host keeping a window that is gone, until it next sends to it. A window's requests are its person's, one typing request at a time
answered before the next (the finding of D3120's spike), so the windows' channel holds a few requests per window at
most. If #1042 lets a window send without waiting for answers, its WebSocket reader is the place to bound that.

*Rejected: a bounded channel with the detach sent by `try_send`,* which loses the detach when the channel is full.
*Rejected: watching each window's channel of events for being closed,* which needs a future per window in the
document host's loop for what one message does.

The sizes are first guesses, to be measured by M2's load test.

Agreed by the owner on 2026-12-19, as written (decisions review, D3090–D3093 together: "Agree all four").

Superseded in part, 2026-12-23, by D3119: a window's channel holds 128 events instead of 64, as a step now sends two. The
rest stands.
