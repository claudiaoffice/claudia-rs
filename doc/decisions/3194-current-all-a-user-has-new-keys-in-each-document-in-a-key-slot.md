---
id: D3194
title: "A user has new keys in each document, held in a key slot"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3194 · A user has new keys in each document, held in a key slot

Each user has, in each document, a key pair to sign with, a key pair to receive keys with, and a secret for their own
key records. Nothing of it is the same in two documents.

The **key slot** holds the user's id, these keys, and the hash of the document's first people record. Name and password
go through Argon2id with the document's salt. From the result, HKDF makes the slot's locator and the key that opens it.
A wrong name and a wrong password look the same. All slots have one length, and unused ones that look the same bring
their number up to a multiple of 8. These are derived from the hash of the first people record and a number, so that
they are the same in every copy; they are not sent. Slots are kept in the order of their hashes.

- **Which slots count.** The people record that makes or deletes a slot names the hash of its bytes. Devices only ever
  add slots they are sent, and keep several under one locator. An unlocked device deletes those that no record names or
  that a record deletes, but for the unused ones it can derive. Only an owner, or the slot's own user, can delete one.
- **Every copy of the file has all slots.** Whoever has the file can try passwords for any name.

**Changing the password** makes new keys for the user, signed with the old ones, a new slot, and the user's key records
sealed again with the new secret. The new keys count for signing at once. An owner's device **confirms** the change,
deletes the old slot and begins a new epoch. The confirmation is also a cut-off (D3197) for the old keys: it names, for
each opening begun with them, the last step and lock entry that counts, and the last people record signed with them.
What comes later is refused. A device still open with the old keys locks the document and asks for the new password. If
work done there is refused, it tells the user which. Of two changes made before a confirmation, an owner's device makes
both void and deletes their slots: the old password stays, the user is told, and what was written meanwhile counts. The
old password opens copies from before, and what was written until then.

The **recovery key** is 256 random bits and opens a slot of its own, without Argon2id. The slot holds key pairs of its
own, which the people records list with an owner's rights; every epoch is sealed to them. A record signed with them can
give an owner new keys under a new password. Making the recovery key anew replaces slot and keys, and names the last
record signed with the old ones that counts.

**Notes.** *Example.* If slots could be deleted without a signature, Ben could delete every slot but his own and Ana
would lose her document (Fable). If one locator held one slot, Ben could send junk under Ana's, and her right password
would look wrong (Fable). Were the recovery key to open Ana's own keys, it would stop working when she changes her
password. *Old password refused:* the owner decided on 2026-12-26 that nothing signed with the old keys counts after the
change, so that someone with an old copy and the old password can't write as Ben. The cost: what Ben wrote on another
device that hadn't reached an owner's device by the confirmation is left out for the others. The confirmation draws the
line, not Ben's change, as Ben's laptop may not know yet what he wrote on his desktop yesterday. So until an owner's
device has been online, the old password can still be used to write. The hash of the first people record keeps someone
from slipping in another document with the same id. Replaces the paper's person key and device certificates (decisions
9, 10, 13). Agreed with the owner on 2026-12-26.

Extended, 2026-12-27, by D3262: an owner can give a user who forgot their password a new one-time code.
