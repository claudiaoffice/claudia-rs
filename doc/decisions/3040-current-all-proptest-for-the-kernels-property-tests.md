---
id: D3040
title: "proptest, without its default features, for the kernel's property tests"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: ids, steps and the causal buffer (#1009)"
supersedes: []
superseded-by: []
---

# D3040 · proptest, without its default features, for the kernel's property tests

`claudia-core` has `proptest` as a dev-dependency, with only its `std` feature. The kernel's property tests (coding
standards §2, "copies converge") generate random steps, devices and orders of delivery with it, shrink a failure to
its smallest case, and keep the seeds of past failures in `*.proptest-regressions` files beside the tests, which are
committed.

**Notes.** The owner allowed `proptest` for this before M1. Its default features add forking and timeouts per case
(`rusty-fork`, `tempfile`, `rustix`, `windows-sys`); the kernel's tests need neither, and without them the lock file
gains 15 crates instead of 34. Licence MIT or Apache-2.0; maintained (1.12, 2026). The alternative, a seeded generator
of our own as in the spike, gives no shrinking: the first failure of #1009 shrank to one step of one device. A
dev-dependency is not part of the kernel's build, so the kernel stays pure (CONTRIBUTING rule 7).
