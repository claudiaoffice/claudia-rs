---
id: D3095
title: "A document host recovers from crashes as it opens, and opens its document when the saved session is refused"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: crash recovery (#1045)"
supersedes: []
superseded-by: []
---

# D3095 · A document host recovers from crashes as it opens, and opens its document when the saved session is refused

Crash recovery (D3074) is part of opening a document host, not a command anyone calls after it. `DocumentHost::open`
takes the program's settings and the time. It lists its opening and opens the store and the replica, as D3090 says. Its
last act is the core's first command: `Replica::recover` on the openings listed other than its own. That command ends
with the one finishing step (D3094), and `open` returns what it made beside the document host. So no window or
connection can be served, and no lock session begun, before recovery. Beginning one would save it over the saved
session, and the crashed opening's claim would refuse the author's own typing.

What follows from `recover`:

- **`Ok`**: the step and the releases are what this device made. The openings recovered come off the list, after
  they are released (Taiga #1088). When the list cannot be written, they stay on it. The next opening recovers them
  again, which makes nothing twice.
- **The store failed**: the document closes, as after any failed write (D3093). This opening and the crashed ones
  stay on the list, and the next opening goes on from where recovering stopped. Two crashes in a row, the second while
  recovering, are both recovered so.
- **The saved session is refused**: it cannot be unsealed (another format), names what its branch lacks, or its
  result is over a limit. The document opens all the same, and the session stays saved, for a version that reads it.
  The crashed openings stay on the list, and the refusal is logged, without the document's name (coding standards §6).
  Telling the person is Taiga #1102's part.

**Notes.** *Why inside `open`:* the order "recovery before anything else" is the whole of what keeps typing safe after
a crash (the design skeleton §2.7, point 1), and only this form makes it impossible to get wrong. A separate
`recover` command would leave the order to every caller. *Why the settings come with opening:* recovery checks claims
against the longest time, so it must run with the program's lock times; `with_settings` went. *Rejected: a public
`recover` command that the thin task calls first* (above). *Rejected: recovery inside `open` with no time, keeping its
output in the host for the thin task to take:* a hidden clock, and a second output beside D3094's one. *Left open:*
after a refused session, the first lock session begun saves over it, as the store keeps one saved session. Refusing
to begin sessions until the person decides (Fable's verdict) needs a refusal that protocol 4 does not have, so it is
the coordinator's and the owner's to choose (Taiga #1187). Until lock entries travel (Taiga #1060), recovery's
releases reach no other device; its step reaches them by catch-up, as every stored step does. Second opinion (Fable):
recovery inside `open`, and a store failure closes the document with `Ok(host)` rather than open's error path, which
would take the opening off the list "as it made nothing" though recovery may have made a step.

Amended by D3227 (Taiga #1210, 2026-12-23): a saved session that names what its branch lacks, or whose claim is not in the file, is
removed instead of kept.

Amended 2026-12-26 by D3188: once documents are encrypted, recovery runs when the document is unlocked, not as it opens.

Changed in part by D3321 (2026-12-30): unfinished typing that can't be opened is given up and its claim released.
