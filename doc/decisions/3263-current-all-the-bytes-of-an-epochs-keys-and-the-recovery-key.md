---
id: D3263
title: "The entries of an epoch are 254 bytes and look alike; the recovery key is 52 signs; TLS shows bare device keys"
status: current
applies-to: all
date: 2026-12-27
round: "E18.9 Only the people I choose can read my document: the cryptography (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3263 · The entries of an epoch are 254 bytes and look alike; the recovery key is 52 signs; TLS shows bare device keys

How `claudia-encrypt` reads D3187 and D3193 to D3196 where they leave the bytes open.

**Sealing.** From a part's key, HKDF derives a key for `claudia 1 sealing `, the kind of object and the opening or record. The kinds
are: people record, opening record, step past, step command, lock entry, acknowledgement, presence, preview, view. All but the first
and the last belong to the part "steps". Every label ends with a zero byte.

**An entry** gives one key holder the keys of an epoch:

| Bytes | What |
| --- | --- |
| 97 | A point of the curve |
| 157 | Sealed beside the epoch's id: whether there are all four keys, then the keys of people, view, steps and chat, 32 bytes each, zeros for those missing |

- By a public key, it is HPKE: the point is its encapsulated key, and 12 zeros make up for the nonce an own entry has.
- By the secret in one's own key slot, the point is a new one nobody uses. The key is derived from the secret and that point.
- Unused entries, a new point and random bytes, bring their number up to a multiple of 8. All are sorted, so that their order says
  nothing.
- A key holder whose public key is no point gets an unused entry. Otherwise one bad key would keep everybody from getting theirs.
- Keys that don't fit the hashes in the people record are passed over. If several entries fit, one with all four keys counts first: a
  viewer who becomes an editor gets a second one.

**An older epoch** is 240 bytes: the four keys, each sealed with the newer epoch's key of the same part, for the older epoch's id.

**The recovery key** is written with 52 signs in 13 groups of 4: the digits, and the letters without I, L, O and U. The last four of the
260 bits are zero. Small letters count, O is read as 0, I and L as 1. Its slot is like any other (D3201) and names a cost of zero, at
which no name and password is ever tried.

**An opening's signature** is over the kind of object and the object, as D3201 says. An opening record is signed twice, each as a kind of
its own: by its user and by its opening.

**TLS.** Version 1.3 with AES-256-GCM and keys agreed on P-384. Both ends show their device key bare (RFC 7250), in its X.509 form with
an uncompressed point, and no other form is taken. Both say `claudia` (ALPN), and no session is taken up again. The connection secret is
exported for `EXPORTER-claudia connection`.

**Notes.** *Looking alike:* an entry sealed by the own secret needs no point, but without one everybody could count who is reached in which
way. *What is not hidden:* the recovery key's slot is known by its cost, as D3201 already accepts. *The public key's form:* `rustls` also
takes the hybrid form, whose first byte is 6 or 7; one key would then have two forms. None of these bytes is in a file or on the network
yet; that comes with Taiga #1226 and #1229. Agreed with the owner on 2026-12-27.

Changed in part by D3275 (2026-12-29): entries and older epochs are bound to the hashes of the keys, not to the epoch's id, and each entry has a mark.
