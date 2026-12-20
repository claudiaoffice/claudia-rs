---
id: D3106
title: "A window is served one request at a time, the events it caused before its answer; other methods are not in this build"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the window's WebSocket (#1042)"
supersedes: []
superseded-by: []
---

# D3106 · A window is served one request at a time, the events it caused before its answer; other methods are not in this build

The window task serves a window's requests one at a time, in the order they come. While it waits for its document
host's answer it sends the window the events that come meanwhile, and once the answer is there, every event already
waiting: those the request caused, as the document host sends them before it answers (D3005). `look` and `presence` are
not answered by the document host; `look` is answered once a read of the version, sent after it on the same ordered
channel, is answered, so that `named` for a session it ended comes before its answer.

The cut serves `ping`, `replace_text`, `look`, `presence` (the window's selection: the first text region), `paragraphs`
and `snapshot`. Every other method of protocol 4's table is refused with `not_in_this_build` (D3128), a name protocol 4
does not have with `unknown_method`, and `hello` once welcomed with `bad_request`. A frame that is no request, or a
binary frame, is refused with `bad_request` (its `id`, or null) and the `WebSocket` stays open.

**Notes.** One request at a time bounds what one window asks of its document host, which D3092 left to the window's
reader: the windows' channel is unbounded. It costs nothing in the cut, as the web sends one edit at a time (D3120).
Reading the events while waiting keeps a window's bounded channel of events (D3092) from filling during a request.
*Rejected:* answering `look` at once, which put `named` after the answer, against D3005 (found by its test). Taiga #1042.

Agreed by the owner on 2026-12-19, as written (decisions review).
