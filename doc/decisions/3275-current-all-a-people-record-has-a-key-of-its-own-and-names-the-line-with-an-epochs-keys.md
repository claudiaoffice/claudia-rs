---
id: D3275
title: "A people record has a key of its own, sealed for each epoch that opens it, and names the line with an epoch's keys"
status: current
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: step 4, part 1 (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3275 · A people record has a key of its own, sealed for each epoch that opens it, and names the line with an epoch's keys

**A people record** is sealed with a key of its own, and that key with the people key of each epoch whose holders may read it. In the clear it says its id and
these epochs. The records a document is founded with name none, and the first epoch's keys open them: its id is made from a record that comes after them.

- *Which epochs:* all that no other follows. The record that begins an epoch is sealed for those it follows, so whoever has an
  older one gets to the newer one.
- *Only its signer says for whom it is sealed.* Inside stands their signature over the document's id and all that is before the sealed content: the id, the
  epochs, and the record's key as each of them has it.
- *Its size* is filled up to a multiple of 256 bytes.

**It has two names.** Whoever signed a record can seal it again, with other bytes. So its *id* is the SHA-256 of its signed content, and one
acceptance can't be turned into two. For keeping, sending and dropping it goes by the *hash of its bytes*. An unlocked device keeps one of several with the same id.

**An `epoch-keys` line** gives an epoch's keys. Several can be there for one epoch.

| Bytes | What |
| --- | --- |
| 1 | The version |
| 128 | The hashes of the four keys |
| 2, then 262 each | The entries (D3263), each after a mark of 8 bytes |
| 2, then 368 each | The epochs it follows: the hashes of their keys, and the keys, sealed with these |
| 1, then 60 | The access key, sealed with the people key, as the epoch begins |
| 2, then 145 each | The access key, sealed for each device |

- All in it is bound to the hashes of the keys, not to the epoch's id, so that the record can name the line.
- **Every record that gives keys names its line** by the hash of its bytes: `EpochBegun` and `EpochShared`. `EpochBegun` also says the hash of the access key.
- **An entry is found by its mark.** The record that names the line also says 32 random bytes. From these and the holder's public key HKDF makes the mark. To whoever
  can't read the record, all marks are random bytes. So a device tries its key pair, which takes 0.3 ms, on its own entry only, and of several with one mark on four at most.
- **Everybody begins with an entry for the secret in their own key slot**, which costs next to nothing to try, on all lines: from founding the document, from coming in, and a code from
  whoever invites. From there the records name the lines.

**Dropped for good** are bytes that can't become right any more: the keys of all epochs a record names are here and none opens it, it is another record than
it says, somebody else signed or sealed it than it says, or it is here already in other bytes. While the keys of one of its epochs are lacking, it waits. So does one that a later version made.



**Notes.** *Example.* Carla may only look, and has a changed claudia. She seals Ben's acceptance a second time. Were its id made from its bytes, his code
would seem to be used twice, and he would be out. Or somebody without any key cuts an epoch out of a record. Without the signature, those who have the other epoch would keep the cut one and drop the right one
for good, and who has only the epoch that was cut out would never get it. *False lines:* entries look alike on purpose, so somebody who is out could send lines with thousands that
look like Ben's. The marks let him pass them over. *What is seen from outside:* how many entries, older epochs and devices there are. Changes in part: D3192 and D3205 (a
record's own key, its id), D3263 (what entries and older epochs are bound to; the mark). An independent review of the code by Fable found the need for the signature and the marks. Second opinion on the design: Fable. Design agreed with the owner on 2026-12-29.

Changed in part by D3300 (2026-12-30): a record that gives keys is also sealed for an epoch each recipient can read already; and what is dropped for good.
