---
id: D3162
title: "The messages between devices; catch-up sends what the other's version vectors lack, then says so"
status: current
applies-to: all
date: 2026-12-17
round: "E18.9 The wire between devices, unencrypted, for the first P2P cut (Taiga #1058)"
supersedes: []
superseded-by: []
---

# D3162 · The messages between devices; catch-up sends what the other's version vectors lack, then says so

After the hellos (D3161) each end sends **have**: its step version vector and its lock version vector, of what it
stored and delivered only (D3050). Have is sent again after each part of catch-up is taken in, and whenever an end
wants to ask anew.

**Catch-up.** On the other's first have, an end sends the presence and previews it knows, then catch-up, one part per
have, so that at most one part is ever ahead of presence, on the network and in the other's store:

1. the steps the other's step version vector lacks, in the order its store keeps them (`Store::missing_from`), so
   that each follows its parents: at most 64 KiB or 200 steps a part, or one larger step alone. The connection reads
   each part from the document host without subscribing; for the last part it asks for the rest and subscribes in one
   command (the architecture note), so that a long catch-up never fills the bounded channel of live events;
2. once no step is lacking: the lock entries the other's lock version vector lacks, in the order kept, and, if the
   other lacks what the floor counts (D3066), the floor, in one message, which the receiver takes in as one: the
   entries kept below the floor would be ignored if it came first, and entries after pruned ones would wait for good
   without it;
3. every acknowledgement it knows, its own and others';
4. **caught up**.

Then it is **live**: every step and lock entry the document host delivers, made here or received from any peer, goes
to every connection of the document but the one it came from (P2P design, decision 7), in the order delivered.

**Presence first.** Presence and previews never wait behind steps. Outgoing, a connection keeps only the latest
presence per opening and preview per claim, replacing one not sent yet, and sends them before any step or lock entry
that waits; so presence never fills a channel. Incoming, the connection hands them to the document host on a channel
of their own, which the host serves before steps, as it serves windows first; and the host takes a frame of steps in
step by step, serving windows and presence between them. A single step of up to 4 MiB (D3163) can still hold presence
back while it travels: about 40 ms on a gigabit LAN, seconds on slow Wi-Fi; an exception accepted for the cut.

| Kind | Carries | Sent | The receiver |
| --- | --- | --- | --- |
| hello | document id, program run id, step formats read | first, once | D3161 |
| have | step and lock version vectors | after the hello; after taking in each part of catch-up; to ask anew | on the first, its presence and previews; then the next part of catch-up |
| steps | sealed steps (id, bytes) | in catch-up and live | checks sizes (D3163); its document host unseals and `receive`s step by step; passes on what was delivered |
| locks | sealed lock entries; in catch-up, the sealed floor too | in catch-up and live | as steps; entries and floor taken in together (Taiga #1029) |
| caught up | nothing | once, after catch-up | sends its own acknowledgement; counts the peer as current (D3164) |
| acknowledgement | the replica id, step and lock version vectors | own: after taking in the other's catch-up, and after a release is taken in, at most every 5 s; all known: in catch-up | keeps it if it says more than those kept of that replica; passes it on as it came if so |
| presence | the opening id, a number that grows; a body with its format byte | first; on a change; every 2 s | keeps the greatest number per opening; passes it on if newer |
| preview | the claim's id, a number that grows; a body with its format byte | first; while a lock session types | as presence, per claim |
| ping | nothing | after 1 s without sending (D3164) | nothing |
| closing | a reason: version, not here, self, twice, step format, limit, malformed, quiet, stopping | before closing | logs it; the dialler picks its wait (D3164) |

**Acknowledgements** are keyed by a **replica id**: a random number per device and document, kept in the document's
folder beside `document.jsonl`, never in it, so that it stays behind when the file travels. They are passed on as they
came, never combined: of two from one replica, one that holds the other replaces it; two that do not hold each other are
both kept and both given to `prune_locks`, which asks that every acknowledgement hold. They are not stored; catch-up
sends them again.

**Presence** of one opening, with its author's id, name, colour and the places of its windows in its body, ends with
presence that has no places, sent when a window or the document host closes cleanly. Otherwise it is forgotten 5 s
after it last came, and at once when the only connection it came on closes. Its places may name characters not here
yet; the document host keeps the latest and places it again as steps arrive. **Previews** stay while their claim holds,
also when the connection they came on closes (D3164): they are forgotten when the claim's release is delivered or the
claim is older than the longest session time (D3069). A preview whose claim is not here yet is kept until the claim
comes, at most the longest time after it came, and forgotten at once if the lock version vector holds the claim's id
and the claim holds nothing (released or pruned). Neither presence nor previews are stored.

**Notes.** Agreed with the owner on 2026-12-18 (Taiga #1058).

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
replica. Kept beside `document.jsonl` and never in it, it stays behind when the file travels, so that a copy or a
restored backup does not share it, the weakness opening ids fixed; this was the owner's condition, and the document
folder's layout gains that item. Passing them on as they came lets M9 sign them (D3160).

*Members, a safety problem* (Fable found it). If devices know different sets of members, they prune differently, and
replicas differ without an error: in the chain A, B, C, A knows only B; A prunes a released claim; C still has the claim
without its release, makes a step there after the longest time, and the step counts after the release where the claim is
kept and is not pending at A. So the cut prunes only when every device is given the same full set of members, and by
default prunes nothing, as the owner agreed. Which replicas are members, and how a device learns them, is Taiga #1060's.

*Presence is keyed by the opening id*, random and new at every opening, so nothing about its numbers needs keeping
across a restart. It is forgotten at once only when the connection it came on alone closes: in a mesh its opening may
still be reached another way, and a device never makes up an end of someone else's presence. *Header and body:* the
key and the number are in the clear, the rest in a body with a format byte of its own, which Taiga #1061 fixes, so
that in M9 a device that is not a member can pass on a body it cannot read (decision 17). "Presence that has no
places", not "left": the glossary's *Leave* is ending one's place in a document.

*Passing on stops* because a device passes on only a step or entry it delivered, which happens once, and an
acknowledgement, presence or preview only when it is news to it, so a ring of devices ends.

*Timing, for the owner's scenarios* (`doc/specs/p2p-cut/two-devices.feature`, 2026-12-17): presence and previews reach
the other device within 1 s, also during a long catch-up, and a vanished device's held words stay marked, with their
preview, until the longest time. The first draft sent presence only after every step and lock entry, and dropped a
preview whose claim was not here. Second opinion (Fable): the likely hold-up is not the network but the receiver's
store, which syncs each step to disk, so catch-up goes one part per have rather than by a small send buffer of the
socket, which is not portable and on Linux turns off its tuning; it costs a round trip per part. A preview now often
comes before its claim, live too, and a claimant who stops typing sends no second one, so it is kept (Fable withdrew its
earlier "drop"). Presence is sent every 2 s and forgotten 5 s after it last came, so that in a chain of three a device
loses a caret within about 5 s of the break two connections away, as it does next to it; 30 s, as first drafted, met the
scenarios only for two devices. The scenarios name two devices; the owner agreed that a chain of three meets the 5 s
too, which Taiga #1062's chain test checks.

Sketch of the kinds, as text (Taiga #1059 writes the code; the names are proposals):

```text
Hello           { document: Dot, program_run: u64, step_formats: Vec<u8> }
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

Amended 2026-12-19 with the owner's agreement (Taiga #1113), wording only: the hello's run id became the program run
id, the field `program_run` (D3135); postcard is positional, so no byte changes.

Proposed amendment, 2026-12-19 (Taiga #1028), not yet agreed by the owner: "live" sends every step and lock entry to
every connection of the document but all those that brought it, rather than "but the one it came from": a step that
waited in the causal buffer may have come over several connections, the first that brought it and others whose copy was
ignored while it waited, and none of them needs it back (D3166).

Amended 2026-12-20 with the owner's agreement (Taiga #1201, option (a)): an end also asks anew when a step or lock entry
that a connection brought has waited in the buffer for 2 s, and again every 2 s while one of that connection's still
waits; it asks that connection and those that brought one of its steps again. So a step lost on a connection that stays
up (pings keep it from going quiet) is sent again without a new connection. It asks only once the other end said caught
up; before, a have follows each part of catch-up anyway. No byte changes: once an end has said caught up, it answers a
have by sending everything the have lacks at once. A lost step that no later step follows is still made up for only at
the next step or the next connection.

Changed in part by D3265 (2026-12-29): *have*, catch-up and passing on count what is kept, delivered or not, and catch-up no longer
promises that each step follows its parents. While kept steps wait, others are asked anew five times, no longer every 2 s.

Changed in part by D3361 (2026-12-30): no acknowledgements are sent, and the body of a presence or preview is sealed, signed and brings its opening's record along.
