---
id: D3019
title: "New end-to-end tests are written in TypeScript with Playwright Test; the imported Python specs only check"
status: current
applies-to: all
date: 2026-12-20
round: "E18.3 composes: text, the one-device scenarios (#1057)"
supersedes: []
superseded-by: []
---

# D3019 · New end-to-end tests are written in TypeScript with Playwright Test; the imported Python specs only check

End-to-end tests written from now on, against the `claudia` program and the web build, are TypeScript run by
Playwright Test (`@playwright/test`), in `tests/e2e/devices/` as a package of their own. They are typed strictly and
linted with ESLint (coding standards §1), and they run in Firefox and in Chromium, Firefox first (§2). #1057's
scenarios are the first, ported from the Python they were first written in.

The Python already there stays and is used to check our work: the specs imported from the predecessor at 52af93e
(`tests/e2e/specs/`, pytest with Playwright for Python) and the device harness's earlier tests (#1042, #1045, #1049,
#1059). Nothing new is added to them. A test of theirs that is rewritten is rewritten in TypeScript.

A test stops a device by closing its standard input (`claudia --until-input-closes`): a Node program can send another
no Ctrl-C on Windows, and a test that is killed itself closes the input of every program it started.

**Notes.** Agreed by the owner on 2026-12-20. No decision chose Python for the device harness (#1049): it was written beside the imported specs, in their
language, and like the conformance suite (D3017). That goes against coding standards §1, which keeps Python for
shims and UserFunctions. TypeScript is the web client's language, so a test reads the same types and words as the
window it drives, and one toolchain fewer is needed to work on the web side.
*Rejected:* Rust. Playwright has no maintained Rust binding, and the Rust crates for browser automation (WebDriver or
the Chrome DevTools Protocol) do not drive Firefox and Chromium alike. *Rejected:* keeping Python for the harness only,
since every task of Step 4 (#1060, #1061, #1065) would add more of it.
*Left open:* whether the conformance suite (D3017) and the PyO3 loop (D3016) follow. They test against the Python
core, as their purpose is, and are not end-to-end tests of the web build.
