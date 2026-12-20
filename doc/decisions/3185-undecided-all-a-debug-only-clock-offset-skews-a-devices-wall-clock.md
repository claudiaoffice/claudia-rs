---
id: D3185
title: "A debug-only clock offset sets a device's wall clock off, for the tests of skewed clocks"
status: undecided
applies-to: all
date: 2026-12-20
round: "E18.9 Convergence with real processes (Taiga #1064)"
supersedes: []
superseded-by: []
---

# D3185 · A debug-only clock offset sets a device's wall clock off, for the tests of skewed clocks

`claudia --debug --debug-clock-offset SECONDS` sets the wall clock of every document host of the program that many
seconds ahead of the system's, or behind it for a negative number; without `--debug` the option is refused, and its
default is 0. The document hosts no longer read the system's clock themselves: each is handed a `WallClock`, and tells
its core the time from it (D3081), for steps, lock entries, sessions and their deadlines; a new document's creating
step takes its time from it too. The monotonic clock (the apart grace, D3181; a connection's quiet time, D3164) is not
set off, as a system's monotonic clock never jumps with its wall clock.

**Why.** Taiga #1064 asks for convergence tests with clocks that differ between devices, since a claim's time is its
author's wall clock and a device holds it until that time plus the longest time on its own clock (D3065, D3164's
"Clock skew"). The device harness starts real programs on one machine, which share one system clock.

**Options.**
- (a) This option. Runs wherever CI runs (Linux, Windows, macOS); tests claudia's own handling of time; the hidden
  `SystemTime::now()` of the document host becomes one clock it is handed. Costs a test hook in the program, refused
  without `--debug`, which already serves a route never to be used with a person's documents (D3101).
- (b) libfaketime on Linux, preloaded into the program with an offset. No change to claudia; but the skew tests run on
  Linux only, and test the preload as much as the program.

**Notes.** Proposed by the thread of #1064 with (a) recommended; the owner's choice was asked on 2026-12-20 and is
still open. Taiga #1064.
