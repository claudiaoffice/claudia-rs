# E18.14 · Places on the front page

Taiga #1217, the second half of track B in `doc/notes/e18-14-architecture.md`, after `e18-14-sending.md`. The decision is D3215, agreed
with the owner on 2026-12-27. The mock is `doc/notes/mockups/e18-14/5-places.png`.

| Item | Where | What it is |
| --- | --- | --- |
| What the person does | `crates/claudia-server/src/places/managing.rs` | Renaming, changing the address, Connect, removing; and what the diallers find |
| `KnownPlace` | `places/known.rs` | The person's own name and the common documents; what others tell is written at most once a second |
| `Reached`, `CurrentLink::told` | `places/links.rs` | Why this device dialled, and whether the other end showed that it knows this one |
| `Wanted::Check` | `connection/dialling.rs` | Dials an address before it is kept |
| `Documents::stop_fetching` | `documents/first_replica.rs` | Ends the wait for a document that no longer comes |
| Routes | `web/device.rs` | `/api/device/places`, `/api/device/name` |
| `OtherPlaces`, `PlaceDialog`, `DeviceNameDialog` | `web/app/components/start` | Mock 5, boards A to H, and the pencil under "This place" |

## Why it is so

- *Everything between two devices ends when a place is removed.* An offer that was accepted and not finished is made again on the next
  connection, and its answer makes a place. So removing ends the offers too, not only the connection.
- *The state decides, not the page.* A new address is kept or refused where the other device says who it is. A page that no longer
  waits, a newer address, or a place removed meanwhile, ends the looking, and what is found late changes nothing.
- *Outcomes belong to the address dialled.* An attempt can end after the address was changed; what it found says nothing of the new one.

## Threat note

- *What a different device learns* that has the address of a place: this device's name, id and port, every 30 seconds as long as it answers
  there. The page therefore says "No document is sent to it", where the mock says "Nothing".
- *Somebody who passes for a place* (they need its id, which any stranger is told) is shown as "online", is told this device's new name, and
  can say which documents are common, though only of those whose id they know. As in D3213; E18.9 ends it.
- *Removing a place* takes nothing back that is on the other device. Changes can still come through a third place both know.
- *`places.toml`* now says which documents are common, by their ids, without names. It can be read by its owner only.
- *The disk:* a place that tells a new name or new documents without end causes one write a second.
- *In the log:* nothing new, no names, addresses or ids.

## Assumptions

- "Mine" stays on the page while another place is shown, as the mock leaves it out only for brevity.
- The list shows the common documents that are on this device; one that was deleted here is not listed, though the place may still have it.
- A place without an address connects by itself: it has no Connect button until the pencil gives it one.
- An address where something answers that doesn't say who it is counts like one where nobody answers: it is kept.
- After a removal, what Ben writes stays on his own branch, as whenever the other device is away (D3120). Ana, who removed the last
  place that has the document, writes on on main (D3218, Taiga #1246, below).

## Not as in the mock, and why

- *H:* "No document is sent to it" for "Nothing is sent to it" (threat note).
- *C, E:* "the other person" and "this device" for Ben and "your laptop", as claudia knows neither who has the device nor what it is.
- *E:* "no longer pass directly between the two", as a third place can pass them on.
- *C:* "Without one, the place is called as it calls itself" is added.
- *F:* the pencil stays while claudia is connecting, so that the row doesn't jump.
- *Added, without a mock:* the window that renames this device; "You have no document in common yet."; a notice when a document was sent to a
  place and a different device answered; what is said when the new address is this device's own, or is none.

## After the last place (Taiga #1246)

| Item | Where | What it is |
| --- | --- | --- |
| `no_place_left` | `host/document_host/no_place_left.rs` | What the document host does: keeps it in `met.toml`, lets go of others' claims, goes back to main |
| `alone` | `program/met.rs` | That the last place was removed, until the document meets another device again |
| `keep_who_also_wrote` | `host/document_host/first_meeting.rs` | Judges who else wrote as their steps come, as for a copied file (Taiga issue 1247) |
| `without_place` | `places/known.rs`, `places/managing.rs` | The documents whose last place was removed, kept with the removal in one write |
| `tell_without_place` | `connection/dialling.rs` | Tells the document hosts, again until each has kept it |

- *A state, not a step done once.* Each user of the device has a branch of their own, and may sign in long after the removal. Whether the
  device is alone is therefore looked at whenever somebody signs in or is confirmed.
- *Not while a connection is attached:* the removed place's connection may still say that it caught up, and the document would count as
  met again. The document host says so and is asked again.
- *Two notes.* `also_wrote` in `met.toml` is work that stays on a branch, `came_together` work that is on main. Both can be left to tell.
- *A note that named main before* is brought up to date when both texts come together there, as after a file was put back from a backup.
- *`any_in_first_meeting` is only a shortcut:* without it, each delivery would look through all steps to find the kept branches, and find
  nothing. Its mutant is excluded.
- *A have can be too old.* Typing that a crash left is in no step until its author signs in, so a device that meets another before that can't
  say that somebody wrote here. `typed_unseen` remembers it, for the note.
- *On a branch kept from before*, nothing written on main ever follows the author's steps. So those count only if the other end lacks them:
  else she would be told of whatever is written on main, though she wrote nothing.
- *Which steps made here count* differs from a device that is apart (D3207, Taiga issue 1248): there only those on main do, as the offline
  branch is judged on its own. Here nobody may have signed in since the place was removed, so those on a branch count too.
- *In the log:* nothing new. On the disk, `places.toml` names the documents by their ids, until their document hosts were told.

## BITV

- Everything works by keyboard. The buttons say which place they are for. The place shown is marked with `aria-current`.
- The state is said in words, not by colour alone. How a Connect went, and that a different device answers, is said by a screen reader.
- The focus is never left on what is gone: after Connect it moves to the place, after removing to "This place".
- Removing asks first, and the focus is on "Cancel".
- In dark mode the front page's side is as it was (Taiga #1241). Not tried with a screen reader.
