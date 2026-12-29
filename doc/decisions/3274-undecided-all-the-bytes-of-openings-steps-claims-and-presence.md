---
id: D3274
title: "Each step names the hash of all bytes of the one before it, and only its opening record says whose it is"
status: undecided
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: step 4, part 1 (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3274 · Each step names the hash of all bytes of the one before it, and only its opening record says whose it is

How D3196 becomes bytes. All numbers are big-endian; what is sealed is in `postcard`, as in the file today. Every object begins with a byte for
the version, 1.

**Where it belongs.** The *place* of an object is the document's id (24 bytes: its creating step's opening and counter) and the opening's id
(16 bytes, from its public key). It isn't written into a step or claim, but it is signed and sealed with it. So nobody can move one.

**An opening record** has in the clear: the document, the epoch, and the opening's public key. Sealed with the steps' key: the user, the
SHA-256 of the public key they sign with, the device, and the newest people records they knew; then the user's signature over all that. The
opening signs the whole.

**A step** has in the clear:

| Bytes | What |
| --- | --- |
| 1 | The version |
| 8 | Its counter |
| 4 | How many dots it takes |
| 1 or 33 | Its epoch, if it isn't the opening record's |
| 4 + 4 | The sizes of the two sealed pieces |
| 32 | The hash of the opening's step before; for the first, of the opening record |

Then come the *past* (parents, branch, what it undoes, Lamport and wall time, and the people records its author knew, if they changed since the
step before) and the *command* (16 random bytes, then the primitives), each sealed. Last is the opening's signature over the place, the clear part and the hashes
of the two pieces. **A claim or release** is built the same way, with one sealed piece and a row of hashes of its own.

**The hash covers all bytes of the one before, its signature too.** So whoever checks the last signature knows that nobody but the author
changed anything before it.

**The author is in neither.** It is the user whom the opening record names. A step that takes another number of dots than it says is none.

**Presence and previews** are sealed and signed by the opening. What they are for and their number travel beside them, and are signed too.

**Notes.** *Rejected:* the hash of the content alone, without the signature. Somebody could then swap a signature in the middle; this device would
load the file, and no other would take that step from it. *Accepted:* an author with a changed claudia can still give two devices different
steps under one dot, as before. *Size:* about 500 bytes for a step or claim, by estimate. The bytes are checked against a second
program, `crates/claudia-server/src/sealed/vectors/make.py`. Changes D3196 in part: the hash covers the signature, the epoch is left out
where it is the opening record's, and the opening record names the user's key. Second opinion on the design: Fable. Design agreed with the owner on
2026-12-29.
