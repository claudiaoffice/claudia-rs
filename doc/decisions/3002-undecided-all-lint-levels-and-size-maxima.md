---
id: D3002
title: "Clippy's default and pedantic lints fail the gate; functions stay small"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.0 Cargo workspace and the gate"
supersedes: []
superseded-by: []
---

# D3002 · Clippy's default and pedantic lints fail the gate; functions stay small

The lints are set once, in `[workspace.lints]` of the root `Cargo.toml`: rustc denies missing docs and forbids unsafe
code; clippy's default and pedantic groups and a few chosen lints (`unwrap_used`, `expect_used`, `panic`, `todo`,
`dbg_macro`, printing, `allow_attributes`) warn, and the gate turns every warning into an error. Tests may unwrap,
expect, panic and print. The maxima in `clippy.toml`: 60 lines per function, a cognitive complexity of 15, 6
arguments. They may only go down.

**Notes.** Warnings rather than errors in the configuration, so that an editor shows them while one works and the
gate decides. `allow_attributes` makes every exception an `#[expect(…, reason = "…")]` (coding standards §1). The
maxima are a first guess, below clippy's defaults (100, 25, 7) in line with "small functions with one job"; the
nursery group is left out because its lints change between releases. Proposal, not confirmed by the owner.
