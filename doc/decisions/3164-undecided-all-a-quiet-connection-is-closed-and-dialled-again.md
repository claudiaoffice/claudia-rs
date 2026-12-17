---
id: D3164
title: "A connection is quiet after 15 s without a byte; it is closed, and only its dialler dials again"
status: undecided
applies-to: all
date: 2026-12-17
round: "E18.9 The wire between devices, unencrypted, for the first P2P cut (Taiga #1058)"
supersedes: []
superseded-by: []
---

# D3164 · A connection is quiet after 15 s without a byte; it is closed, and only its dialler dials again

Each end sends a ping when it has sent nothing for 5 s, and closes a connection on which no byte came for 15 s, with
the reason "quiet". Bytes count, not whole frames, so a long frame on a slow network keeps its connection. A frame that
cannot be written within 15 s closes it too, as does a connection whose document host dropped it for falling behind
(the architecture note). These times are measured on a monotonic clock, not the wall clock that lock times use
(D3069).

When a connection closes, for any reason, its end forgets the presence that came only on it and drops what it brought
that still waits (D3162, D3163). Only the end that dialled dials again: after 0.5 s, doubling up to 30 s, each wait
with a random part, and back to 0.5 s once a connection reached caught up. After "limit" or "malformed" it waits
30 s at once; after "self" it stops for that address; after "twice" it does not dial again while the other connection
lives. A new connection begins with a hello, have and catch-up, so whatever went missing is sent again.

**Notes.** TCP's own keepalive was rejected: its default waits two hours, its settings differ per system, and it
misses a task that is stuck while its socket lives. A ping from each end, rather than a ping and an answer, needs no
state and notices a quiet connection at both ends. With 15 s, a device whose network is gone shows its people as gone
within 15 s, which suits presence (Taiga #1061). A ping is a frame of 5 bytes. The random part keeps two devices that
lost each other from dialling in step. Second opinion (Fable): agreed, with these numbers, counting bytes rather than
frames, and the closing reason choosing the wait. The numbers are first guesses, to be tried in Taiga #1064's tests
with faults.
