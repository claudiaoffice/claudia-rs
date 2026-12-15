---
id: D3052
title: "postcard encodes a sealed step, after one byte of format version"
status: undecided
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: storage behind a trait, unencrypted for development (#1015)"
supersedes: []
superseded-by: []
---

# D3052 · postcard encodes a sealed step, after one byte of format version

Until M9 sealing is the identity (D3025): a sealed step's bytes are one byte naming the step format (`STEP_FORMAT`,
now 1), then the step encoded with `postcard` 1 (without default features, with `alloc`). `SealedStep::unseal`
refuses a newer format cleanly, and refuses bytes that are not a whole step of this format, or hold a step with another
id than the one they are kept under. Stored bytes are never encoded again. A test pins the bytes of format 1: postcard
is not self-describing, so a change to any field of a step changes the format, and must take a new format number.

**Notes.** The owner allowed `postcard` for this. Licence MIT or Apache-2.0; maintained (1.2.0, 2026); it adds `cobs`
and `thiserror` to the build. Compact (variable-length integers) and deterministic, which suits bytes that are hashed and
signed in M9. The format byte stays outside the ciphertext in M9, so a reader knows the format before it decrypts;
sealed bytes also travel to peers, where there is no file header, so the step format and the file format (D3053) carry
versions of their own (coding standards §4 lists them as two interfaces). Rejected: JSON (larger, and not one encoding
per value), `bincode` (not allowed by the owner). Untrusted bytes from peers get limits with the wire decoder (M2).
