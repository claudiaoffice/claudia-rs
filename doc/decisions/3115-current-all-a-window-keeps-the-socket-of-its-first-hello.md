---
id: D3115
title: "A window keeps the socket of its first hello, and connects again to the document its welcome named"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the web's session layer on protocol 4 (#1048)"
supersedes: []
superseded-by: []
---

# D3115 · A window keeps the socket of its first hello, and connects again to the document its welcome named

The Open dialog says `hello` on protocol 4 to the window's device. The socket that was welcomed stays the window's,
so that the device sees one window attach, not one that attaches, detaches and attaches again. When the window
connects again (D3116), it goes to the document the welcome named, never with `create`: a hello with `create: true`
ignores the address's id and makes a new document (#1042), so the id typed would not be found. A refusal, or a close
before the welcome, ends the opening and is shown in the dialog.

**Notes.** The protocol 3 sessions probed with one socket, closed it and connected again; on protocol 4 that is an
attach, a detach and an attach, which every other window hears. The first draft said hello on protocol 4 first and
fell back to protocol 3 on close 4426; the owner said on 2026-12-19 that protocol 3 is no longer relevant in this
repository, so nothing falls back, and 4426 is a final close like any other. *Rejected:* (b) creating by a method
after a hello to an empty document: protocol 4's hello has `create` already. Second opinion (Fable): asked that the
welcomed socket be kept and that connecting again never asks anew. Taiga #1048.

Agreed by the owner on 2026-12-19, as written (decisions review).
