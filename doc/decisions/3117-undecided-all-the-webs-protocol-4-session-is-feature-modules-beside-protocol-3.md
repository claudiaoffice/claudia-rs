---
id: D3117
title: "The web's protocol 4 session is feature modules over one state, beside the protocol 3 sessions"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the web's session layer on protocol 4 (#1048)"
supersedes: []
superseded-by: []
---

# D3117 · The web's protocol 4 session is feature modules over one state, beside the protocol 3 sessions

The protocol 4 session layer lives in `web/app/lib/protocol-4/`, beside `base-session.ts` and the app sessions, which
stay on protocol 3 untouched. It is made of feature modules: the window socket (framing, typed requests, events by
name), reconnecting (status, close codes, connecting again), people (who is here, where, their locks and previews), and
other devices (connected, apart, the also-wrote note). `ComposesSession4` composes them over one reactive state. Each
module keeps its own part of the state and is told every welcome with its socket (`WindowFeature`); the text view
(#1055) and the drawing of marks (#1056) join as further features. Every method, answer and event is typed by the
generated `protocol-4.generated.ts`; the one place a frame's data is taken for its event's type is the socket's
dispatch, and an exhaustive list typed by `Events` keeps the known event names in step with the schema.

**Notes.** The transition plan asks for this split anyway ("The web layer"); doing it on protocol 4's few methods
first shows its shape on a small part. *Rejected:* (b) a `BaseSession` generic over the protocol: it touches all three
app sessions and the protocol 3 code that stays; (c) one module per protocol method: shallow. Second opinion (Fable):
agreed with changes, folded in: the event dispatch is the socket's, the close codes are reconnecting's, and the locks
are read in one place (`locksOf`). Taiga #1048.
