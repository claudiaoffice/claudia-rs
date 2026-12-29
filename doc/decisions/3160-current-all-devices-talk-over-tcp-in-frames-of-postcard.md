---
id: D3160
title: "Devices talk over TCP on a port of their own, in length-prefixed frames of postcard, in the peer protocol 0.1"
status: current
applies-to: all
date: 2026-12-17
round: "E18.9 The wire between devices, unencrypted, for the first P2P cut (Taiga #1058)"
supersedes: []
superseded-by: []
---

# D3160 · Devices talk over TCP on a port of their own, in length-prefixed frames of postcard, in the peer protocol 0.1

A connection between two devices is a TCP connection to a listener of its own, apart from the browser's port. The
listener binds to `127.0.0.1` by default. An address named on the command line binds there instead, and the program then
warns in its log that anyone who reaches that address can read and change its documents, as the cut proves no identity;
the warning stops nothing.

Both ends first send a **preamble**, without waiting for the other's: the ASCII bytes `claudia`, a zero byte, then the
major and the minor version of the **peer protocol** it speaks (each a `u16`, big-endian). This decision describes
version 0.1; the major version stays 0 until the first stable release, and each break before it raises the minor
version and is recorded in the decision log and the changelog (coding standards §4). Ends of different major versions
close at once. Of one major version, each end sends only the kinds of the lower minor of the two.

After the preamble everything is a **frame**: a `u32` length, big-endian, of what follows, checked against the limit
(D3163) before anything is allocated; one byte naming the message's kind; and the message encoded with `postcard` 1,
as steps are (D3052), taking up the whole frame. A receiver skips a frame of a kind it does not know, by its length,
and logs it. A minor version only adds kinds and never changes one; anything else is a new major version, with a
decision and a changelog entry (as D3006 for protocol 4). A test pins the bytes of every kind, as one pins those of
step format 1, and the decoder is fuzzed (coding standards §7).

Sealed steps and lock entries travel as the bytes their store keeps, never encoded again: the message holds their id,
in the clear, and their bytes (`SealedStep`, `SealedLock`). The module `connection` checks their sizes and never
unseals them; the document host unseals them, checks them and takes them in. The step format (D3052) and the peer
protocol are versioned apart: the hello lists the step formats an end reads (D3161). Both ends set `TCP_NODELAY`,
so that a small frame, such as presence or a ping, is not held back to go with others. The cut carries no blobs.

**Notes.** Agreed with the owner on 2026-12-18 (Taiga #1058).

*Transport.* Three were weighed. **TCP with frames** needs nothing beyond `tokio`, and M9's TLS 1.3 wraps a byte
stream (`tokio-rustls`), so the frames stay as they are. **WebSocket** on the browser's port would bring framing and one
port to open, and `axum` already brings `tokio-tungstenite`; rejected, as the browser's port and the peers' need other
addresses and other trust: one is for one's own windows, which the cut does not authenticate, the other must be
reachable from other devices. On a port of its own a WebSocket adds an HTTP upgrade and nothing a Rust program on the
other end needs, and the architecture note keeps `connection` free of `web`. **QUIC** (`quinn`) carries many streams
without head-of-line blocking and suits connections across routers, but it needs TLS with certificates from the first
day and a far larger stack; its gain between documents goes away with one connection per document (D3161). It stays
the likely change when devices connect across routers; since no message knows TCP, only the module that reads and
writes frames would change. Second opinion (Fable): agreed, and found that the peers' listener must not listen on the
network by default while the cut proves no identity.

*The listener's address* (the owner, 2026-12-18): `127.0.0.1` stays the default, an address named on the command line
binds there, and the warning only logs. The owner wants devices to talk from address to address from the start of the
cut, and two virtual machines, each running claudia, to type in one document after it (Taiga #1106).

*Encoding.* **postcard** is what steps already use, compact and deterministic, and carries sealed bytes as they are.
**JSON lines**, as the spike (`spikes/peer-text/src/net.rs`), are readable in a capture but put every sealed step into
base64, about a third larger, and give no one encoding per value. CBOR or protobuf would add a dependency and a second
encoding for no gain the cut needs. postcard is not self-describing and cannot skip an unknown variant, so the kind
byte stands outside it; that is what lets a receiver skip a kind added in a later minor version. Fable agreed, and
asked that `connection` never unseal, so that M9's devices can pass on what they cannot read.

*Versioning.* The version stands in a preamble, not in the hello, because the hello is postcard, which a reader of
another major version cannot read; something that is no device, such as a browser sent to the wrong port, is refused
on its first bytes. Each end states its version, as coding standards §4 asks; nothing is negotiated but the minor.
Version 0 rather than 1, as Fable advised: before the first stable release breaks are allowed and recorded.

*Kept from the spike.* TCP; a hello first; what the other lacks, worked out from version vectors and sent in answer;
then each step as it is made or received, passed on by whoever has it; dialling the addresses given while the program
runs. *Changed:* postcard frames instead of JSON lines (sealed bytes as they are; sizes checked before reading); a
version before anything (the spike had none); one connection per document and duplicate connections resolved
(D3161); the version vectors in a message of their own, a lock stream with a floor and acknowledgements instead of
`Lock` and `Unlock`, and presence (D3162); limits (D3163); a quiet connection noticed (D3164).

*What M9 changes* (`doc/transition/5-post-quantum.md`, decisions 17, 19, 22, 26; Taiga #1080). It will be a new major
version; the cut aims for its shape to last, not its bytes.
- TLS 1.3 with a hybrid key exchange beneath the frames; the preamble moves inside it. Whether `rustls` offers decision
  26's group is M9's to check.
- Each end proves, between the hello and the version vectors (D3162), that it is a member of the document the hello
  names, with a key of that document, not one shared across documents (#1080). Until then a device should not say
  whether it has a document; the cut's "not here" does.
- Sealed steps become ciphertext with a new step format; the wire carries them as before, and a device that is not a
  member passes them on unread (decision 17). Inclusion proofs and signed roots (decision 19) become kinds of their
  own.
- Presence and previews carry names and content: TLS covers one connection only, so their bodies are sealed with the
  document's keys. The cut already gives them a clear header and an opaque body (D3162).
- Acknowledgements decide pruning (D3066): each is signed by its member, which is why the cut passes them on as they
  came, never combined (D3162). Releases are signed (D3074).
- Limits per known peer, such as how much it may send in a minute (D3163).

Proposed to be superseded in part, 2026-12-27, by D3212, not yet agreed: gone is that the listener binds to `127.0.0.1` by
default, and that addresses to dial come from the command line. What stands: everything else.

Proposed to be superseded in part, 2026-12-29, by D3272, not yet agreed: the preamble is said inside TLS, and the major version is 1 before the first stable release; ends of different minor versions close too. What stands: everything else.
