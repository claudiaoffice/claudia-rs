---
id: D3205
title: "A people record names its signer's key; the owner is who made the creating step, and an id is made from its key"
status: current
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: who opens a document (Taiga #1204, #1215)"
supersedes: []
superseded-by: []
---

# D3205 · A people record names its signer's key; the owner is who made the creating step, and an id is made from its key

How the records of D3197 look, and what keeps a stranger from becoming the owner by one.

**The bytes** are a signature (96 bytes, D3201), then the version, 1, and in `postcard` 1:

- `signer`: the public key it is signed with. So a signature can be checked without knowing anybody of the document. Whether the
  key may make the change is for the list of people to say.
- `knew`: the ids of the records its signer knew that no other of those names.
- `change`: one of these. More kinds come after them, for inviting (#1214) and E18.9. A version that doesn't know a kind keeps the
  record and passes it on, and it changes nothing there.

| Change | What it says |
| --- | --- |
| Founded | The document (its creating step's dot), the owner's id, name and public keys. Signed with the key in it, and knows no record |
| Key slot made | The hash of the owner's slot. Signed by the owner |

A new document gets both, in this order, as the slot holds the hash of the first.

**A user's id** is the first 8 bytes of the SHA-256 of their first public signing key. A record that gives another id counts nowhere.

**The first record** is the one the opened key slot names (D3194). Whoever it makes the owner must be the author of the document's
creating step, and it must name this document; otherwise nobody gets in by it.

**A record counts** once every record it builds on is here, back to the first one, and it is signed by whom it needs.

**Limits.** Of more than 4,096 people records of one document, those that come later from another device are passed over, as with key
slots (D3203). In an unlocked document, records signed by a user of it, and the slots these name, are always kept.

**Notes.** *Example, the owner:* Ben's changed claudia sends Ana's laptop a first record of his own, "Ben owns Thesis", and a slot for
it. Without the tie to the creating step he could sign in there as the owner (Fable). *Example, the id:* were the id only written in
the record, somebody could come in under Ana's, and what they write would be hers. *Limits:* 5,000 junk records would otherwise keep
Ana's invitation of Ben from ever reaching her desktop (Fable). A locked document can't tell junk from others; what it passed over
comes again at the next connection. 64 bits of a hash are enough against chance, not against somebody with much computing power who
wants Ana's very id: when steps are signed (D3196), the key decides, not the id. Second opinion: Fable.

*Several owners.* Agreed with the owner on 2026-12-27: "agreed, but multi-ownership (the first owner appointing co-owners after creation)
is still upcoming". Whoever made the creating step is the *first* owner. Co-owners appointed later come with E2.13, as D3197 says: a
new kind of change after those here, and a role that several users can have. The tie to the creating step is about who founded the
document, and stays right whoever owns it then.

Changed in part by D3275 (2026-12-29): a record's id is the hash of its signed content; the bytes it is sealed in have a hash of their own. Extended by D3277: two more kinds of record.
