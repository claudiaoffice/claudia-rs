---
id: D3202
title: "The protocol between devices, 0.2: random bytes in the preamble, documents named by tags, the messages of a place connection"
status: current
applies-to: all
date: 2026-12-26
round: "E18.14 Devices find each other, documents can be shared: the base for both tracks (Taiga #1204)"
supersedes: []
superseded-by: []
---

# D3202 · The protocol between devices, 0.2: random bytes in the preamble, documents named by tags, the messages of a place connection

**The preamble** (D3160) ends with 32 random bytes, drawn for each connection. While the major version is 0, an end closes with
"version" when the other's minor version is another, as each breaks with the one before.

**The tag of a document** on a connection is an HMAC-SHA256 under the document's access key, over a label, which end says it, and
the connection secret. The secret is the SHA-256 of a label, the dialler's random bytes and the listener's. With E18.9, TLS's
exported secret takes its place, and an epoch's access key that of the one made from the document's id (D3187).

**The first frame says what the connection is for.** A hello: a document. A device hello: a place connection. The dialler waits for
the listener's preamble before it sends either, as a tag needs both ends' random bytes.

| Byte | Kind | Body, in `postcard` 1 |
| --- | --- | --- |
| 1 | hello, changed | `{ device: [u8; 32], document: tag [u8; 32], program_run: [u8; 8], step_formats: Vec<u8> }` |
| 11 | device hello | `{ device: [u8; 32], name: String, port: u16 }` |
| 12 | tags | `Vec<[u8; 32]>` |
| 13 | offer | `{ offer: [u8; 16], name: String, app: u8, size: u64 }` |
| 14 | offer answer | `{ offer: [u8; 16], accepted: bool }` |
| 15 | offer withdrawn | `[u8; 16]` |
| 16 | offered document | `{ offer: [u8; 16], document: Dot, access_key: [u8; 32] }` |
| 17 | people have | `{ records: Vec<[u8; 32]>, key_slots: Vec<[u8; 32]> }` (D3203) |
| 18 | people | `{ records: Vec<Vec<u8>>, key_slots: Vec<Vec<u8>> }` (D3203) |

- **Device hello.** Port 0 means that the device can't be reached. It may come again when the name or the port changed.
- **Tags** are always all of the device's documents, not what changed.
- **Offer.** The app is 1 for composes, 2 for computes, 3 for creates. An offer made again after a short break keeps its number, and
  its answer is then sent again.
- **Offer withdrawn** also answers an answer that came too late. Of an answer and a withdrawal that cross, the withdrawal counts.
- **Offered document** is sent only after the offer was accepted.
- **Names** have 200 characters at most; a longer one closes with "limit".
- **Reason 10, "no place"**, is new: the other device is no place of this one. Until places are built (Taiga #1216), every place
  connection is closed with it.

The device id in a hello is only a claim until TLS proves it.

**Notes.** Changes D3160, D3161 and D3165 in these points; the rest of them stands. *One connection for each document* stays: a
place connection finds the common documents, and each then gets its own. *Hashes are not sent beside the bytes they name*, so
that they can't disagree. *The access key in "offered document"* can be worked out from the id today, but not with E18.9; it is
there now so that this message needn't change (Fable). Second opinion: Fable. Agreed with the owner on 2026-12-27.

Proposed to be superseded in part, 2026-12-29, by D3272, not yet agreed: the random bytes of the preamble, the secret made of them, and the device id in both hellos go. What stands: everything else.
