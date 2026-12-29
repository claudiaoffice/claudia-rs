---
id: D3275
title: "A people record has a key of its own, sealed for each epoch that opens it, and names the line with an epoch's keys"
status: undecided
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
- *Its size* is filled up to a multiple of 256 bytes.

**It has two names.** Whoever can read a record can seal it again, with other bytes. So its *id* is the SHA-256 of its signed content, and one
acceptance can't be turned into two. For keeping, sending and dropping it goes by the *hash of its bytes*. An unlocked device keeps one of several with the same id.

**An `epoch-keys` line** gives an epoch's keys. Several can be there for one epoch.

| Bytes | What |
| --- | --- |
| 1 | The version |
| 128 | The hashes of the four keys |
| 2, then 254 each | The entries (D3263) |
| 2, then 368 each | The epochs it follows: the hashes of their keys, and the keys, sealed with these |
| 1, then 60 | The access key, sealed with the people key, as the epoch begins |
| 2, then 145 each | The access key, sealed for each device |

- All in it is bound to the hashes of the keys, not to the epoch's id, so that the record can name the line.
- **Every record that gives keys names its line** by the hash of its bytes: `EpochBegun` and `EpochShared`. `EpochBegun` also says the hash of the access key.
- A device tries its key pair, which takes 0.3 ms for each entry, only on lines that a record names. Its own secret, which costs next to nothing, it
  tries on all. Only somebody who comes in with a code, and has no entry of their own yet, tries the pair on every line that is here.

**Dropped for good** are bytes that can't become right any more: the keys of all epochs a record names are here and none opens it, it is another record than
it says, or it is here already in other bytes. While the keys of one of its epochs are lacking, it waits. So does one that this version can't read.

**An epoch whose keys don't open one it follows** isn't used, as those who are new would lack what is older.

**Notes.** *Example.* Carla may only look, and has a changed claudia. She seals Ben's acceptance a second time. Were its id made from its bytes, his code
would seem to be used twice, and he would be out. *False lines:* entries look alike on purpose, so somebody who is out could send many that
look like Ben's. As no record names them, they cost him nothing. *What is seen from outside:* how many entries, older epochs and devices there are. Changes in part: D3192 and D3205 (a
record's own key, its id), D3263 (what entries and older epochs are bound to). Second opinion on the design: Fable. Design agreed with the owner on 2026-12-29.
