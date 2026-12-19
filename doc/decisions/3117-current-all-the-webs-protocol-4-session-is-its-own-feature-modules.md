---
id: D3117
title: "The web's protocol 4 session is its own feature modules; protocol 3 and base-session.ts are obsolete"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the web's session layer on protocol 4 (#1048)"
supersedes: []
superseded-by: []
---

# D3117 · The web's protocol 4 session is its own feature modules; protocol 3 and base-session.ts are obsolete

The web's protocol 4 session lives in `web/app/lib/protocol-4/` and stands alone: it imports nothing of protocol 3.
It is made of feature modules, each with one job, a small interface and its own part of the window's state:

- `framing.ts`: the frames, requests by id, their answers and refusals (protocol 4's error);
- `window-socket.ts`: the window socket, its hello, typed requests and events by name, and giving an attempt up;
- `device-link.ts`: the window's status, the close codes and their words, connecting again by itself (D3116);
- `people.ts`: who is here, where, their locks and previews;
- `other-devices.ts`: `connected`, `apart` (D3129) and the also-wrote notes;
- `device-composes-session.ts`: `DeviceComposesSession` composes them over one reactive state; each module, and each
  further feature such as the text view (#1055), is told every welcome with its socket (`WindowFeature`).

Every method, answer and event is typed by the generated `protocol-4.generated.ts`. The one place a frame's data is
taken for its event's type is the socket's dispatch; a list typed by `Events` keeps the known event names in step with
the schema. Protocol 3, `base-session.ts` and the app sessions on it are obsolete and are removed in a task of their
own, once nothing needs them; until then they stay as they are, and nothing here reuses them.

**Notes.** The owner, 2026-12-19: protocol 3 and the Python ways of communication are no longer relevant in this
repository; the new session parts are to be better structured than `base-session.ts` (one class of 1,840 lines with
about fifteen jobs, the transition plan's "The web layer"). *Rejected:* (b) splitting `base-session.ts` and keeping
protocol 3 beside it: work on code that goes; (c) sharing protocol 3's `Link` framing and close codes: ties the new
layer to what is removed. Second opinion (Fable): agreed with changes, folded in: the event dispatch is the socket's,
the close codes are the device link's, and the locks are read in one place (`locksOf`). Taiga #1048.

Agreed by the owner on 2026-12-19, as written (decisions review).
