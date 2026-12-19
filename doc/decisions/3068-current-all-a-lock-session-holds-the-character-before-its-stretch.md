---
id: D3068
title: "A lock session holds the character before its stretch; its result is made unchecked, once"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P9, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3068 · A lock session holds the character before its stretch; its result is made unchecked, once

A session claims the visible characters of its stretch, cut to the end of the text, with the character before them and
the deleted characters among them. It keeps the locked text: the kept characters by id with a removed mark, and the new
ones without ids. Its result, made by `end_session`, is one step on the claim's branch (D3028): one insert per stretch
of new characters, after the kept character before it or the character before the stretch, and at most one delete; then
the release after it. The result is never refused for a held part: a lost, expired or owner-released claim would
otherwise lose typing; where its claim lost, it is pending. The saved session records the claim, the branch and, before
the result is made, the result's id; a step with that id counts as the result only if its author and payload are the
result's. `recover_session` ends a session after a crash onto its branch without making the result twice, and releases
every other unreleased claim of its device.

**Notes.** Proposal P9 of `e18-1-locks.md`. *Why:* typing at the start of the stretch goes after the character before
it, so it must count as inside (the spike's left border); a colleague who had not seen a delete inside the stretch may
still type after the deleted character (Fable found this). The cost: a colleague's delete of the border character is
held too, and two sessions side by side overlap on it. Fable's better option, a hold of the anchor alone that only
inserts after it touch and claims ignore when they overlap, is left for when the domain claims words (M3). Recording the
result's id first makes ending again after a store failure or a crash make it once (Fable found the double result);
recording the branch keeps a session whose claim was pruned off another branch. Releasing at once in `begin_session`
after a failed save was rejected, as the store that just failed would likely fail the release too. Code: `session.rs`,
`replica/sessions.rs`. Agreed with the owner on 2026-12-17 (Taiga #1023).

Superseded in part, 2026-12-17, by D3074: gone are the name `recover_session` and "of its device"; `recover` ends the
saved session as a step of the current opening and releases the claims not released of the openings the caller names.
What stands: the session's result is made once, after a crash too, then released, and the rest of the session. Amended
2026-12-18 with the owner, wording only: "one insert per chunk of new characters" became "one insert per stretch of new
characters", since the text model has a text chunk of its own (Taiga #1051).

Amended 2026-12-19 with the owner's agreement (Taiga #1115, decisions review; the fix itself agreed 2026-12-18):
the result names only characters its branch
holds.
