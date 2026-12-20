---
id: D3178
title: "Who is here lists the windows of other devices, by the name and colour their presence carries"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Presence and previews between devices, for the first P2P cut (Taiga #1061)"
supersedes: []
superseded-by: []
---

# D3178 · Who is here lists the windows of other devices, by the name and colour their presence carries

Taiga #1061 says other devices' people appear with the name and colour carried in their presence (D3161). The window's
"Who is here" list shows them, as it shows the device's own other windows.

- **Who is listed.** Each window of another device whose presence is kept and on this device's branch, as its carets are
  shown (D3061, D3162). It goes when the presence is forgotten, leaves the branch, or no longer names the window.
- **How.** A protocol 4 `Person`: `user` the name the presence carries, empty when its author gave none; `color` the
  presence's colour. A window just attached finds them in the welcome's `people`; then each comes with `joined` and goes
  with `left`.
- **Its id.** A number the device gives each window of another device while its presence is kept, counting from 2^31,
  far above its own windows' connection ids, which count from 0. The window's caret in `people` has the same id, so a
  client keys both by it.
- **The presence lists every window attached**, also one that shows no caret yet (D3175's `windows`), so that a window
  that has not moved its caret is listed too.

**Notes.** Agreed by the owner on 2026-12-20 (decision card in the project, and Taiga #1061), after #1065's two-device
browser test found other devices missing from the list. *Rejected:* a later task of its own; a caret id spelt from the
opening and window number, which does not fit protocol 4's numeric `ConnectionId`.
