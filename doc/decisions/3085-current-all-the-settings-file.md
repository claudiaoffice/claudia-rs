---
id: D3085
title: "The settings file holds the lock times, the radius and the author's name"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: the claudia program (#1041), from the talk on the first P2P cut's architecture (#1078)"
supersedes: []
superseded-by: []
---

# D3085 · The settings file holds the lock times, the radius and the author's name

`<data>/settings.toml` holds the lock times idle, longest and pause in whole seconds (D3028, D3069), the radius of a
lock in words on each side of the cursor (D3028), and the author's name. It is written with the defaults when it is
missing: 5, 120 and 2 seconds, a radius of 5 and no name. A value left out takes its default, and the file is left as
it is.

```toml
format = 1
author_name = ""

[locks]
idle = 5
longest = 120
pause = 2
radius = 5
```

The file names its format; a newer one is refused and left as it is (coding standards §4). A setting the program does
not know is refused, and so are times that cannot work: none of them zero, and idle no longer than longest. A name
given on the command line wins over the file's for that run and is not written to it. The name is never logged.

**Notes.** The end-to-end tests need short times. The architecture note lists idle, longest and radius; the pause
joins them because D3069 makes it the host's to set too. The radius is kept but read by nothing yet (the text model,
Taiga #1051). Its default, 5, is a first guess, as the times are. An empty name means none given; what presence shows
then is the web client's, in its translated words. The architecture note `doc/notes/p2p-cut-architecture.md`,
"The data folder". Agreed with the owner on 2026-12-17 (Taiga #1078); the file's form is Taiga #1041's, second opinion
Fable.

Superseded in part, 2026-12-23, by D3118: the default idle time is 2 seconds, not 5. What stands: everything else. The
author's name is now the fallback for a document that has none of its own (D3098).

Extended, 2026-12-23, by D3222: `working_folder`, empty unless the person names a folder, says where the documents are.

Proposed to be extended, 2026-12-27, by D3212, not yet agreed: `listen`, true unless the person turns it off, says whether other
devices reach this one. The section `[listener_for_devices]` is D3186's.
