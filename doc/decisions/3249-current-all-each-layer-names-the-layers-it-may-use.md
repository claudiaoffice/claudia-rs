---
id: D3249
title: "Each layer names the layers it may use, and the gate checks it"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: building the Word import (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3249 · Each layer names the layers it may use, and the gate checks it

`cargo xtask layering`, a step of the gate, compares what each crate of the workspace depends on, as `cargo metadata` tells it,
with a table of layers in `crates/xtask/src/layering.rs`. Every crate stands in one layer, and a layer names those below it that
its crates may use. A crate that is in no layer fails the gate, so whoever adds one says where it stands. What a crate
needs only for its tests counts too.

**Notes.** Agreed by the owner on 2026-12-27. Being below is not enough: by height alone an engine could use the protocol or a
file library, which D3241 forbids. The file libraries may use only each other (D3243), in their tests as well, and Word's
uses nothing of OpenDocument's. The table does not keep the mapping of one app from another app's engine; review does. A crate
that needs a layer it does not name yet is a change of the table, seen in review.
