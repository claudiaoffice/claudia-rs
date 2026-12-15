---
id: D3000
title: "The gate is one Rust program, run as cargo xtask gate"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.0 Cargo workspace and the gate"
supersedes: []
superseded-by: []
---

# D3000 · The gate is one Rust program, run as `cargo xtask gate`

The gate of coding standards §1 is the crate `crates/xtask`, run with `cargo xtask gate` on a developer machine and in
CI alike. It runs, in this order and always all of them: format check, clippy with warnings as errors, the tests under
coverage, the doc tests, the coverage floors, the docs build with warnings as errors, `cargo deny`, and the decision-log
check. `cargo xtask decisions` runs the last one alone. The checks that no tool offers (coverage floors per crate, the
decision log) are written in the same crate, test-first.

**Notes.** Rejected: a Makefile or `justfile` (another tool to install, and shell syntax that differs on Windows) and
shell scripts in CI (the local run would drift from CI). A Rust program needs nothing but the pinned toolchain and runs
the same on Linux, Windows and macOS. The gate runs every step after one fails, so one run shows everything that is
wrong; a step that reads another's result (the coverage floors read the tests' summary) is marked failed, not run,
when that one failed. Tools the gate needs besides the toolchain: `cargo-llvm-cov`, `cargo-nextest`, `cargo-deny`; a
failing step says how to install them. Proposal, not confirmed by the owner.
