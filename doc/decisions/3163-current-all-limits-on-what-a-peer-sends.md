---
id: D3163
title: "Limits on what a peer sends hold where a step is made too; what waits too long is dropped and asked for again"
status: current
applies-to: all
date: 2026-12-17
round: "E18.9 The wire between devices, unencrypted, for the first P2P cut (Taiga #1058)"
supersedes: []
superseded-by: []
---

# D3163 · Limits on what a peer sends hold where a step is made too; what waits too long is dropped and asked for again

The limits are constants of the peer protocol's major version (D3160), the same on every device:

| What | Limit | Checked by |
| --- | --- | --- |
| Preamble and hello | within 5 s of the connection opening | `connection` |
| A frame | 5 MiB, read from its length before anything is allocated | `connection` |
| The bytes of one sealed step or lock entry | 4 MiB | `connection` |
| Parents of one step or lock entry | 1,024 | the document host, when it unseals |
| Steps and lock entries one connection brought that wait in the causal buffer | 1,000, or 16 MiB | the document host |
| Openings with presence, per document | 256; presence of more is not kept | the document host |
| Previews whose claim is not here yet, per connection | 64; more are not kept | the document host |
| A presence or preview body | 64 KiB; a larger one is not kept | `connection` |

**Where a step is made.** A step or lock entry larger than the limit, or with more parents, is never made: the program
refuses it where it would be made, with the same numbers. Otherwise its maker would have it, no peer would take it,
every later step of that opening would wait behind it everywhere, and catch-up would offer it again without end.

**Broken limits.** A frame too long, bytes that are not a sealed step or entry of a format the receiver reads, or too
many parents can never be taken in, as no honest device makes them: the receiver closes the connection with the
reason "limit" or "malformed", and the dialler waits its longest before dialling again (D3164).

**A full share of the causal buffer.** Steps and lock entries wait in the causal buffer until what they follow is
here. An honest peer sends in the order its store keeps (D3162), so what it brings waits only while what it follows
is on its way over another connection. When the steps and entries one connection brought that wait reach the limit,
the document host drops them and the connection sends have again (D3162): the receiver puts into its version vectors
only what it delivered, so the peer's catch-up offers the dropped ones again. When a connection closes, what it
brought that still waits is dropped too. Presence and previews over their limits are not kept, and the connection
stays: they are never stored and come again.

**Notes.** Agreed with the owner on 2026-12-18 (Taiga #1058). Taiga #1028 left these to the wire decoder: "A cap without
a way to get a dropped step back would lose legitimate steps for good." Have is that way back: nothing is dropped
without the peer being asked again for what is missing. A share per connection, rather than one cap for the buffer,
means a peer that sends steps that never become ready, such as steps after parents that never exist, fills only its own
share and loses it; one cap would let it crowd out honest peers' steps for good. The kernel needs a way to drop waiting
steps and lock entries by id, and the document host to remember which connection brought which; Taiga #1028, built with
Taiga #1059.

Second opinion (Fable): the limits must hold where a step is made, or a step larger than any peer takes stalls its
opening for good; a broken limit can never be accepted, so offering it again is pointless; `connection` checks bytes
only, as in M9 a device passing on ciphertext can check nothing else. Raising a limit later must reach receivers
before makers; lowering one is a break, so a new major version.

A single step of the largest size holds presence back while it travels (D3162), about 40 ms on a gigabit LAN and
seconds on slow Wi-Fi: an exception accepted for the cut; splitting a step over frames would take new kinds, a later
minor version. The body limit for presence and previews is 64 KiB (Fable), as they are sent first and often.

The numbers are first guesses, to be measured in Taiga #1064's tests with faults, as the owner agreed. Until the first
stable release any change is a new minor version. After it, the step size and the parent count are hard to lower, as
existing steps could no longer travel, and raising them takes receivers first, then makers; the body limit is easy to
lower; the waiting share and the counts are each device's own and free to change. A sealed step of 4 MiB holds a paste
of about four million characters; a larger paste is refused in the cut with a message saying so, and splitting it is the
domain's later choice. 1,024 parents means as many heads made at once on one branch. The frame is the largest step and
room for the message around it; a hello and a have stay far below it, as version vectors grow 16 bytes per editing
opening (D3074), about 160 KB after 10,000. Rates, such as how much a peer may send in a minute, wait for peers that are
known (M9). Dishonest steps within the limits are Taiga #1030's.

Superseded in part by D3272, agreed with the owner on 2026-12-29: the 5 seconds are for TLS as well. What stands: everything else.

Changed in part by D3265 (2026-12-29): a buffer share counts only what waits for the one before it in its opening.

Changed in part by D3267 (2026-12-29): a step or lock entry with more parents than the limit is no longer refused. It is kept, passed on
and delivered nowhere.

Changed in part by D3279 (2026-12-30): while nobody is signed in, a device can bring only so many new openings and so much of what they made.

Changed in part by D3321 (2026-12-30): the body of a presence or preview has at most 68 KiB as it travels, and one connection brings at most 64 presences that can't be read.
