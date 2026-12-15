---
id: D3002
title: "Clippy's default and pedantic lints fail the gate; function length has a soft and a hard limit"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.0 Cargo workspace and the gate"
supersedes: []
superseded-by: []
---

# D3002 · Clippy's default and pedantic lints fail the gate; function length has a soft and a hard limit

The lints are set once, in `[workspace.lints]` of the root `Cargo.toml`: rustc denies missing docs and forbids unsafe
code; clippy's default and pedantic groups and a few chosen lints (`unwrap_used`, `expect_used`, `panic`, `todo`,
`dbg_macro`, printing, `allow_attributes`) warn, and the gate turns every warning into an error. Tests may unwrap,
expect, panic and print.

Function length has two limits. Above the hard limit of 100 lines (`clippy.toml`) the gate fails; above the soft limit
of 60 (`crates/xtask/hints/clippy.toml`) the gate lists the function under "readability hints", and review decides
whether it reads well as it is (a table, a long `match`) or wants splitting. A cognitive complexity of 15 and 6
arguments are hard limits. A function may go over a hard limit only with `#[expect(clippy::…, reason = "…")]`. The
limits may only go down.

**Notes.** Warnings rather than errors in the configuration, so that an editor shows them while one works and the
gate decides. `allow_attributes` makes every exception an `#[expect(…, reason = "…")]` (coding standards §1). Length is
a rough measure of readability: a long, flat list reads well, a short nest of conditions does not. So length is mostly
a hint, and complexity, which measures nesting and branches, is the hard rule. The hints run clippy a second time in a
target folder of their own, so that its results never mix with those of the lints. The nursery group is left out
because its lints change between releases. The soft and hard length limits were chosen by the owner, 2026-12-15;
complexity and arguments are a proposal, not confirmed by the owner.
