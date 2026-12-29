---
id: D3196
title: "Steps are signed by their opening, and an opening by its user, who stays sealed"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3196 · Steps are signed by their opening, and an opening by its user, who stays sealed

**The opening's key.** Each opening (D3074) that writes draws a key pair to sign with. The opening id is the first 128
bits of the SHA-256 of its public key. The private key is only ever in memory.

**The opening record** comes before anything else of an opening. In the clear are the version, the document's id, the
epoch and the opening's public key. Sealed with the epoch's key for steps are the user, the device, the people records
its author knew, and the user's signature over the kind of object, everything in the clear and these fields. The
opening's key signs the whole record, so that nobody can claim another's opening. Every step of an opening is by the
user its record names.

**A step** has in the clear the version, the dot, the number of dots it takes, the epoch, the sizes, and the hash of the
opening's step before it. Sealed are its parents, branch, what it undoes, Lamport and wall time, and the people records
its author knew. The command is sealed apart, with a random salt inside. The opening's key signs the kind of object, the
document's id, everything in the clear, and the hashes of the two sealed pieces.

Lock entries, acknowledgements, presence and previews are signed and sealed in the same way, each as its own kind. A
release counts if the user of its opening is the claim's user or an owner.

- **Not signed by its opening:** any device drops it, also a locked one or a relay. It takes no dot.
- **It doesn't open, or its opening record is false or missing:** it is not delivered. D3042 (a refused step is
  delivered) holds only for steps that are truly their author's.
- **Without its command**, a step is delivered only if a signed redaction names it; until redactions exist, never.

A viewer's device, and one of a removed user, doesn't count among the members that D3066 waits for.

**Notes.** *Example.* Were a false step delivered as refused, Ben could send junk under Carol's next dot, and her real
step would be passed over as "here already" on every device it reached (Fable). With a signature sealed inside, a locked
device or a relay couldn't tell junk from steps and could be filled with it (Fable). The opening's key solves this with
one signature for each step, and tells a relay nothing beyond the opening id it sees anyway. Taking the id from the key
keeps others from using an id first. Changes D3074: the id is no longer drawn itself, but is as random as before, and
has 128 bits instead of 64, since with 64 an editor with much computing power could find a second key for one of a
document's many openings (after Fable). It costs 8 more bytes for each opening in a version vector. It also settles who
may release a claim, which D3074 left to signing. The paper's Merkle trees (decision 19) are not needed, and relays
don't learn who signed (against its decisions 20 and 21, for the owner's wish that a relay never sees who wrote what).
Agreed with the owner on 2026-12-26.

Changed in part by D3274 (2026-12-29): the hash a step names covers the signature too and is made from the hashes of the pieces; the epoch is left out where it is the opening record's; the opening record also names the user's key.
