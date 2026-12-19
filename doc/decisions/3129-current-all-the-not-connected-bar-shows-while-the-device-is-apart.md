---
id: D3129
title: "The \"Not connected\" bar shows while the device is apart, which protocol 4 says apart from connected"
status: current
applies-to: all
date: 2026-12-19
round: "E18.3 composes: text, text methods and events (#1053)"
supersedes: []
superseded-by: []
---

# D3129 · The "Not connected" bar shows while the device is apart, which protocol 4 says apart from connected

Protocol 4's welcome and its event `connected` carry two booleans:

- `connected`: one of the document's connections has caught up (D3164), for the connection indicator;
- `apart`: the device counts itself apart, after a second without a caught-up connection on a document that met
  another device before (the design skeleton's Q1, the owner, 2026-12-18). The "Not connected to other devices" bar
  shows while it is true.

They are never both true, and the event carries both, so that no window sees them so between two events. A device
that never met another device for the document is neither connected nor apart, and shows no bar.

**Notes.** *Why.* There are three states: connected; not connected and not apart (a lone device, or within the second
of grace); apart. One boolean cannot drive both the bar of Q1 (d), which a lone device must not show, and the
indicator of D3164. *Rejected:* (b) `connected` meaning "not apart", true on a lone device, against D3164's words and
D3113's; (c) `apart` alone, dropping what D3164 promises the connection indicator. *Amends:* proposed amendment,
2026-12-19 (Taiga #1053), not yet agreed by the owner, of D3164's sentence that the bar goes once a connection has caught
up: the bar follows `apart`, which ends at the other's `caught up` on the first connection to catch up (§2.6 of the
skeleton), so its timing is unchanged. Second opinion (Fable): chose this over (b) and (c), and asked that the event
carry both fields. Asked by #1048. Taiga #1053.

Agreed with the owner on 2026-12-19 (Taiga #1053).
