---
id: D3118
title: "A lock session ends after 2 seconds without typing"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2: starting claudia and creating a text"
supersedes: []
superseded-by: []
---

# D3118 · A lock session ends after 2 seconds without typing

The default idle time of a lock session is 2 seconds, no longer 5. The longest time stays 120 seconds and the pause 2.

**Notes.** Agreed with the owner on 2026-12-23: a session's result is one line of the history, and 5 seconds is long
to wait for it. In exchange there are more and shorter steps, and others can type in the same words sooner. Times are
whole seconds, so it takes 2 to 3 in practice. A settings file that already exists keeps its value. Supersedes D3085 and D3069 in
part.
