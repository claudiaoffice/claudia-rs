---
id: D3215
title: "What a person does with a place, and how a different device at its address is told apart"
status: undecided
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: places on the front page (Taiga #1217)"
supersedes: []
superseded-by: []
---

# D3215 · What a person does with a place, and how a different device at its address is told apart

**On the disk.** An entry of `places.toml` (D3212) may have two more lines:

```toml
called = "Ben at home"              # this person's own name for it; without one, the name the device gives itself
documents = ["44f10f638506f0fc-1"]  # what both had when it last told, so that the page says so while it is away
```

What another device tells, its name and its documents, is written at most once a second.

**Online** is a place whose connection showed that it knows this device too: it sent its tags. A device that removed this one
answers, but sends none, and so never counts as online.

**What the person does**

| Does | What happens |
| --- | --- |
| Rename a place | On this device only; nobody is told |
| Rename this device | `device.toml` keeps its key; places that are connected are told at once, the others when they connect |
| Connect | The place is dialled now; within a few seconds it is "online" or "not reached", and claudia goes on trying by itself |
| Change the address | The new one is dialled first. If the place answers, or nobody, it is kept. If another device answers, or this one, it is not, and the person is told which. Cancel, or another address given meanwhile, ends the looking |
| Remove | The place is forgotten. Its connections end, for documents too, and so does every offer between the two, in both directions. The documents stay. A new document that is accepted makes it a place again |

**A different device answers** at a place's address: the page says which, by the name it gives itself. It is told this device's name,
id and port, as the one that dials speaks first, and nothing further: no document, no offer, no tag. A document that was sent to the
place ends as "a different device answers". This goes once nobody or the place itself answers there, or the address changes. A place
that is connected from elsewhere is dialled for its documents where it is, not at the address kept.

**The other person is not told** that they were removed. Their page says "not online", as for a computer that is switched off.

| Route | Answers |
| --- | --- |
| `POST /api/device/name` `{"name"}` | 204; 422 `no_name` |
| `POST /api/device/places/{id}` `{"name", "address"}`, `null` for what stays | 204; 409 `other_device` with its name in `device`, or `own_device`, or `overtaken`; 422 `no_address`; 404 `no_place` |
| `POST /api/device/places/{id}/connect`, `/remove` | 204; 404 `no_place`; 409 `no_address` for a place that can't be dialled |

`/api/device/events` (D3214) tells of each place its `state` (`online`, `offline`, `connecting`, `not_reached`, `other_device`) in
place of `online`, `other`, and `documents`.

**Notes.** An id is only a claim until E18.9: this keeps a mistyped or reassigned address from swapping one device for another, not
somebody who passes for the place. *A place that knows this device while this one doesn't* (claudia stopped between the accept and the
document's name) looks like one that removed it, and is shown the same. Saying "it doesn't know this device" would tell every
person who was removed. *Rejected:* keeping a new address without looking who is there; following a place to whatever address it
connects from, which one message could turn elsewhere (D3212). Second opinion: Fable, whose points on offers that would bring a removed
place back, checks that end late, places that flicker online, and names told without end are folded in. A test plays 400 random orders of
events before and after a removal. Proposed, not yet agreed by the owner.
