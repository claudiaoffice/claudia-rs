---
id: D3213
title: "What strangers can do to a device that is reached on the network is limited"
status: undecided
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: sending a document (Taiga #1216)"
supersedes: []
superseded-by: []
---

# D3213 · What strangers can do to a device that is reached on the network is limited

- **In their hello.** At most 8 connections, as before (D3186). One more is taken, and the one that is longest in its hello is
  closed "limit" in its place. A device says its hello within moments, so whoever is still there never meant to.
- **Open.** At most 512 connections, no longer 64, as each document that two devices both have has a connection of its own. One
  more is refused, as before.
- **A stranger** counts as in its hello until it offers something, for five seconds at most, and is then closed "no place". It may
  have one question open, and a new one takes the place of its last; at most 8 strangers may at once, and 2 from one address. Its frames have 4 KiB at most until it is a
  place. A
  place may have 16 questions open. Whoever is refused is told so: "Ben's laptop can't be asked right now".
- **Documents** are only for places. A stranger that asks for one is told "not here", whether it is here or not, and one that
  sends tags is closed "no place".
- **The log** says refusals once a minute, with their number, and nothing else a stranger can cause at a level that is written.
- **The names** a stranger sends are shown on one line, 200 characters at most, without the invisible characters that turn the
  direction of the text around them.

**Notes.** Supersedes D3186 in part: what is done with a connection too many in its hello, the default of `open`, and the logging.
Its two costs, accepted while only this computer could reach the listener, are gone with that. Closes Taiga #1131's open point, and
#1130's: `cargo fuzz run frames` reads random bytes as what another device sends, a minute in CI. With 64 open connections, two
devices with 70 common documents would refuse each other for good. *What stays possible until E18.9:* somebody on the network with
four addresses can fill the eight questions, until Ben answers them; and whoever knows a place's id can pass for it. Second opinion:
Fable. Proposed, not yet agreed by the owner.
