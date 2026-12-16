---
id: D3054
title: "A blob's address is given by the caller; the store takes it as it is"
status: undecided
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: storage behind a trait, unencrypted for development (#1015)"
supersedes: []
superseded-by: []
---

# D3054 · A blob's address is given by the caller; the store takes it as it is

A blob is kept under a `BlobAddress`, 32 bytes: the SHA-256 hash of its sealed bytes, computed by the caller. The
store does not hash and cannot tell a wrong address; a blob put at an address already taken leaves the first one as
it is, since the address names its content.

**Notes.** All cryptography, hashing included, lives in `claudia-crypto` behind traits, and no other crate depends on
a primitive's crate (cryptography paper, decisions 1 and 7); a hash in the kernel now would break that. Nothing in M1
makes a blob; pictures come in M5 and their addresses with `claudia-crypto` or before it. Second opinion (Fable)
agreed. Rejected: `sha2` in the kernel; leaving blobs out until M5 (D3035 names them in the interface).
