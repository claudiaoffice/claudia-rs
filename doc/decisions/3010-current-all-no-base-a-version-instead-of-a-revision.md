---
id: D3010
title: "No base; a version instead of a revision; no stale"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 1: the rules"
supersedes: []
superseded-by: []
---

# D3010 · No base; a version instead of a revision; no stale

`base`, which 144 methods take so the server can refuse an edit against an old view, goes: an id stays valid however
the document changed around it. A command's answer carries the `version` of the document after it: an opaque string
(the kernel's version vector, M1) that clients compare only for equality and send back only where a method asks for
one (`peek_revision`, replay). `revision` (`"main:12"`) and the `stale` error go. The restore consensus goes with them
(`propose_restore`, `propose_switch`, `answer_restore`, `withdraw_restore`, `restore_policy`, `set_restore_policy`, the
events `restore_proposed` and `restore_resolved`): restoring a checkpoint starts a personal branch (P2P design, decision
20).

**Notes.** `base` and `stale` existed because commands named positions; with ids they protect nothing (transition plan,
"`base` sent twice"). A number per line cannot order steps made on several devices; a version vector can. Rule R6 of `doc/protocol/protocol-4.md`; agreed with the owner, 2026-12-15.
