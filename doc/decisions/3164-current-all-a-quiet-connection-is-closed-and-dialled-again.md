---
id: D3164
title: "A connection is quiet after 3 s without a byte; it is closed, and its dialler dials again within a second"
status: current
applies-to: all
date: 2026-12-17
round: "E18.9 The wire between devices, unencrypted, for the first P2P cut (Taiga #1058)"
supersedes: []
superseded-by: []
---

# D3164 · A connection is quiet after 3 s without a byte; it is closed, and its dialler dials again within a second

**Health check.** Each end sends a ping when it has sent nothing for 1 s, and closes a connection on which no byte came
for 3 s, or whose writing made no progress for 3 s, with the reason "quiet". Bytes count, not whole frames, so a long
frame on a slow network keeps its connection. The connection's own task sends the pings and watches the times, and
never waits for the document host: a store that writes and syncs must not stall them (a runtime with several threads,
or the store's writes on a thread of their own, the architecture note's likely change). The times are measured on a
monotonic clock, not the wall clock that lock times use (D3069). A broken network or machine is so noticed within 3 s,
which leaves the rest of the 5 s that the owner's scenarios allow (`doc/specs/p2p-cut/two-devices.feature`) for the
document host to tell the windows. A program that is killed is noticed at once, as its system closes its connections.

**What the windows learn.** A document is connected to other devices while at least one of its connections has reached
caught up (D3162), so the "not connected" bar goes only once the words are in place. The document host tells its
windows each time that changes, and which peers are there, so that the connection indicator shows it; a protocol 4
event, for Taiga #1048 and #1061.

**When a connection closes,** for any reason, its end forgets at once the presence that came only on it, so the
others' carets go, and drops what it brought that still waits (D3162, D3163). It keeps the previews and the claims:
a vanished device's held words stay marked, with what it typed, until the longest time since its lock began (D3065),
and then go, by a deadline the document host keeps, since the kernel only answers when asked.

**Dialling again.** Only the end that dialled dials again: at once, after a random wait of up to 0.25 s, then every
1 s, each wait with a random part of a quarter either way. Each attempt gives up after 1 s without an answer. After
"limit", "malformed", "not here" or "step format" it waits 30 s; after "self" it stops for that address; after
"twice" it does not dial again while the other connection lives. A new connection begins with a hello, have and
catch-up, so whatever went missing is sent again. When the network comes back, an attempt that hangs gives up within
1 s, the next starts within 1.25 s, and a short catch-up on a LAN takes well under a second: caught up within about
3 s, inside the 5 s the scenarios allow.

**Notes.** Agreed with the owner on 2026-12-18 (Taiga #1058). The owner's scenarios (2026-12-17) ask that a broken
connection be noticed within 5 s, that presence come within 1 s, and that within 5 s of the network coming back the
carets and the words be there again. The first draft pinged after 5 s, closed after 15 s and waited up to 30 s between
attempts, which met none of them.

*Cost.* A ping is a frame of 5 bytes, about 70 with the headers of TCP, IP and Ethernet, sent only by an end that sent
nothing else that second. A connection at rest costs about 150 bytes a second both ways; 30 connections (10 documents,
3 peers) about 36 kbit/s, nothing on a LAN. A device on Wi-Fi wakes its radio every second, which costs battery. One
attempt a second to a peer that is gone costs one SYN a second per document and goes on until the document closes:
the scenarios set no bound on how long the network may be gone, so without a signal from the system that the network
is back the attempts can never slow down. That is the price of the 5 s, nothing on a LAN; across routers it is the
later transport's question (D3160, Taiga). With one connection per document (D3161), each pays for its own health
check; one per pair of devices would be cheaper with many documents open.

*Risk.* A device too busy to run its connections' tasks for 3 s, or a Wi-Fi hiccup longer than that, closes a connection
that would have lived: the carets blink away, and since the dialler dials again at once, a catch-up of what both lack
follows within a second or two. A longer silence would not help much: after a short outage TCP's retransmissions wait
longer each time, so the silence an end sees can be about twice the outage. The 1 s and the 3 s are first guesses, to be
measured in Taiga #1064's tests with faults, as the owner agreed; 4 s still meets 5 s, with under a second left for the
window.

*Clock skew, accepted for the cut* (the owner, 2026-12-18). A claim's time is its author's wall clock, and a device
holds the claim until that time plus the longest time on its own clock (D3065). A peer whose clock is ahead keeps its
marks that much longer on the others; one behind by more than the longest time (10 s in the scenarios) has marks that
never show. The document host ends a mark no later than its arrival plus the longest time, on the monotonic clock, which
covers a clock ahead. A clock behind needs a rule in the kernel that every replica applies alike, which the owner still
wants: Taiga #1108. Every time written to a file or sent between devices is UTC, never local time (Taiga #1107). Tests
with skewed clocks check both, in Taiga #1064.

Rejected: TCP's own keepalive, whose default waits two hours, whose settings differ per system, and which misses a
task that is stuck while its socket lives; a ping and its answer, where a ping from each end needs no state and notices
a quiet connection at both ends; dialling at once when the system says its network came back, which differs per
system. Without the 1 s on each attempt, a SYN into a broken network waits for the system's retries, about two minutes
on Linux. The random part keeps two devices that lost each other from dialling in step.

Second opinion (Fable): on the first draft, agreed with pings in the protocol, counting bytes, and the closing reason
choosing the wait. On the timing for the scenarios: 3 s rather than 4 s; no progress in writing for 3 s; pings never
waiting for the document host; dialling again at once, then every second, as doubling to a cap of 1 s does nothing;
30 s after "not here" and "step format" too, or ten documents a peer lacks cost ten hellos a second for good;
"connected" meaning caught up; and found the clock skew and the deadline the host must keep.

Proposed amendment, 2026-12-19 (Taiga #1053), not yet agreed by the owner: the "not connected" bar follows whether
the device is apart, which protocol 4 says beside `connected` (D3129); a device that never met another for the document
shows no bar (the design skeleton's Q1).
