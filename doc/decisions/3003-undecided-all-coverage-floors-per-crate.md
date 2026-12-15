---
id: D3003
title: "Line coverage is measured with cargo-llvm-cov; floors per crate in coverage.toml"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.0 Cargo workspace and the gate"
supersedes: []
superseded-by: []
---

# D3003 · Line coverage is measured with cargo-llvm-cov; floors per crate in coverage.toml

The tests run under `cargo llvm-cov nextest`, which writes a summary of line coverage per file. The gate adds up the
lines of each crate under `crates/` and fails when a crate is below its floor in `coverage.toml`, has none, or has
a floor but was not measured. A
floor is set a little under what a crate measures when it is added (xtask: 98%, measured 98.9%) and may only go up;
lowering one needs a patch that says why.

**Notes.** Line coverage rather than region or branch coverage: it is stable across compiler releases and easy to
read in review. The gate cannot see history, so "may only go up" is checked in review, as coding standards §9 says.
Proposal, not confirmed by the owner.
