---
id: D3192
title: "One set of classic methods, called version 1, in one crate"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3192 · One set of classic methods, called version 1, in one crate

Everything sealed or signed carries the version that made it. Version 1 is one set of methods, and nothing is
negotiated.

| For | Method |
| --- | --- |
| Passwords and one-time codes | Argon2id, 256 MiB, 3 passes, 4 lanes |
| Sealing | AES-256-GCM, a random nonce for each object, a key for each kind and opening or record |
| Deriving keys, hashing | HKDF-SHA256, SHA-256 |
| Sealing a key for one user or device | HPKE (RFC 9180) with P-384, HKDF-SHA384, AES-256-GCM |
| Signatures | ECDSA P-384 |
| Connections | TLS 1.3 only |

Argon2id comes from the crate `argon2`, TLS and HPKE from `rustls`, the rest from `aws-lc-rs`. Only the new crate
`claudia-encrypt` depends on them. Every method is tested against its standard's test vectors.

No key of a part seals anything itself: HKDF derives from it a key for each kind of object and each opening, or each
record or view. So a key never seals so much that a nonce could come twice, and an object of one kind can't pass for
another.

The cost of Argon2id stands in each key slot. A slot that asks for more than 1 GiB or 10 passes is passed over; the file still
opens. Before Argon2id,
name and password are brought to the Unicode form NFC; the name is also trimmed and compared without regard to case.

**Notes.** The owner postponed post-quantum methods on 2026-12-24. The version on every object lets a later set be added
without breaking old files. P-384 instead of X25519 and Ed25519 stays from the paper (its decision 7). `aws-lc-rs` has
no HPKE of its own; the one in `rustls` is made for another purpose (hiding names in TLS), so it needs a check with test
vectors for P-384 before we rely on it. Building needs a C compiler, and NASM or its prebuilt files on Windows. Second
opinion (Fable). Agreed with the owner on 2026-12-26.

Amended 2026-12-27 with the owner's agreement (Taiga #1204): this said that a *file* asking for a higher cost is refused. Any
connected device can add slots, so one of them could have closed the document for everybody (D3201).

Amended 2026-12-27, at the owner's word: the crate is called `claudia-encrypt`, no longer `claudia-crypto`, which sounded like
cryptocurrencies. Older decisions and notes still use the first name.

Changed in part by D3275 (2026-12-29): a people record is sealed with a key of its own, and that key for each epoch that opens the record.
