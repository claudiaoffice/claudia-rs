---
id: D3069
title: "Lock times are set by the host: idle, longest and pause, in whole seconds"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P10, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3069 · Lock times are set by the host: idle, longest and pause, in whole seconds

`LockTimes { idle, longest, pause }` is kept by the replica and set by the host (`Replica::set_lock_times`); the
defaults are 5 s, 120 s and 2 s. `idle` ends a session after so long without a keystroke; `longest` is how long a
session lasts at most before its lock is handed over, and how old a claim may be and still refuse a step here (D3065);
`pause` ends an undo unit inside a session when no word ended it before. `Session::is_over` tells the host when idle or
longest is reached; ending and handing over are the host's. Times are whole seconds.

**Notes.** Proposal P10 of `e18-1-locks.md`. D3028 makes the times parameters; the pause is one more, from "grouped by
word or pause" (Taiga #1012). With whole seconds a pause of one second would cut a word at each tick (Fable); finer
times would need milliseconds for keystrokes only. The defaults are a first guess for experiment. Code: `lock.rs`,
`session.rs`. Agreed with the owner on 2026-12-17 (Taiga #1023).

Superseded in part, 2026-12-23, by D3118: the default `idle` is 2 s, not 5 s. What stands: everything else.
