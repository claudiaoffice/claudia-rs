---
id: D3212
title: "Places are made by an accepted offer, kept on the device, and connect by themselves"
status: undecided
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: sending a document (Taiga #1216)"
supersedes: []
superseded-by: []
---

# D3212 · Places are made by an accepted offer, kept on the device, and connect by themselves

**On the disk.** Two files in the data folder, readable by their owner only:

```toml
# device.toml: this device, for as long as it is one
format = 1
key = "<the private key, 96 hex digits>"
name = "Ana's laptop"          # at first the computer's name

# places.toml: the devices it knows
format = 1
[[places]]
device = "<64 hex digits>"
name = "Ben's laptop"          # what the device calls itself
address = "192.168.1.23"       # as typed, or as it came from; left out when it can't be reached
```

A `device.toml` without a key is refused, never replaced: every place knows the device by it. Offers are never on the disk.

**Being reached.** claudia listens at port 8766 of every IPv4 address of the computer. `listen = false` in the settings file turns
it off, and `--listen` wins over both. The address shown is the one the computer uses to reach the network, without the port when
it is 8766. `--device` is gone.

**An offer belongs to the two devices, not to a connection.** Each new connection between them begins with the offers not
finished, and an answer is given again when its offer comes again. So nothing is lost when a connection breaks, or when both
dialled and one of the two closes.

- Ana's device makes Ben's a place when his "accepted" comes; his makes hers one when it is told which document it is. If she takes
  the offer back at the same moment, neither has a place.
- After ten seconds without a connection, an offer that is not finished ends on both sides.
- If Ben accepted and the break came before his device was told the document, he is asked again. If he then declines, Ana's
  device forgets the place that the first answer made.
- A stranger is made one offer at a time; a second document to the same address waits for the answer to the first.

**Connecting.** Both sides dial each place. Of two place connections, the one dialled by the device with the smaller id stays, or
the newer when the same end dialled both. While a place is connected, each document both have gets a connection of its own, also
dialled by both. The device that answers has to be the place that was dialled.

**A first replica** starts only when an offered document is named. A window that asks for a document not here is refused at once,
and waits up to ten seconds only while that document is being fetched.

**Notes.** Carries out the architecture note `doc/notes/e18-14-architecture.md` and D3202. Supersedes in part: D3160 (the
listener's default address, and dialling addresses from the command line), D3085 (the settings file gets `listen`), D3190 and
D3191 (a window's hello no longer fetches a document). *IPv4 only:* an IPv6 address is often reachable from the whole
internet, and until E18.9 no device proves who it is. An IPv6 address can still be typed, for a claudia started with
`--listen [::]:8766`; when nobody answers there, Send Document… says that claudia uses IPv4 addresses. *Ben's side makes the place last,* as anybody could name a document, but only an offer he accepted counts.
*Rejected:* offers kept with their connection, which lose an answer when the connection that brought it is the one of two that
closes; a stored address that follows whoever says a place's id, which one message could turn to another computer. Second opinion:
Fable, whose points on lost answers, one-sided places and ends that disagree are folded in. A test plays 400 random orders of
breaks, answers and double connections. Proposed, not yet agreed by the owner.
