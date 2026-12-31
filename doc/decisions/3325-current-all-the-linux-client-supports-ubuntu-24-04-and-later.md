---
id: D3325
title: "The Linux client supports Ubuntu 24.04 and later"
status: current
applies-to: all
date: 2026-12-30
round: "E18.12 The Linux desktop client (Taiga #997)"
supersedes: []
superseded-by: []
---

# D3325 · The Linux client supports Ubuntu 24.04 and later

The oldest system the Linux client has to work on is Ubuntu 24.04, with GTK 4.14 and libadwaita 1.5. It uses nothing newer without a way that works there too.

**Notes.**

*Why.* It is the long-term release before the current one, 26.04, and many people still have it.

*Follows.* CI's usual machine has 26.04, so the client gets a job on `ubuntu-24.04` too. Not checked yet: the trial ran on 26.04 only.

The design is in `doc/notes/e18-12-architecture.md`. Agreed by the owner on 2026-12-30.
