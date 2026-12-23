---
id: D3099
title: "GET /api/docs lists the device's documents, and only for claudia's own page"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2: starting claudia and creating a text"
supersedes: []
superseded-by: []
---

# D3099 · GET /api/docs lists the device's documents, and only for claudia's own page

`GET /api/docs` answers `{app, apps, documents}`, in the shape the front page already reads from the predecessor's
server: `app` is `composes` and `apps` holds only it. Each document has its `id`, `app`, `name` (empty when it has
none), `modified` (when its latest step was made, in whole seconds since 1970) and `online` (how many of this device's
windows are on it). The one changed last comes first. A document that could not be opened is left out.

The list is asked of the running document hosts, never read from the files, as one writer owns each replica (D3081).

Any request whose `Origin` names another page than claudia's own is refused with 403, not only a `WebSocket`: the list
holds the ids that open the documents and the names people gave them. No CORS header is ever sent, and no name is
logged.

**Notes.** Agreed with the owner on 2026-12-23. A program on the same computer can read the list, as it can read the
data folder. Second opinion (Fable): agreed. Extends D3101.
