---
id: D3166
title: "Each connection has a buffer share, counted for the first that brought a step; a share dropped is asked anew"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.1 Limits on what other devices send, for the first P2P cut (Taiga #1028)"
supersedes: []
superseded-by: []
---

# D3166 · Each connection has a buffer share, counted for the first that brought a step; a share dropped is asked anew

How the document host keeps D3163's share of the causal buffer per connection, where D3163 leaves the reading open:

- **What counts.** A step that waits after it is taken in counts for the connection that brought it first: one step,
  and the length of its sealed bytes as they came, not the size of the unsealed step in memory. A step from no
  connection counts for none. A copy brought by another connection while the step waits is ignored by the kernel; that
  connection is noted.
- **Full.** A buffer share is full when it reaches the limit: 1,000 steps, or 16 MiB, counted after each step is taken
  in, the step just taken in included. Then every step of that share is dropped from the kernel and the record, the
  rest of the frame is still taken in, and the connection stays open.
- **Asked anew.** The connection whose share was dropped, and every attached connection noted for a copy of a step
  dropped, is sent `ConnectionEvent::AskAnew(have)`; the connection sends that have message at once, also after the
  other said caught up (D3162: "whenever an end wants to ask anew"). Before caught up a have follows each frame anyway,
  so the other may send one part more, whose steps are here already or wait again.
- **Closing.** When a connection detaches, its share is dropped the same way and the connections noted are asked anew;
  its frames not taken in yet are dropped with it.
- **Passing on.** Each step delivered goes to every subscribed connection but those that brought it (D3162): the
  connection of the frame for the step that came; for steps released from the buffer, the recorded first bringer and
  those noted for a copy. So two connections may be sent different lists from one delivery; one all of whose steps it
  brought is sent nothing. D3162 says "but the one it came from"; its proposed amendment of 2026-12-19 says "but all
  those that brought it".
- **A connection detached** has no buffer share: a frame from it still in flight, as from one dropped for falling
  behind, is not taken in, and the document host counts nothing for a connection not attached.
- **A connection asked anew whose channel is full** has fallen behind and is dropped (D3081), as when a step cannot be
  sent to it.

**Notes.** Proposed by Taiga #1028, not yet agreed by the owner; no peer protocol change. Second opinion (Fable):
agreed with each reading; suggested noting the connections that bring a copy, so that a step dropped with another's
share is not lost until a share fills again, and the test that a released step skips its bringer (#1059's review found
it went back to it). Fable also named a cost: a peer that sends steps that never become ready, after caught up, makes
this end drop and ask anew without end, and each ask makes the peer send everything lacking; the cost is the peer's
and this end's work stays bounded by the share. Closing such a connection after a number of drops would change D3163
("the connection stays"), and is left to Taiga #1030 (dishonest steps).
