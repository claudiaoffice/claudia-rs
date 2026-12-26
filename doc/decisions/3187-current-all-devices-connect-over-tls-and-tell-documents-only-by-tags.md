---
id: D3187
title: "Devices prove their id in TLS and find common documents by tags"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3187 · Devices prove their id in TLS and find common documents by tags

The device id is the SHA-256 of the device's public key (P-384). Both sides show that key in TLS 1.3 and prove that they
have its private half. No certificate authority is involved. A device has a second key pair, to receive keys with.

A stranger learns the device's name and id. Only a known place is told about documents: for each, a **tag**, an HMAC
made with an **access key** of the document over the connection's exported secret and the direction. Two devices find
the tags they share, and learn nothing of the others.

An access key opens nothing. Each epoch has a new one, which stands in the people part, so whoever can unlock the
document has it. For locked devices it is also sealed with HPKE to each device the people records name for a user still
in the document. The people record that begins the epoch holds its hash; a key that doesn't match is dropped, and a
locked device that can't check that keeps several and tries each. Any earlier one is accepted only to fetch people
records, slots and the sealed access keys, and to hand over what the device has.

A link to an invitation carries an access key of its own, which counts while the invitation is open. A link to another
device of one's own carries the epoch's.

This is a new major version of the protocol between devices (D3160). Presence and previews are sealed like steps
(D3196). claudia can be reached on the network from the start, unless the settings file turns it off.

**Notes.** Settles what D3200 left open. The direction is in the tag so that a place can't send Ana's own tag back to
her (Fable). A relay learns device ids by being connected to, and so which device brings which changes, but no user's
name. That is a little more than "never who wrote what", and can't be avoided on a direct connection. How a relay gets
the access key is for the relay's story. The invitation's own access key keeps Carol's link working when Ana removes Ben
before Carol has accepted. Were only the last access key accepted, a laptop that was off while two epochs began could
never hand over its work (Fable). Agreed with the owner on 2026-12-26.
