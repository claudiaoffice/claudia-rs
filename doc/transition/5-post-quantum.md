# claudia cryptography: peer-to-peer and post-quantum design

Dec 14, 2026 · @M

claudia’s cryptography lives in one Rust crate and is fixed per **protocol version**: each version has exactly one suite of algorithms, nothing is negotiated, and every object says which version made it. Version 1 pairs every public-key operation with a post-quantum algorithm and P-384, so it is at least as strong as the stronger of the two. Symmetric encryption, hashing and password hashing need no post-quantum replacement. A document moves to a newer version by a signed step; every release reads all earlier versions. All decisions below are proposals for review; the paper builds on “claudia without a privileged copy: peer-to-peer design”.

> **Where this paper stands (Dec 26, 2026).** E18.9 is built with classic methods only; post-quantum methods come
> later. The decisions D3187, D3188 and D3192 to D3198 say what is built, and `doc/notes/e18-9-cryptography.md` how it fits
> together. Of this paper's decisions:
>
> - **They stand:** 1 to 6, 8, 12, 17, 18, 22, 25 and 27.
> - **They stand in part:** 7 (without ML-KEM and ML-DSA), 14 (the parts are people, steps, chat and view), 15 (the slot holds
>   no part keys), 23 and 24 (keys are sealed per user; only the access key per device), 26 (the device key proves itself in TLS).
> - **Replaced:** 9, 10, 11 and 13 (no person key; each user has new keys in each document), 16 (no key per step), 19 to 21
>   (each step is signed by its opening, and relays see no user).
> - **For later:** 28 and 29 (moving to a new version). From here on, "version 1" in this paper means its hybrid suite, which
>   will be a later version.

## Goals

1. **Replaceable.** A new algorithm arrives as a new protocol version, touches one crate, and leaves every released document readable.
2. **Secret later, not only now.** What is recorded today (a key handed to a new member, a peer connection) must stay secret if a quantum computer or a new attack on elliptic curves arrives later.
3. **Every copy can check everything.** With no central server, each copy verifies who wrote a step and whether they were allowed to.
4. **Nobody reads without a key.** Peers that only pass steps on (relays, backups) carry ciphertext they cannot read.
5. **Nothing home-made.** Only published constructions with test vectors.

## Threat model

| Who | Must not be able to | Accepted |
| --- | --- | --- |
| An outsider holding a copy of the file | read content, learn user names or roles | sees what a document shows without a password: id, title, app, size, cost of password hashing |
| A network attacker, including one who records traffic to decrypt it later | read steps, keys sent to members, or connections, now or later; forge or replay steps | sees that two peers talk, when, and how much |
| A relay or backup that passes steps on | read content | sees document id, device ids, step counts and sizes |
| A co-editor | see what their role does not allow; write as someone else | reads everything their role allows, and can keep copies |
| A removed member | read anything written after the removal | keeps what they already had: copies cannot be recalled |
| A member’s misbehaving device | forge others’ steps; rewrite or hide its own history unnoticed | can write nonsense within its role; that is handled by redaction and branches, not by cryptography |
| Whoever controls a person’s own running device | — | out of scope: it sees the plaintext, as the person does |

## Decisions

### Versions and replaceability

| # | Decision | Why |
| --- | --- | --- |
| 1 | All cryptography lives in one Rust crate, `claudia-crypto`, behind small traits: password KDF, KDF, AEAD, KEM, signature, hash. No other crate depends on a primitive’s crate; a workspace check enforces it. | A replacement touches one place, and review covers one small surface. |
| 2 | Each **protocol version** has exactly one suite. Nothing is negotiated between peers, and every stored or sent object carries the version that made it: key slots, sealed keys, step ciphertexts, signatures, certificates. | Negotiation is where downgrade attacks live; one suite per version leaves nothing to choose. A hybrid is not negotiation: it always uses both algorithms. |
| 3 | A document has one current version, which only rises. After a move, objects of older versions are still read but no longer accepted as new. | Neither a peer nor an attacker can push a document back to weaker algorithms. |
| 4 | Every release reads every earlier version. Test documents from each release are kept and opened in CI by every later release. | Documents outlive software; backward compatibility holds from the first release on. |
| 5 | Public-key encryption is a **KEM** (encapsulate, decapsulate), never raw Diffie-Hellman. A signed object may carry several signatures. | ML-KEM is a KEM and no standardised post-quantum Diffie-Hellman exists, so every public-key encryption fits one trait. Several signatures allow a move between versions. |
| 6 | A version’s algorithms come with their standards’ test vectors and known-answer tests, run in CI. | Proves that the code and the version number mean the same thing. |

### Version 1

| # | Decision | Why |
| --- | --- | --- |
| 7 | **Version 1** uses: Argon2id for passwords; HKDF-SHA256; AES-256-GCM; SHA-256; the KEM ML-KEM-768 + ECDH P-384 (composite, `MLKEM768-ECDH-P384-SHA3-256`); signatures ML-DSA-65 + ECDSA P-384 (composite, `MLDSA65-ECDSA-P384-SHA512`). | Lattice schemes are young; a hybrid is never weaker than its classical half. The classical half is P-384, not X25519 or Ed25519, because the NSA advisory of December 2026 flags elliptic curves other than P-384 and P-521, and EdDSA; a hedge must not itself be in doubt. Key exchange must be post-quantum now, because recorded data can be decrypted later; signatures too, because documents live for decades. NIST category 3 is enough; larger parameters cost more without guarding against a structural break. |
| 8 | Symmetric keys are 256 bits in every version. | A quantum search roughly halves a key’s strength; 256 bits leaves 128. AES-256, SHA-256, HKDF and Argon2id need no post-quantum replacement. |

### People and devices

| # | Decision | Why |
| --- | --- | --- |
| 9 | A **person key** is a person’s long-lived identity, in claudia’s own format and suite. Day to day it only certifies the person’s devices. A person may link an existing OpenPGP key to it with a signature from both, so contacts who know that key can trust the new one. | OpenPGP’s standardised post-quantum hybrids pair only with Ed25519, Ed448, X25519 and X448, which version 1 avoids. One format means one implementation; linking keeps the trust people have already built. |
| 10 | Each **device** has its own signing key and KEM key, certified by the person key. The device key signs automatically. | Signing many batches cannot ask for a passphrase each time; a lost device is revoked without replacing the person’s identity; device keys are cheap to move to a new version. |
| 11 | Private keys never leave their device. The person key’s passphrase is typed only in the desktop app’s own window and used by the local core. | The page a server serves never sees a secret. |
| 12 | All cryptography runs in the local Rust core; the web UI contains none and shows the core’s verdicts. | One implementation to replace and to check; no second one in the browser that must agree byte for byte. |
| 13 | A contact’s person key is trusted on first use; a linked OpenPGP key, or comparing a short fingerprint in person, can confirm it. | Works without any central authority, as claudia does today. |

### Documents at rest

| # | Decision | Why |
| --- | --- | --- |
| 14 | A document’s keys come in **epochs**. Each epoch has part keys (content, history, chat). A role holds the part keys it may use: owners and editors all three, viewers content only. | Separates what roles can read; a new epoch lets membership change without re-encrypting the past. |
| 15 | A person’s **key slot** opens with a key derived by Argon2id from name and password and holds the part keys their role may read, plus their device’s private keys for this document. It is found by a locator derived from the same name and password. | Logging in works offline on any copy; the file shows neither names nor roles; a wrong name and a wrong password look the same. |
| 16 | Each step’s content is encrypted with its own random key, wrapped by the epoch’s part key. Redaction deletes the wrapped key along with the content. | A copy or relay that kept the ciphertext cannot read it even if it later obtains the part key. Each AES-GCM key is used once, far below its nonce limits. |
| 17 | Steps travel encrypted from core to core. A peer that is not a member holds no part keys. | “Anyone who has it passes it on” must not mean that anyone can read it. |
| 18 | A **recovery key** (256 random bits) opens an owner slot. | Symmetric, so unaffected by quantum computers; it is the way back after losing every password. |

### Signatures

| # | Decision | Why |
| --- | --- | --- |
| 19 | Each device keeps an append-only **Merkle structure** of the hashes of its steps’ ciphertexts and signs its root from time to time, together with the document id, device id, counter range and parents. Every step travels with its inclusion proof. | A hybrid signature is about 3.4 KB, so one signature must cover many steps. An inclusion proof lets any single step be checked on its own, after a partial sync or a redaction. Two signed roots that do not extend each other expose a device that rewrote its history. |
| 20 | Signatures cover the ciphertext, not the plaintext. | Relays can check signatures without keys, and a redacted step keeps a valid signature without a digest of its content. |
| 21 | Every copy checks a step on receipt: the root’s signatures verify, the proof fits the root, the device has a valid certificate from a person, and that person held a role allowing the step in its causal past. A step that fails is not applied. | Without a server, each copy enforces roles itself. |
| 22 | Lock claims and releases, role changes, redactions and version moves are signed statements too. Role changes, redactions and version moves need an owner’s signature. | Everything that changes what others may do must be attributable. |

### Members

| # | Decision | Why |
| --- | --- | --- |
| 23 | Adding a person gives them the current part keys, sealed by the KEM to each of their certified devices and bound to the document and recipient. | Works while the person is away, and the sealed keys cannot be moved to another person or document. |
| 24 | Removing a person or a device starts a new epoch whose part keys reach the remaining members only. The UI says that copies already made cannot be recalled. | A removed member cannot read anything written afterwards. |
| 25 | Membership does not use MLS (RFC 9420). | MLS needs one agreed order of membership changes, which a leaderless design does not have. |

### Connections

| # | Decision | Why |
| --- | --- | --- |
| 26 | Peers connect over TLS 1.3 with a hybrid key exchange (SecP384r1MLKEM1024, from RFC 10024). Inside the connection each side proves its identity by signing the connection’s exported key value with its device key; the other side checks it against the document’s members. | A recorded connection stays secret later. Identity is proven with claudia’s own suite instead of TLS certificates, so it changes with the protocol version and needs no certificate authority. |
| 27 | The web UI reaches its local core over TLS, as today. | Current browsers already negotiate a hybrid key exchange. |

### Moving to a new version

| # | Decision | Why |
| --- | --- | --- |
| 28 | A move is an owner-signed step naming the new version. It starts an epoch under the new version; every device gets new keys certified by its person; every device signs its Merkle root again under the new version. Old ciphertext is not re-encrypted. | Symmetric keys survive a public-key break, so only key sealing and signatures need renewing. A new signature over a root vouches for everything under it, so history stays trustworthy, provided the move happens before the old algorithms are broken. |
| 29 | A key slot is re-made under the current version and password-hashing cost when its person next logs in. | Slots catch up with new versions and higher costs without anyone else knowing the password. |

## Sizes

Post-quantum keys and signatures are far larger than classical ones, which is why signatures cover Merkle roots (decision 19). Version 1, approximately:

| Object | Size |
| --- | --- |
| Signature (ML-DSA-65 + ECDSA P-384) | about 3.4 KB |
| Signing public key | about 2 KB |
| KEM public key (ML-KEM-768 + P-384) | about 1.3 KB |
| Sealed key, per recipient device | about 1.2 KB plus 48 bytes |
| Inclusion proof, per step | 32 bytes per level of the tree |
| Symmetric key, nonce, tag | 32, 12, 16 bytes |

## How a move runs

1. A release adds version n+1. It still reads every earlier version; nothing changes for existing documents.
2. An owner moves a document: the signed step names version n+1 and starts an epoch under it, its part keys sealed to every device that has a key for the new version.
3. Each person certifies new device keys; each device signs its Merkle root under the new version.
4. Key slots follow at each person’s next login.
5. From the move on, the document accepts new objects only under version n+1; older ones are read.

## Changes to claudia today

Documents made before the first release are not carried over.

| Today | Becomes |
| --- | --- |
| D104: Argon2id, HKDF-SHA256, AES-256-GCM in Python’s `cryptography`; the file names the algorithms and accepts only that pair | version 1 inside `claudia-crypto` (1, 2, 7) |
| D1274: the inbox seals keys with raw X25519 | sealing by the KEM, ML-KEM-768 + P-384 (5, 7, 23) |
| D101: key rotation is not built | epochs (14, 24) |
| D1267: a document keeps its password-hashing cost for good | slots re-made at login (29) |
| D2201, D2207: a person’s OpenPGP key signs, and the document keeps its public key | a claudia person key certifies device keys; an OpenPGP key can be linked (9, 10) |
| D2204: a signature over a salted digest of one step, made after the server appended it | a device signs Merkle roots over ciphertext hashes (19, 20) |
| D2206: openpgp.js signs in the desktop shell and checks in the page | all cryptography in the Rust core; none in the page (11, 12) |
| Server admin passwords hashed with scrypt | Argon2id, like key slots |
| TLS with a self-signed certificate from Python’s `cryptography` | rustls with a hybrid key exchange; identity proven inside the connection (26, 27) |

Unchanged: D100’s two defences (the file in an outsider’s hands, roles among co-editors), D102 (names hidden), D103 (what is readable without a password), D105 (recovery key), D2202 (a contact’s key is trusted on first use).

## Open questions

- **BeeKEM or sealed keys per device:** Keyhive’s BeeKEM is a group key agreement built for concurrent changes, now on a KEM. It also locks out a device that was compromised and has recovered, which epochs alone do not. Its updates grow to about 30 KB at 256 members. A spike should compare it with decisions 23 and 24.
- **The composite KEM is still a draft.** Version 1 pins the exact construction; a different final standard would become version 2.
- **Primitive crates:** RustCrypto or aws-lc-rs for ML-KEM, ML-DSA and P-384, chosen by audit status and test vectors.
- **Reading OpenPGP keys for linking:** rPGP or Sequoia, both in Rust.
- **Two owners changing membership at once:** how two concurrent epochs merge into one.
- **Metadata and size on the wire:** relays see device ids and step counts; short identifier tables at the edges, as Keyhive does, would also shrink the 2 KB keys on the wire.
- **Signing with the person key itself:** whether some steps (a release, a contract page) should carry the person key’s signature as a deliberate act.

## References

- [Keyhive notebook 09: hybrid post-quantum cryptography](https://www.inkandswitch.com/keyhive/notebook/09/), Ink & Switch, 9 December 2026: P-384 hybrids, one suite per protocol id, Merkle batch signatures, BeeKEM on a KEM.
- [NSA advisory “Immediate Actions to Push Toward Post-Quantum”, as reported by CSO](https://www.csoonline.com/article/4256210/nsa-urges-immediate-post-quantum-shift-after-ai-labs-report-cryptography-breakthroughs.html), December 2026.
- RFC 10073 (composite ML-DSA with ECDSA P-384, as Keyhive cites it) and the draft composite ML-KEM with ECDH P-384.
- [RFC 9980: Post-Quantum Cryptography in OpenPGP](https://www.rfc-editor.org/rfc/rfc9980.html), June 2026.
- [RFC 10024: PQ/T hybrids for TLS 1.3](https://datatracker.ietf.org/doc/rfc10024/).
- FIPS 203 (ML-KEM), FIPS 204 (ML-DSA), RFC 9106 (Argon2), RFC 5869 (HKDF), RFC 9420 (MLS).
