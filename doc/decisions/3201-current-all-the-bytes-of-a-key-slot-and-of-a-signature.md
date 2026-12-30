---
id: D3201
title: "A key slot is 241 bytes with its cost in the clear; the salt comes from the document's id; a signature has one form"
status: current
applies-to: all
date: 2026-12-26
round: "E18.14 Devices find each other, documents can be shared: the base for both tracks (Taiga #1204)"
supersedes: []
superseded-by: []
---

# D3201 · A key slot is 241 bytes with its cost in the clear; the salt comes from the document's id; a signature has one form

How `claudia-encrypt` reads D3192 and D3194 where they leave the bytes open.

**Into Argon2id** goes the length of the name in bytes (`u64`, big-endian), the name, and the password or one-time code. The
name is trimmed, brought to NFC, and its case taken out by lower, upper and lower case again, character by character. The
password is brought to NFC and nothing else. HKDF makes the slot's locator and its sealing key from the result.

**The salt** is the SHA-256 of a label and the document's id. It is the same in every copy and needs no place of its own.

**The bytes of a slot**, all big-endian:

| Bytes | What |
| --- | --- |
| 1 | The version, 1 |
| 12 | Argon2id's memory in KiB, passes and lanes, a `u32` each |
| 32 | The locator |
| 12 | The nonce |
| 168 | Sealed: the user's id (`u64`), the private keys to sign and to receive keys with (48 each), the secret for key records (32), the hash of the first people record (32) |
| 16 | The tag |

What stands before the nonce is sealed in as additional data.

**Which cost counts.** From version 1's to 1 GiB and 10 passes, with 4 lanes. A slot that names another is passed over, and the
file is not refused for it. A name and password are tried at version 1's cost first, then at three others at most. The recovery
key's slot, which has no Argon2id (D3194), can name a cost of zero; this version passes it over.

**A cheap cost for tests** exists only in a build with debug assertions. A release build has no function for it and takes no slot
made with it. A debug build uses version 1's cost too, unless a test asks for the cheap one.

**A signature** is r and s, 48 bytes each, over a label that names the kind of object and the object. Only the lower of the two
forms of s counts.

**Notes.** *The cost, passed over:* D3192 says that a file asking for more is refused. But any connected device can add slots, and
one of them could then close the document for everybody. *A lower cost is refused* too, or somebody
could change a copy so that the next password in it is easy to try. *The salt:* stored, it would have to travel, and others
could change it. The id has 64 random bits, enough to be another in every document. *One form of a signature:* from r and s
anybody can make a second signature that counts, and so give Ana's record a second id (Fable). *Case:* the tables are those of
Rust's standard library; characters that Unicode has not assigned yet could change with a new one. Second opinion: Fable. Agreed with the owner on
2026-12-27.

Changed in part by D3320 (2026-12-30): a slot also holds the invitation's key pair to receive with, and is 289 bytes long.
