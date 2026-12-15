---
id: D3005
title: "Protocol 4 keeps the framing of protocol 3"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 1: the rules"
supersedes: []
superseded-by: []
---

# D3005 · Protocol 4 keeps the framing of protocol 3

The framing of protocol 3 stays: JSON text frames over one WebSocket per open document.

```
client → core   {"id": 7, "method": "<name>", "params": {...}}
core → client   {"id": 7, "ok": true, "result": {...}}
                {"id": 7, "ok": false, "error": {"code": "<code>", "message": "...", ...}}
core → client   {"event": "<name>", "data": {...}}
```

Every request gets exactly one answer with its `id`; events a request causes are sent before its answer. A method has a
name in `snake_case`, an effect (read, view, command, print, history, shared, people, private, D2026) and the
role it needs. The connection begins with `hello`, as now (credentials in a frame, never in the URL), and the close
codes 4400–4513 keep their meaning.

**Notes.** None of it is tied to a server or to positions, the web's link layer is built on it, and changing it would
cost the web work for nothing. Rule R1 of `doc/protocol/protocol-4.md`; agreed with the owner, 2026-12-15.
