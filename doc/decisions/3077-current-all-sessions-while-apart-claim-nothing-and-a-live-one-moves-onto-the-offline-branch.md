---
id: D3077
title: "Sessions while apart claim nothing, refused on main; a live session moves onto the offline branch before it ends"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 M2: lock sessions in the document host (#1044)"
supersedes: []
superseded-by: []
---

# D3077 · Sessions while apart claim nothing, refused on main; a live session moves onto the offline branch before it ends

D3120's Apart section asks two things of the kernel, which it gives so:

- `Replica::begin_session`, told not to claim, begins a lock session that claims nothing, on any branch, started or
  not. On main, by either of its names (`Branch::Main`, or the id of the creating step), such a session is refused with
  a new `MakeError::Unclaimed`: every session there claims. Only the host knows that the device is apart, so it says
  so. (Built first as a call of its own, `begin_unclaimed_session`; the owner chose the flag, see below.)
- `Replica::move_session(session, branch)` puts a live session on another branch, its claim kept, and saves it. This is
  step 2 of D3120's order that survives a kill. `end_session` then makes the result on the offline branch, which starts
  it, and releases the claim on main, the branch it covers (D3061). A kill after the move makes the result on the offline
  branch at recovery, since `recover` ends a saved session onto the branch it names.

`TextTyping` (`claudia-composes`) types while apart with these calls. `go_apart(offline)` finishes an ending that failed
before, on the branch it was on, then moves the live session onto `offline`, ends it there, and types on `offline`
without claims. `come_back(branch)` ends the session on the offline branch and types on `branch` with claims (Taiga
#1063).

`Branch::From(H)` never turns into the id of the branch its first step starts: a second step made on `From(H)` would
start a second branch. So `TextTyping` switches to `Branch::Id(step)` as soon as it makes the first step on a branch not
started yet, on every path that makes one: a session's result, a step of its own, and a result made by an ending that
failed.

**Notes.** Fable agreed with a new method over a parameter of `begin_session` (additive, so cheaper to reverse), and
asked that the main check resolve the branch first, as it does. Its pitfalls are taken: the switch to `Branch::Id` on
every path; H holds the last dot of each own pending step (`Step::last`), as heads and `Branch::takes` do; an
unfinished ending is finished before the move. Storing that the device is apart, with H (step 1 of D3120's order), is
#1063's `AuthorPlace`; until then a kill after the move puts the result on a branch the restarted host does not know of,
so `device_apart` is not called by the program yet.

Amended and agreed by the owner on 2026-12-19 (decisions review): "begin_session should get its flag … begin_session
and begin_unclaimed_session should really fold into begin_session." The session that claims nothing is begun by
`begin_session` with a flag, not by a call of its own; the refusal on main stays. Fable's reason for a separate call,
that it was cheaper to reverse, is overruled. The code change is Taiga #1184.
