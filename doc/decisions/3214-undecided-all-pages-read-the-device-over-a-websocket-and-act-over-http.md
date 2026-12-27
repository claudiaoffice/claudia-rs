---
id: D3214
title: "Pages read the device over a WebSocket at /api/device/events, and act over HTTP"
status: undecided
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: sending a document (Taiga #1216)"
supersedes: []
superseded-by: []
---

# D3214 · Pages read the device over a WebSocket at /api/device/events, and act over HTTP

`/api/device/events` is a `WebSocket`. It sends the whole state in JSON as the page connects, and again each time it changed: `device`
(`name`, `address`, `reach`), `places`, `received` and `sent`. The page sends nothing. When the `WebSocket` closes, as when claudia
was stopped, the page connects again by itself every two seconds, and takes the whole state anew.

| Request | Does |
| --- | --- |
| `POST /api/device/offers` with `{"document": id, "to": {"address": …}}` or `{"to": {"place": id}}` | offers a document; answers `{"offer": number}`, or an `error`: `no_address`, `no_place`, `no_document` |
| `POST /api/device/offers/{number}/accept`, `/decline`, `/take-back`, `/dismiss` | 204; 409 `no_longer_possible` when it was answered or taken back meanwhile |

`dismiss` says that the person has read how an offer ended; no page shows it from then on. The check for the program's own address
(D3101) covers all of it.

**Notes.** The architecture note names server-sent events. A browser opens at most six connections to one address over HTTP/1.1,
counted over all tabs, and each page would keep one: with six texts open, a seventh stays blank. A `WebSocket` doesn't count towards
the six. *Rejected:* one tab that holds the stream and passes it on to the others, which has to be handed over whenever that tab
closes. The state is sent whole, as it is small and a page that missed something needs no way to catch up. Second opinion: Fable.
Proposed, not yet agreed by the owner.
