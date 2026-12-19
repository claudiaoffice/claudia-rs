---
id: D3076
title: "A session hand-over at the longest time makes the result with the claim kept, then claims the new session, then releases"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 M2: lock sessions in the document host (#1044)"
supersedes: []
superseded-by: []
---

# D3076 · A session hand-over at the longest time makes the result with the claim kept, then claims the new session, then releases

D3120 hands a lock session over at the longest time: the result, the new claim, then the old release, so that the
marks others draw have no gap. The kernel gives it as one new call and two it had:

1. `Replica::make_result_keeping_claim(session, time, rights)` makes the session's result as `end_session` does (saved
   with the result's id first, made once), but keeps its claim and its saved session. It returns the result and the
   names, as `end_session` does.
2. `Replica::begin_session` begins the new session on the words around the caret, which the names give. It claims
   them through `make_lock`, stored before delivered (D3050), and saves the new session over the old one. The old
   claim does not refuse it: a claimant's own claims never beat each other (D3062).
3. `Replica::release` releases the old claim.

When the new session cannot begin, as when another device's claim holds those words by now, the old session ends
with `end_session`. That call finds the result made by its saved id, so it only releases and forgets.
`TextTyping::hand_session_over` in `claudia-composes` runs these steps and hands out every lock entry made, in order
(#1088); #1088's tests repeat its kernel calls in the same order, since the kernel's tests cannot call composes.

A session's deadline is a read of the kernel, `Session::deadline(idle, longest)`: the first second at which
`Session::is_over` holds, which is now defined by it.

**Notes.** *Crash safety.* Between any two writes, recovery (D3074) is right. After step 1, the saved session names its
result, so recovery makes it once and releases the old claim. After step 2, recovery ends the new session (empty) and
releases both claims, the old one through the list of openings not closed cleanly. #1088's scenario and property test
(`crates/claudia-core/tests/claims_stored_first/`) now hand over in this order, with the store failing at each write and
a crash after.

*Options.* (a) One kernel call doing all three steps, given a function that picks the new stretch from the text after
the result. (b) The split above. Fable chose (b), as cheapest to reverse: one small kernel call, and the stretch stays
the domain's (D3028: which stretch is the app's). Its conditions are taken: the call returns the names, so that the caret
maps through them before the new session begins, and it is not named like the private `make_result` or the public
`made_result`.

*A caret hidden after the result.* If the old claim lost, its result is pending and hidden, and so is the caret's
character. `TextTyping` then begins no new session and ends the old one (found by its test of a refused session hand-over).

Agreed by the owner on 2026-12-19, as written (decisions review).
