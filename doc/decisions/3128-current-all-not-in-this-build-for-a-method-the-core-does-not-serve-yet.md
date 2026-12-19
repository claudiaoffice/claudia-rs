---
id: D3128
title: "Protocol 4's error codes are typed; not_in_this_build for a method the core does not serve yet"
status: current
applies-to: all
date: 2026-12-19
round: "E18.3 composes: text, text methods and events (#1053)"
supersedes: []
superseded-by: []
---

# D3128 · Protocol 4's error codes are typed; not_in_this_build for a method the core does not serve yet

The error of an answer that failed is typed in `claudia-protocol` (`ErrorCode`, `ProtocolError`) and so in the schema
and the web's generated TypeScript. The codes are protocol 3's, but `stale` (D3012), and one more:
`not_in_this_build`, for a method of protocol 4's table that this build of the core does not serve yet. The error stays
open, as D3005 has it (`{"code", "message", ...}`): it may carry `held_by` with `locked` and `retry_after` with
`too_many_tries`, and a client passes over fields it does not know.

The document host's refusals of an edit map to codes in `window` (Taiga #1042, #1053): a character not here is
`not_found`, a part someone holds is `locked` (with `held_by` when the holder is another person), a store that failed is
`not_saved`, and an edit too large is `bad_request`.

**Notes.** *Why typed:* until now neither the crate nor `protocol-4.md` listed the codes, so the web and the
conformance harness spelled them by hand, against D3014 and D3015. *Why `not_in_this_build`:* `unknown_method` says a
method is not in protocol 4: a client's bug. The first P2P cut serves only some of the table's methods, and the web
should tell "not built yet" from a bug (the design skeleton, #1042: "'not in this build' for the rest"). D3012 keeps
protocol 3's codes, so a new code needs the owner. Second opinion (Fable): typed codes yes, the envelope private in
`window`, `not_in_this_build` justified as a different fact from `unknown_method`. Asked by #1042. Taiga #1053.

Agreed with the owner on 2026-12-19 (Taiga #1053).
