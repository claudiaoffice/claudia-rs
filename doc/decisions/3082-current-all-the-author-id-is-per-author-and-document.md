---
id: D3082
title: "The author id is drawn once per author and document, and kept beside the document's store"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: the claudia program (#1041), from the talk on the first P2P cut's architecture (#1078)"
supersedes: []
superseded-by: []
---

# D3082 · The author id is drawn once per author and document, and kept beside the document's store

The program draws an author's id (`AuthorId`) at random the first time the author opens a document, and keeps it
beside the document's store, so that the author stays the same at every opening, while the opening id changes (D3074).
Another document gets another author id, so a person cannot be followed from one document to the next. The kernel
takes the id in and draws none.

In the first P2P cut a device has one author, so a document's folder keeps one author id (`DocumentFolder`, D3086).
The author's name comes from the settings or the command line (D3085), travels in presence, and stays out of the logs
(coding standards §6).

**Notes.** Claudia's privacy model wants nothing that follows a person across documents; a stable identity across them
comes only when a person chooses to sign with their own key (an option of M9). One person on two devices, or one whose
store was copied to another device, shows as two authors unless they sign: a folder without an author id gets a new
one, so Ben never writes as Ann. Later a person chooses a user name per replica, shown in its history (Taiga #1081).
D3074 covers the opening id. The architecture note `doc/notes/p2p-cut-architecture.md`, "Ids". Decided by the owner
on 2026-12-17 (Taiga #1078, #1041).

Superseded in part, 2026-12-23, by D3098: the author's name in a document is the one typed as it was created here; the
settings and the command line give it only where there is none. What stands: everything else.
