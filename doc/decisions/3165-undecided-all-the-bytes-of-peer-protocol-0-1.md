---
id: D3165
title: "The bytes of peer protocol 0.1: a byte per kind, postcard bodies, and the document named by its data folder id"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.9 Syncing steps between devices, for the first P2P cut (Taiga #1059)"
supersedes: []
superseded-by: []
---

# D3165 · The bytes of peer protocol 0.1: a byte per kind, postcard bodies, and the document named by its data folder id

Each kind of message of D3162 has the byte that names it in its frame (D3160), in the order of D3162's table; 0 is never
one:

| Byte | Kind | Body, in `postcard` 1 |
| --- | --- | --- |
| 1 | hello | `{ document: String, program_run: [u8; 8], step_formats: Vec<u8> }` |
| 2 | have | `{ steps: VersionVector, locks: VersionVector }` |
| 3 | steps | `Vec<{ id: Dot, bytes: Vec<u8> }>`, each the sealed step as its store keeps it |
| 4 | locks | Taiga #1060's |
| 5 | caught up | nothing |
| 6 | acknowledgement | Taiga #1060's |
| 7 | presence | Taiga #1061's |
| 8 | preview | Taiga #1061's |
| 9 | ping | nothing |
| 10 | closing | one byte: the reason |

The reasons of a closing, by byte: 1 version, 2 not here, 3 self, 4 twice, 5 step format, 6 limit, 7 malformed, 8 quiet,
9 stopping. A reason this version does not know is logged and taken as a closing, not refused. A body that does not
fill its frame exactly is malformed, as is any byte in the frame of a kind that has no body.

**The document's id.** The hello names the document by its id in the data folder, `<data>/documents/<id>/`, which is
made from its creating step's dot (Taiga #1046), at most 128 bytes, else malformed. The listener checks it as a data
folder id before it looks for the document, and answers "not here" for one it does not have. The program run id is its
8 bytes, the most significant first, so that two compare as the numbers do (D3161's "smaller").

**The listener's hello comes second.** Both ends send the preamble at once (D3160); the dialler sends its hello with it,
and the listener sends its own once it read the dialler's, as it learns the document from it, or closes "not here"
without one. The first frame each end reads after the preamble, but for pings, is the other's hello or a closing;
anything else is malformed. Pings may come first, as an end that waits for the other's hello pings after 1 s without
sending (D3164). Until the hello came, a frame may be at most 4 KiB, a hello being far shorter, so that an end that is
no device cannot make the other keep a frame of 5 MiB before it said what it is; a longer one is "limit". Both must
come within 5 s (D3163), else "limit".

**Kinds not built yet.** Until Taiga #1060 and #1061, a device reads frames of kinds 4, 6, 7 and 8 as known kinds it does
not take in, logs them and goes on, as with a kind it does not know (D3160); it sends none. Its have's lock version
vector is empty, which reads as lacking every lock entry: harmless while no lock entry travels.

**Notes.** Proposed by Taiga #1059; undecided until the owner agrees. A test pins the bytes of every kind built
(`connection::wire`'s tests), as D3160 asks; #1060 and #1061 pin theirs when they fix their bodies.

*The document's id, not the dot.* D3161 and D3162's sketch name the creating step's dot. On main a document is known by
its data folder id, from which `documents` finds its document host, and a document with no step yet, as in the tests and
a first replica (Taiga #1062), has no creating step to name. The id is made from the dot, so it names the same thing; a
device that gets the id of a document it does not have answers "not here" either way. Moving to the dot later is a new
minor version, allowed before the first stable release. Second opinion (Fable): agreed, on two conditions kept here:
the owner agrees to the change to D3161, and the listener checks the id and its length before any lookup, as it is
untrusted and names a folder. A proposed amendment of D3161 says so.

*Order of the table.* Numbering in D3162's order costs nothing and lets a reader of a capture find the kind. *An unknown
reason* is logged, not malformed (Fable): a later minor version may add one, as it may add kinds.
