---
id: D3161
title: "One connection per document; its hello names the document and a program run id drawn per run and document"
status: current
applies-to: all
date: 2026-12-17
round: "E18.9 The wire between devices, unencrypted, for the first P2P cut (Taiga #1058)"
supersedes: []
superseded-by: []
---

# D3161 · One connection per document; its hello names the document and a program run id drawn per run and document

A connection carries one document. While a document host is open, the program keeps a connection for its document to
each peer address it was given, dialling again when one closes (D3164). The listener reads the first frame and routes
the connection by the document it names: to the document's host, opened if the document is here and not open (the
architecture note's `documents`), or it closes with the reason "not here". The device that asks for a first replica
(Taiga #1062) opens a document host on an empty store first, and dials with it.

The first frame each end sends is the **hello**: the document's id (the creating step's dot, D3055), the end's **program
run id**, and the step formats it reads (D3052). The program run id is a random number that `documents` draws for a
document the first time it needs one in a run of the program, and keeps in memory until the program stops, the same
across a document host started again after a panic. Version vectors follow in a message of their own (D3162).

- An end that gets a hello with its own program run id has reached itself: it closes with the reason "self" and does not
  dial that address again in this run.
- When a document has two connections to the same program run id of a peer, both ends keep the same one: if the same end
  dialled both, the newer, since that end gave the older up and dialled again; otherwise the one dialled by the end with
  the smaller program run id. The other closes with the reason "twice".
- An end that holds steps of a format the other's hello does not list closes with the reason "step format", so that
  the person at the other end can be told a newer claudia is needed.

Nothing is lost by closing one of two connections: each connection's catch-up sends what the other end lacked when it
asked, live steps go to every connection, and the kernel ignores a step or lock entry it has.

**Notes.** Agreed with the owner on 2026-12-18 (Taiga #1058). Supersedes D3083 in part.

*One connection per pair of devices, carrying several documents,* was weighed against one per document and rejected
for the cut. It saves sockets and heartbeats, and in M9 a TLS handshake per pair. Against it: every message names its
document; a long catch-up of one document holds up typing in another on one TCP stream unless the connection shares
its sending out fairly; one connection meets several document hosts, which the architecture note keeps apart, and a
slow document would drop the others' connection too. Under Taiga #1080 it would also show a peer that two documents
are kept by one device, which per-document keys are meant to hide, and one connection would carry several proofs. One
per document gives one connection one document host, one catch-up, one set of limits and, in M9, one proof. If many
documents per peer make connections costly, carrying several on one is a new major version (D3160), to be measured by
M2's load test. Second opinion (Fable): agreed; noted that "not here" tells anyone whether a device has a document,
acceptable for development and M9's to close (D3160).

*The program run id per run and document.* The architecture note, agreed by the owner, puts a random number per run of
the program in the hello. With one connection per document, that number would be the same on every document's
connections and tie a device's documents together for a peer, which Taiga #1080 means to avoid; drawn per run and
document it costs nothing more and does the same job. This narrows what the owner agreed, and the owner agreed to the
narrowing. *Rejected: the opening id* (D3074), which is per document too: an opening that makes nothing appears nowhere,
and in a hello it would tell a peer which dots its neighbour made, where passing on otherwise hides who made a step
first (Fable found this). Drawn by `documents`, not by the document host, so that a document host started again after a
panic does not look like a new peer to resolve.

*Duplicate connections* were tolerated in the spike ("every op arrives twice"). Resolving them halves the traffic, and
keeps presence from flickering when one of the two closes. Fable added the rule for a redial after a break.

*No name in the hello.* Taiga #1058 and #1061 put the author's name and colour into the hello. In a chain of three
devices the first never sees the third's hello, so names and colours travel in presence (D3162), as the architecture
note already says of the name; in the hello they would be a second source that can disagree. This departs from the
tasks' text, and the owner agreed to it.

Amended 2026-12-19 with the owner's agreement (Taiga #1113), wording only: the run id became the program run id,
`ProgramRunId` (D3135).

Proposed amendment, 2026-12-19 (Taiga #1059), not yet agreed by the owner: the hello names the document by its id in
the data folder (`<data>/documents/<id>/`), the form Taiga #1046 makes from the creating step's dot, not by the dot
itself; and the listener sends its hello only after it read the dialler's, as it learns the document from it
(D3165).
