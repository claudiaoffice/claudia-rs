---
id: D3038
title: "A rights check on receipt, as a hook from M1 on"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3038 · A rights check on receipt, as a hook from M1 on

The kernel's receive path asks a rights check, given the author, the kind of step and its causal past, whether the step was allowed. In M1 the check allows everything; M9 fills it in. A refused step is stored but never applied, the same on every replica.

**Notes.** SEC-25: forged step kinds got through Python's `apply`. Cryptography paper, decision 21: every replica checks a step on receipt. With the hook in place from the start, the receive path does not change in M9. Grilling of #1008, Q24.

Superseded in part, 2026-12-26, by D3197: whether a step was allowed depends on its causal past and on the people
records here, and is judged again when a record changes that. That every replica checks a step on receipt, and that a
refused step is stored and never applied, stands.
