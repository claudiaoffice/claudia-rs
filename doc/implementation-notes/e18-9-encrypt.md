# E18.9 · The cryptography

Step 1 of `doc/notes/e18-9-architecture.md`: what `claudia-encrypt` needs before files and connections are encrypted. Nothing uses it yet,
so nothing changes for a person. The bytes are in D3263. The crate was called `claudia-crypto` until
2026-12-27.

| Item | Where in `crates/claudia-encrypt/src` | What it is |
| --- | --- | --- |
| `EpochKeys`, `SealedKind`, `ObjectKey` | `epoch.rs` | The four keys of an epoch, and the keys derived from them for each kind of object |
| `epoch_entries`, `open_epoch_entry` | `epoch.rs` | Giving the keys to their key holders, and getting one's own |
| `EpochKeys::seal_older`, `open_older` | `epoch.rs` | Reading back through the newer epoch |
| `hpke` | `hpke.rs` | HPKE with P-384, by `rustls`; private to the crate |
| `OpeningKey`, `opening_id` | `opening.rs` | An opening's key and id |
| `SignedKind` | `key_pairs.rs` | A kind for everything an opening signs |
| `RecoveryKey` | `recovery_key.rs` | Drawing, writing, reading it, and its slot |
| `dial_securely`, `listen_securely` | `tls.rs` | TLS between devices |

## What the next steps find ready

- *#1229 (connections):* both functions take any stream and give the other device's proved id and the connection secret, from which
  `AccessKey::tag` makes the tags as today. They have no time limit; D3163's 5 seconds must be put around them. A dialler learns that the
  listener refused it only as it reads.
- *#1226 (the file):* `EpochKeys::object_key` gives `None` for a part the user may not read. The layout of records and steps, and so what is
  signed, is that step's.
- *The access key of an epoch* (D3187) and sealing it for a device are not here yet; they come with #1226.

## Threat note

- *Not our own cryptography,* but the way it is put together is ours: which key is derived for what, and that entries look alike. This wants
  the second look coding standards §7 asks for.
- *An entry proves nothing of who made it.* Only the hashes in a signed people record do, so `open_epoch_entry` asks for them.
- *Any device may connect.* TLS proves which device it is, not that it is known. Whoever calls has to compare the id.
- *Trying entries costs time:* about 0.3 ms for each, and anybody who may add some can add many. #1226 has to limit their number, as D3203
  does for key slots.
- *In memory:* keys are wiped when dropped. Copies that the compiler makes, and those inside the libraries, are not in our hands.

## The vectors

Each method is tested against its standard's vectors. For HPKE with P-384 the standard has none: see "The HPKE check" in the architecture
note. The hashes and derived keys of D3263 were worked out apart from the code, in Python.

## New dependencies

- `rustls` 0.23 (Apache-2.0, ISC or MIT): named by D3192, for HPKE and TLS. It brings `rustls-webpki` and `untrusted` (ISC), `rustls-pki-types`
  and `once_cell` (MIT or Apache-2.0) and `subtle` (BSD-3-Clause).
- `tokio-rustls` 0.26 (MIT or Apache-2.0): `rustls` over the server's sockets, by the same people. The alternative was to move the bytes
  between socket and `rustls` ourselves, which is easy to get wrong.
- `tokio` was there already; this crate uses only its traits for reading and writing.

`deny.toml` lets only this crate depend on the first two.

## Assumptions

- Whoever types a recovery key may leave the dashes out, use small letters, and use any dash a text program makes of them.
- `claudia` as the name in TLS stays the same in later versions; the versions of the protocol are told apart after it.

## Mutants that survive

None. `.cargo/mutants.toml` excludes two that no test can tell apart, each with its reason: `|` and `^` for bits that never overlap, and
an empty list in place of an empty list.
