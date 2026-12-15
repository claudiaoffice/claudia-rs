---
id: D3025
title: "A step is sealed and signed when it is made"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3025 · A step is sealed and signed when it is made

A step is encrypted and signed on the author's device when it is made. Storage and peers only ever hold those same opaque bytes. Until M9 sealing is the identity, so the storage interface (D3035) does not change when cryptography arrives.

**Notes.** Follows from P2P design, decision 4, and from the cryptography paper's decisions 16, 19 and 20 (a key per step's content, signatures over a Merkle root of ciphertext hashes). In Python the document file encrypts on write. Grilling of #1008, Q7.
