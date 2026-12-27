---
id: D3004
title: "Our crates are GPL-3.0-or-later; dependencies only under licences that combine with it"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Cargo workspace and the gate"
supersedes: []
superseded-by: []
---

# D3004 · Our crates are GPL-3.0-or-later; dependencies only under licences that combine with it

claudia is licensed under the GNU GPL version 3 or (at your option) any later version, and every crate of the
workspace declares `GPL-3.0-or-later`. `deny.toml` allows dependencies under Apache-2.0 (also with
the LLVM exception), BSD-2-Clause, BSD-3-Clause, ISC, MIT, MPL-2.0, Unicode-3.0 and Zlib; adding a licence is a patch
that says why. It also denies yanked crates, known advisories, more than one version of a crate, wildcard versions,
and crates from anywhere but crates.io.

**Notes.** "Or later" lets claudia move to a later GPL version without asking every contributor. Each allowed licence
is compatible with GPL-3.0. Confirmed by the owner, 2026-12-15.

Superseded in part, 2026-12-27, by D3243: the six file libraries of import and export are licensed "MIT OR Apache-2.0".
Every other crate stays GPL-3.0-or-later, and the list of allowed dependency licences stands.
