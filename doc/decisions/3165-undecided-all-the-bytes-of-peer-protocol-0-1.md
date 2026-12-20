---
id: D3165
title: "The bytes of peer protocol 0.1: a byte per kind, postcard bodies, the listener's hello second"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.9 Syncing steps between devices, for the first P2P cut (Taiga #1059)"
supersedes: []
superseded-by: []
---

# D3165 · The bytes of peer protocol 0.1: a byte per kind, postcard bodies, the listener's hello second

Each kind of message of D3162 has the byte that names it in its frame (D3160), in the order of D3162's table; 0 is never
one:

| Byte | Kind | Body, in `postcard` 1 |
| --- | --- | --- |
| 1 | hello | `{ document: Dot, program_run: [u8; 8], step_formats: Vec<u8> }` |
| 2 | have | `{ steps: VersionVector, locks: VersionVector }` |
| 3 | steps | `Vec<{ id: Dot, bytes: Vec<u8> }>`, each the sealed step as its store keeps it |
| 4 | locks | `{ entries: Vec<{ id: Dot, bytes: Vec<u8> }>, floor: Option<Vec<u8>> }` (D3167) |
| 5 | caught up | nothing |
| 6 | acknowledgement | `{ replica: [u8; 8], steps: VersionVector, locks: VersionVector }` (D3167) |
| 7 | presence | Taiga #1061's |
| 8 | preview | Taiga #1061's |
| 9 | ping | nothing |
| 10 | closing | one byte: the reason |

The reasons of a closing, by byte: 1 version, 2 not here, 3 self, 4 twice, 5 step format, 6 limit, 7 malformed, 8 quiet,
9 stopping. A reason this version does not know is logged and taken as a closing, not refused. A body that does not
fill its frame exactly is malformed, as is any byte in the frame of a kind that has no body.

**The document.** The hello names the document by the dot of its creating step (D3161), encoded as steps encode a
dot. The listener finds the document by the document id made from that dot, the form the owner decided on 2026-12-19
(`<opening>-<counter>`, Taiga #1046), and answers "not here" for one it does not have. The program run id is its 8
bytes, the most significant first, so that two compare as the numbers do (D3161's "smaller").

**The listener's hello comes second.** Both ends send the preamble at once (D3160); the dialler sends its hello with it,
and the listener sends its own once it read the dialler's, as it learns the document from it, or closes "not here"
without one. The first frame each end reads after the preamble, but for pings, is the other's hello or a closing;
anything else is malformed. Pings may come first, as an end that waits for the other's hello pings after 1 s without
sending (D3164). Until the hello came, a frame may be at most 4 KiB, a hello being far shorter, so that an end that is
no device cannot make the other keep a frame of 5 MiB before it said what it is; a longer one is "limit". Both must
come within 5 s (D3163), else "limit".

**Kinds not built yet.** Until Taiga #1061, a device reads frames of kinds 7 and 8 as known kinds it does not take in,
logs them and goes on, as with a kind it does not know (D3160); it sends none. Kinds 4 and 6 are built by Taiga #1060
(D3167).

**Notes.** Proposed by Taiga #1059; undecided until the owner agrees. A test pins the bytes of every kind built
(`connection::wire`'s tests), as D3160 asks; #1060 and #1061 pin theirs when they fix their bodies.

*The dot, as D3161 says.* A first draft named the document by the data folder's id string, as documents were then
known by a folder name of any form; once the owner decided that a document's id is its creating step's dot in one
string form (Taiga #1046), the dot went on the wire as D3161 has it, and the id is made from it in one place, which
#1046's `DocumentId` replaces. A document whose folder is not named so connects to no device.

*Order of the table.* Numbering in D3162's order costs nothing and lets a reader of a capture find the kind. *An unknown
reason* is logged, not malformed (Fable): a later minor version may add one, as it may add kinds.
