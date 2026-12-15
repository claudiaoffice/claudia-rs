---
id: D3004
title: "Our crates are GPL-3.0-only; dependencies only under licences that combine with it"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.0 Cargo workspace and the gate"
supersedes: []
superseded-by: []
---

# D3004 · Our crates are GPL-3.0-only; dependencies only under licences that combine with it

Every crate of the workspace declares `GPL-3.0-only`. `deny.toml` allows dependencies under Apache-2.0 (also with
the LLVM exception), BSD-2-Clause, BSD-3-Clause, ISC, MIT, MPL-2.0, Unicode-3.0 and Zlib; adding a licence is a patch
that says why. It also denies yanked crates, known advisories, more than one version of a crate, wildcard versions,
and crates from anywhere but crates.io.

**Notes.** The README says "GNU GPL version 3" without "or later"; `-only` is the literal reading, and whether the
owner wants "or later" is open. Each allowed licence is compatible with GPL-3.0. Proposal, not confirmed by the owner.
