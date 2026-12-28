---
id: D3226
title: "A file that comes from elsewhere counts as having met another device"
status: current
applies-to: all
date: 2026-12-23
round: "E18.13 A document is a single file on a device (Taiga #1205, #1210)"
supersedes: []
superseded-by: []
---

# D3226 · A file that comes from elsewhere counts as having met another device

A document whose folder keeps no file name (`file.toml`, D3220) came from another device or a backup. As it is first opened here,
`has_met` is set in its author's place (D3181, D3183), before the file's name is kept, so that a crash in between is made good.

claudia cannot know whether somebody goes on writing in the original. So with no other device connected, the author types on their
own offline branch and sees the bar "Not connected"; when the devices meet and both have written, nothing is mixed unasked
(D3180).

**Notes.** Amends D3181, which counted only a connection caught up here, or a first replica. *Rejected:* writing on main until the
first meeting, which would mix both authors' words when the devices meet. A document made here and moved to another data folder
of the same person counts as from elsewhere too: that folder knows nothing of it. Agreed by the owner with
`doc/notes/e18-13-architecture.md` on 2026-12-23.

Amended by D3218 (Taiga #1246, 2026-12-28; undecided until the owner has read it): a document whose last place was removed counts as one that met nobody, so its
author writes on main, not on a branch.
