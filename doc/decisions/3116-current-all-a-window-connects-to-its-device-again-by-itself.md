---
id: D3116
title: "A window connects to its own device again by itself: after 0.25 s, 0.5 s, then every second, each hello given 1 s"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the web's session layer on protocol 4 (#1048)"
supersedes: []
superseded-by: []
---

# D3116 · A window connects to its own device again by itself: after 0.25 s, 0.5 s, then every second, each hello given 1 s

When the window's socket to its device closes without the window asking, the window says it lost its device, refuses
typing, and connects again by itself: after 0.25 s, after 0.5 s, then every second, without end, until the device
welcomes it or refuses for good. An attempt not welcomed within 1 s of its hello is given up (the second starts when the
socket opens: a device that is down fails the socket by itself, and a background tab under load may open it slowly; a
socket not open after 5 s is given up too, for a device that took the connection and hangs), as a device welcomes
windows only after recovering its documents (skeleton §2.7). The waits start again after each welcome. The close codes
that end the window are those D3005 keeps, and 1013: 4400, 4401, 4403, 4404, 4408, 4426, 4513 and 1013; any other close is
followed by connecting again, a window that fell behind (1011) and a stop (1001) among them, and so is a hello refused
with `closed` or `restarted`; any other refusal (`held` among them) ends the window. An attempt given up is abandoned:
its hello is refused at once, whether the device ever finishes closing or not.

**Notes.** *Why.* The owner's scenario "Ana's device is killed" asks that her window connect again by itself once the
device is started again, and that Ben's window show her words within 5 s (`two-devices.feature`); a device starts in
about a second. The waits stand on their own: no random part, as only one window per tab dials its own device, and after
the third a window costs that device one hello a second while it is down. The protocol 3 session waits 1, 2, 4, then 8
s: too slow for 5 s. A window that fell behind its channel (D3081) is closed with 1011, which #1042 agreed, so that it
comes back. Second opinion (Fable): agreed with the waits; asked for the second per attempt, the restart of the count
after a welcome, and protocol 3's final codes unchanged. Taiga #1048.

Amended and agreed by the owner on 2026-12-19 (decisions review): "the close codes that end the window are protocol 3's (D3005)" became "are those D3005 keeps, and 1013", as protocol 3 goes (Taiga #1138); the codes are unchanged.
