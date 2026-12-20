---
id: D3176
title: "Another device's carets go when its presence is forgotten; its held words and previews go when this device is apart"
status: undecided
applies-to: all
date: 2026-12-20
round: "E18.9 Presence and previews between devices, for the first P2P cut (Taiga #1061)"
supersedes: []
superseded-by: []
---

# D3176 · Another device's carets go when its presence is forgotten; its held words and previews go when this device is apart

Amends D3162 and D3164, as Taiga #1061's description, changed with the owner's agreement on 2026-12-18, asks:

- **Carets** of another device go when its presence is forgotten: 5 s after it last came, or at once when every
  connection it came on has closed (D3162).
- **Held words and previews** of another device stay while its claim holds, also when the connection they came on
  closes, until the longest session time on the claim's clock (D3065) or after it was first seen here (D3164). They go
  at once when this device is apart: its windows then show the offline branch, where nobody else's claim holds
  (D3061), so the document host shows other devices' held words and previews only while its author is on main.
- **Held words are placed by the claim's preview**, whose `after` and `char_range` are the words held. A claim whose
  preview is not here is not drawn: previews are not stored (D3162), so a device that restarts while another's claim
  holds marks nothing until that claim ends, and the claim still refuses edits there.
- **Presence of other devices** shows only when it is on this device's branch: main, or the same started offline
  branch.

**Notes.** Proposed with Taiga #1061, not yet agreed by the owner. D3162 and D3164 said that a vanished device's held
words stay marked until the longest time; the scenarios of #1099, where neither window shows the other's after both
wrote apart, made the owner change it (the design skeleton's §2.3 and §8). Drawing a held claim without its preview
would need the characters it holds in the order of the text, invisible ones included, which no read gives the
document host yet.
