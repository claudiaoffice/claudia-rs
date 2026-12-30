---
id: D3305
title: "The windows of the three apps share the modules of their session, and each has a thin session of its own"
status: current
applies-to: all
date: 2026-12-30
round: "E18.15 Text, tables and slides on one device (Taiga #1253)"
supersedes: []
superseded-by: []
---

# D3305 · The windows of the three apps share the modules of their session, and each has a thin session of its own

1. What every document window does is in one shared base, `DeviceDocumentSession`: the connection, people, sharing, history
   and files. It is today's `DeviceComposesSession` without the text.
2. Each shared part is a module of its own (D3117): text, later styles (E18.4) and objects (E18.5). A window takes those it
   needs.
3. Each app has a thin session on top. It picks the modules and works out what its view draws (D3089).
4. Each module says which menu actions it does (D3108). The menus go on following the context.
5. Creates and computes first get a plain window: the frame, the menus of their app, and an empty page that says that slides
   or tables are not in this build yet. Their views come with E18.6 and E18.7.

**Notes.**

*Why.* `DeviceComposesSession` joins what every window needs with what only a text needs, so a window of slides cannot take the
first without the second.

*Rejected.* (a) One session for all three windows: the views need different things under one name, such as the selection, a
place in the text for composes and a list of objects for slides. (b) Leaving composes as it is and sharing between creates and
computes only: the connection, people and history would exist twice.

*Follows.* The composes window changes in nothing a person sees, and its tests still pass. Built with Taiga #1255. Extends
D3117, whose modules stay.

Agreed by the owner on 2026-12-30.
