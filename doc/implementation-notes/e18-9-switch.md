# E18.9 · Real keys and the cover

Part 4 of step 4 (plan and what was built: `doc/notes/e18-9-switch.md`). The decisions are D3360 and D3361, on top of D3264 and D3274 to D3279. It is merged together with parts 2 and 3. After it, whoever finds a document's file reads its cover and nothing else.

| What | Where |
| --- | --- |
| Which keys a user has, read from the people part (`PeoplePart`), more as more comes | `crates/claudia-server/src/sealed/document_keys.rs` |
| Which epoch is written with, and what is still to be given (`EpochsNow`) | `sealed/giving.rs`; the rules are in `crates/claudia-core/src/people/epochs.rs` |
| The keys that the replica and the document host share (`Keyring`), and who opened what (`Openers`) | `sealed/seals.rs` |
| Giving keys, unasked, and asking for lines that are missing | `host/document_host/epochs.rs` |
| The line everybody can read | `host/document_host/cover.rs` |
| Presence and previews, sealed and signed | `sealed/places.rs`, `host/document_host/{sealed_places,peer_places}.rs` |
| What a device takes that it can't judge, and what is dropped for good | `host/document_host/openings.rs`, `Keeper::drop_for_good` |

## What to know before changing it

- **A record that gives keys must open for who gets them** (D3360). By the records they have the keys then, so nobody gives them again. The property `who_counts_reads_everything_that_was_done_apart` lets two devices act apart; keep it when the rules change.
- **Everything said of a line with keys is tried,** never only the first: anybody with an old people key can say something false about it.
- **The line of the cover is a hint.** Anybody can change it in the file. What counts is the owner's record, so nothing is refused by the line.
- **The record that goes along with a presence is another kind** than the one in the file. Were they alike, a stranger could plant it, and that device would never take what the opening writes.
- **What can't be told yet waits; only what is final is dropped.** Before a new reason to drop something, ask what could still come: a people record, keys, somebody's acceptance.
- **Where nobody is signed in, a device passes junk on without knowing.** So a limit for each device may refuse only what is certainly junk, or it hits honest things that come through a relay.
- **Dropping steps moves the numbers of those after them.** Whatever counts steps by number has to follow: meetings still to be judged, a catch-up that goes on.
- **Tests with `sealing: None`** keep everything in the clear, and presence says itself who it is of. What is about keys needs a sealed document (`sealed_document`, `connections/tests/openings.rs`).

## Threat note

- *Somebody with the file* reads the cover, how many people records and openings there are, how long each step is, and when this device last kept something. `tests/secret.rs` looks for known words and names in the whole file, and below the data folder while Ana types.
- *Somebody who can connect but has no key* can bring lines, records, openings and presence, up to a limit each. They learn that somebody is there, and how long a preview is.
- *Somebody who is out* keeps what they could read before. What is written after an owner's or editor's device knows of it is sealed with keys they never get. Until then their old keys open what is written.
- *A user with a changed claudia* can name lines that don't exist: devices ask each other for them, one round at a time. They can still split a document with two steps under one id (`doc/open-points.md`).

## The reviews

Fable read the plan and each of the steps 3 to 6. The gravest it found, each shown by a test before it was fixed: the record that gave Ben keys was sealed with these same keys; a false word about a line kept somebody from their keys for good; a presence's record could be planted as the opening's.

## Mutation tests

Run on all that part 4 changes, before main was merged: 974 faults, of which 213 don't compile. 49 went unnoticed in the kernel and the file, and all are noticed now. In the server 26 went unnoticed with all its tests; 14 are noticed now, each tried by hand. The other 12 are left:

- **`reads_the_document_for`** (4): only whether signing in is done on a thread of its own. The answer is the same.
- **The numbers of limits** (5) in `peer_bodies.rs`, `people.rs` and `openings.rs`, and whether 256 or 257 epochs are waited for (1): the tests are about what happens at a limit, not how high it is.
- **`forget_lines`, the lines as they were read** (1): they are read again with the next news.
- **`read_place`, which record is known already** (1): an opening's id is made from its key, so another record of it is checked with the same key.

What main brought with the merge, a view's format 3 and the page set by a command, was not run again. A command waits for new keys as typing does (`commands.rs`), tested in `came_in/tests.rs`.
