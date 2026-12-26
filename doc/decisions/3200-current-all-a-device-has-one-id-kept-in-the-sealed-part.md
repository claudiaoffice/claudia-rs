---
id: D3200
title: "A device has one lasting id, the same in every document, kept only in a document's sealed part"
status: current
applies-to: all
date: 2026-12-23
round: "E18.14 Devices find each other, documents can be shared: refinement of the story (Taiga #1204)"
supersedes: []
superseded-by: []
---

# D3200 · A device has one lasting id, the same in every document, kept only in a document's sealed part

A device has one **device id**. It does not change, and it is the same in every document the device works on. Other
devices know it by this id. It comes from a secret key that stays on the device, so that a device can prove its id to
another.

A document may hold device ids: the devices known to have a replica of it, and the device each command was issued on.
They stand only in the document's sealed part, which its users read and nobody else. They are never on its cover, and
never in the clear in what a device that only passes steps on can read.

The ids in dots stay as they are: an opening id, drawn anew at every opening and never used again (D3074). They are not
made from the device id. Author ids stay per author and document (D3082).

**Notes.** Before, nothing in a document was to let a device be followed from one document to the next (D3024). The
owner revised this on 2026-12-23: since the device id is in the encrypted part, it is within the privacy they want.
The wiki's pages "devices" and "document-model" (Taiga) describe it so.

*What it costs.* Someone who is a user of two documents can see that the same device works on both, and so guess that
two users are one person. People outside a document learn nothing from it.

*Until documents are encrypted* there is no sealed part, so anyone who gets the file can read the device ids in it, as
they can read the text.

*Why the dots keep the opening id.* It is not only for privacy: with one id per device, a copied file or a restored
backup would give two different steps the same id, and the replicas would never agree again (D3074). It also travels in
the clear beside each sealed step (D3160), where a device id could be followed.

*Left open:* which kind of key, and how the proof is made. The post-quantum paper's decisions 10 and 26 (a key per
device, which proves a connection) can stand as far as this decision goes; its decision 9 (a person key as a lasting
identity, which certifies the devices) is still against the owner's word of 2026-12-17 that a person is known across
documents only by choice (Taiga #1080).

Supersedes D3024 in part: a device can be followed from one document to the next, by the users of both.

What was left open is settled, 2026-12-26, by D3187 (a P-384 key, proved in TLS) and D3194 (no person key).
