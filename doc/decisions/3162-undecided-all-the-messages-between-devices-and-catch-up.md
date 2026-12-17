---
id: D3162
title: "The messages between devices; catch-up sends what the other's version vectors lack, then says so"
status: undecided
applies-to: all
date: 2026-12-17
round: "E18.9 The wire between devices, unencrypted, for the first P2P cut (Taiga #1058)"
supersedes: []
superseded-by: []
---

# D3162 · The messages between devices; catch-up sends what the other's version vectors lack, then says so

After the hellos (D3161) each end sends **have**: its step version vector and its lock version vector, of what it
stored and delivered only (D3050). Have may be sent again later, to ask anew.

**Catch-up.** On the other's have, an end sends, in this order:

1. the steps the other's step version vector lacks, in the order its store keeps them (`Store::missing_from`), so
   that each follows its parents. The connection reads them from the document host in parts, without subscribing,
   and counts what it sent as the other's; for the last part it asks for the rest and subscribes in one command (the
   architecture note), so that a long catch-up never fills the bounded channel of live events;
2. the lock entries the other's lock version vector lacks, in the order kept, and, if the other lacks what the floor
   counts (D3066), the floor, in one message, which the receiver takes in as one: the entries kept below the floor
   would be ignored if it came first, and entries after pruned ones would wait for good without it;
3. every acknowledgement it knows, its own and others';
4. the presence and previews it knows;
5. **caught up**.

Then it is **live**: every step and lock entry the document host delivers, made here or received from any peer, goes
to every connection of the document but the one it came from (P2P design, decision 7), in the order delivered.

| Kind | Carries | Sent | The receiver |
| --- | --- | --- | --- |
| hello | document id, run id, step formats read | first, once | D3161 |
| have | step and lock version vectors | after the hello; again to ask anew | starts or restarts catch-up |
| steps | sealed steps (id, bytes) | in catch-up and live | checks sizes (D3163); its document host unseals and `receive`s; passes on what was delivered |
| locks | sealed lock entries; in catch-up, the sealed floor too | in catch-up and live | as steps; entries and floor taken in together (Taiga #1029) |
| caught up | nothing | once, after catch-up | sends its own acknowledgement; counts the peer as current |
| acknowledgement | the replica id, step and lock version vectors | own: after taking in the other's catch-up, and after a release is taken in, at most every 5 s; all known: in catch-up | keeps it if it says more than those kept of that replica; passes it on as it came if so |
| presence | the opening id, a number that grows; a body with its format byte | on a change, and every 10 s | keeps the greatest number per opening; passes it on if newer |
| preview | the claim's id, a number that grows; a body with its format byte | while a lock session types | as presence, per claim; drops it if the claim is not here |
| ping | nothing | after 5 s without sending (D3164) | nothing |
| closing | a reason: version, not here, self, twice, step format, limit, malformed, quiet, stopping | before closing | logs it; the dialler picks its wait (D3164) |

**Acknowledgements** are keyed by a **replica id**: a random number per device and document, kept beside the store
like the author id. They are passed on as they came, never combined: of two from one replica, one that holds the other
replaces it; two that do not hold each other are both kept and both given to `prune_locks`, which asks that every
acknowledgement hold. They are not stored; catch-up sends them again.

**Presence** of one opening, with its author's id, name, colour and the places of its windows in its body, ends with
presence that has no places, sent when a window or the document host closes cleanly. Otherwise it is forgotten 30 s
after it last came, and at once when the only connection it came on closes. **Previews** are forgotten when their
claim's release is delivered, or when the claim is older than the longest session time (D3069). Neither is stored.
Outgoing, a connection keeps only the latest presence per opening and preview per claim, replacing one not sent yet,
so presence never fills a channel.

**Notes.**

*Have, apart from the hello.* Second opinion (Fable): it can be sent again to ask anew, and in M9 the proof of
membership goes between the hello and it (D3160), so a device shows what it has only to a member. Taiga #1058 puts the
version vector into the hello; the split changes where, not what.

*The floor with the entries.* A device that was no member when lock entries were pruned, such as one getting its
first replica, gets only the entries kept and would wait for the pruned ones of each opening for good
(`e18-1-locks.md`, "Joining from a pruned peer"). Fable found that the floor must come neither before the entries nor
apart from them. The kernel needs a call that takes both; Taiga #1029 builds it. A lock stream whose kept entries do
not fit one frame raises the frame limit (D3163).

*Caught up* tells an end when its acknowledgement means something, gives the tests of Taiga #1059 and #1062 a point to
wait for, lets a first replica show no window before it, and tells the program that a peer is there and current, which
P2P design decision 13 needs to tell work with a connection from work without one. Whether the cut applies decision 13
is Taiga #1063's.

*Acknowledgements are passed on* because pruning needs every member's (D3066), and in the chain of three devices of
Taiga #1062 the first and the third never meet. Not keyed by the opening id, which changes at every opening, so a
reopened device would be a new member that never acknowledges again; nor by the author id, as an author is not a
replica. A copied store would copy its replica id; the cut's stores never leave the data folder. Passing them on as
they came lets M9 sign them (D3160).

*Members, a safety problem for the owner* (Fable found it). If devices know different sets of members, they prune
differently, and replicas differ without an error: in the chain A, B, C, A knows only B; A prunes a released claim;
C still has the claim without its release, makes a step there after the longest time, and the step counts after the
release where the claim is kept and is not pending at A. So the cut should prune only when every device is given the
same full set of members, and by default prune nothing. Which replicas are members, and how a device learns them, is
Taiga #1060's; this is a question for the owner.

*Presence is keyed by the opening id*, random and new at every opening, so nothing about its numbers needs keeping
across a restart. It is forgotten at once only when the connection it came on alone closes: in a mesh its opening may
still be reached another way, and a device never makes up an end of someone else's presence. *Header and body:* the
key and the number are in the clear, the rest in a body with a format byte of its own, which Taiga #1061 fixes, so
that in M9 a device that is not a member can pass on a body it cannot read (decision 17). "Presence that has no
places", not "left": the glossary's *Leave* is ending one's place in a document.

*Passing on stops* because a device passes on only a step or entry it delivered, which happens once, and an
acknowledgement, presence or preview only when it is news to it, so a ring of devices ends.

Sketch of the kinds, as text (Taiga #1059 writes the code; the names are proposals):

```text
Hello           { document: Dot, run: u64, step_formats: Vec<u8> }
Have            { steps: VersionVector, locks: VersionVector }
Steps           { steps: Vec<SealedStep> }                  // SealedStep { id: Dot, bytes: Vec<u8> }
Locks           { entries: Vec<SealedLock>, floor: Option<Vec<u8>> }
CaughtUp
Acknowledgement { replica: u64, steps: VersionVector, locks: VersionVector }
Presence        { opening: OpeningId, number: u64, body: Vec<u8> }   // body: format byte, then author, name,
Preview         { claim: Dot, number: u64, body: Vec<u8> }           // colour, places; or the locked text
Ping
Closing         { reason: Reason }
```
