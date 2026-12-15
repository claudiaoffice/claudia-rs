---
id: D3001
title: "The toolchain is pinned to one stable release; edition 2024"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.0 Cargo workspace and the gate"
supersedes: []
superseded-by: []
---

# D3001 · The toolchain is pinned to one stable release; edition 2024

`rust-toolchain.toml` names an exact stable release (1.100.1 at the start), with rustfmt, clippy and the LLVM tools.
Every crate uses edition 2024 and the workspace's `rust-version`. Moving to a newer release is a patch of its own.

**Notes.** A channel such as `stable` would let new lints and formatting arrive unannounced in a feature patch, which
coding standards §1 rules out. rustup installs the pinned release on first use, so a fresh machine needs only rustup.
Proposal, not confirmed by the owner.
