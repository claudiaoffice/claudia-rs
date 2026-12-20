---
id: D3177
title: "A locked refusal says whose lock it is: own_window, and held_by when the holder can be named"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Presence and previews between devices, for the first P2P cut (Taiga #1061)"
supersedes: []
superseded-by: []
---

# D3177 · A locked refusal says whose lock it is: own_window, and held_by when the holder can be named

Amends the protocol 4 `ProtocolError` (D3005, D3128), as #1056's review asked on Taiga #1061.

- A `locked` error carries **`own_window: boolean`**: true when the device's own author holds the words in another
  window, false when someone on another device holds them. Other errors leave it out.
- **`held_by`** is the holder's name: the device's author for its own other window, as `held`, `people` and
  `previews` name it (D3107, D3133); another device's person by the name in their presence (D3161). It is left out
  where that person cannot be named here, as when their presence has not come or was forgotten.
- A client tells "you, in another window" by `own_window`, never by a name, since a peer may share this window's name
  (D3134).

**Notes.** Agreed by the owner on 2026-12-20 (decision card in the project, and Taiga #1061). It ends D3134's stopgap,
under which a `locked` refusal was always one's own other window. *Rejected:* `held_by: null` for a person who cannot
be named, which would have made clients tell a missing field from a null one, while previews already mark one's own
other window by a flag.
