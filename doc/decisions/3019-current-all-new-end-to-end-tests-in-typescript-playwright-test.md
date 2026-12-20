---
id: D3019
title: "New end-to-end tests are written in TypeScript with Playwright Test; the imported Python specs only check"
status: undecided
applies-to: all
date: 2026-12-20
round: "E18.3 composes: text, the one-device scenarios (#1057)"
supersedes: []
superseded-by: []
---

# D3019 · New end-to-end tests are written in TypeScript with Playwright Test; the imported Python specs only check

End-to-end tests written from now on, against the `claudia` program and the web build, are TypeScript run by
Playwright Test (`@playwright/test`). The device harness (`tests/e2e/devices/`) is one of them: it and its tests are
ported from Python, #1057's scenarios with it. They are typed strictly and linted with ESLint (coding standards §1),
and they run in Firefox and in Chromium, Firefox first (§2).

The specs imported from the predecessor at 52af93e (`tests/e2e/specs/`, pytest with Playwright for Python) stay as
they are. They are used to check that the Rust program does what the Python server did, and nothing new is added to
them. A spec that is rewritten for the Rust program is rewritten in TypeScript.

**Notes.** No decision chose Python for the device harness (#1049): it was written beside the imported specs, in their
language, and like the conformance suite (D3017). That goes against coding standards §1, which keeps Python for
shims and UserFunctions. TypeScript is the web client's language, so a test reads the same types and words as the
window it drives, and one toolchain fewer is needed to work on the web side.
*Rejected:* Rust. Playwright has no maintained Rust binding, and the Rust crates for browser automation (WebDriver or
the Chrome DevTools Protocol) do not drive Firefox and Chromium alike. *Rejected:* keeping Python for the harness only,
since every task of Step 4 (#1060, #1061, #1065) would add more of it.
*Left open:* whether the conformance suite (D3017) and the PyO3 loop (D3016) follow. They test against the Python
core, as their purpose is, and are not end-to-end tests of the web build.
