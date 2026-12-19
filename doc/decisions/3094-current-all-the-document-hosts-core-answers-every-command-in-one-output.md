---
id: D3094
title: "The document host's core answers every command in one output and runs its own follow-ups"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the document host"
supersedes: []
superseded-by: []
---

# D3094 · The document host's core answers every command in one output and runs its own follow-ups

The synchronous core of a document host (D3081) answers every command with one `HostOutput { windows, connections }`:
each window's events and each connection's events, in order. A command that answers the window or connection that
asked returns that answer beside it, `(answer, HostOutput)`; the thin task sends the events first and the answer after
(D3005). What this device made, steps and lock entries stored before they were delivered (D3050), is routed to the
connections by the core and is not part of the output.

Every command ends with one finishing step the core runs itself, in this order: deliver, settle (a claim that lost ends
the live session, D3102), refresh each window's shown text (Q4 of the design skeleton), route what was made to the
connections. No caller calls a follow-up step. A window that fell behind is found by the thin task, which alone sees
its full channel; its detach comes back into the core as an ordinary command, with the same finishing step.
`close()` returns `HostClosed { store_failed, output }`. A step from another device that is refused (it does not
unseal, or is over a limit, D3163) is refused before the replica is touched, and carries no output.

**Notes.** *Why:* on main and the open branches the core answered in three shapes (`HostOutput { windows, made }`,
`HostEvents { windows, connections }`, a bare list of window events from `receive`), and the follow-ups were
remembered by the thin task (`settle` after `receive`, routing made steps) or written by hand at the end of nine
methods (`refresh`). A command that forgot one left windows showing stale text or a lost claim's session running. With
the follow-ups inside, the core is tested in one call per command through `HostOutput` alone, and #1060, #1061 and
#1063 add commands without learning an order. *Amends* the design skeleton §3.2, where each method returned
`Vec<HostOutput>`. *Rejected:* each command returning its own output type (the callers would still merge them);
the thin task running the follow-ups (it would need to know the order, and its tests would need channels).

*Built so far* (Taiga #1053, with the merge of pull requests 55 and 57): `HostEvents` is gone; `receive(from, sealed,
now) -> Result<HostOutput, StepRefusal>` delivers, settles, refreshes and passes the step on in one call, and the thin
task no longer settles after it. `receive` takes the time, as settling may end a session, whose result is stamped. Until
the Taiga task that brings every other command to this shape, `HostOutput` also keeps `made`, which the thin task
routes: it is the only way out lock entries have until Taiga #1060.

Agreed with the owner on 2026-12-19 (code-architecture talk).
