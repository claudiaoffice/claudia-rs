# E18.9 · Epochs in the list of people

Step 3, track A of `doc/notes/e18-9-architecture.md`: which epochs a document has, who has their keys, and with which one a device
writes. The decision is D3264. Nothing makes such records yet, so nothing changes for a person.

| Item | Where in `crates/claudia-core/src/people` | What it is |
| --- | --- | --- |
| `PeopleChange::EpochBegun`, `EpochShared` | `../people.rs` | The two records |
| `Epochs` | `epochs.rs` | All epochs, worked out from the records; apart from `People`, as it takes longer |
| `Epochs::for_writing` | `epochs.rs` | Use, share or begin |
| `Epochs::to_give` | `epochs.rs` | Whether to give keys to somebody who lacks them, also when there is an epoch to write with (D3276) |
| `KeyHolders`, `EpochAccess` | `epochs.rs` | Who has which keys |

## What #1226 (the file) has to do

- *Entries and their record go into the file together.* Keys sealed for somebody without `EpochShared` would be keys nobody knows of.
- *Only epochs that were checked count as `held`:* the keys fit `key_hashes`, and open those of the epochs they follow.
- *A new user's own entry needs no record.* Whoever came in seals the keys their code opened for their own new keys: that gives nobody more
  than they had. The code's entry goes with the epoch that begins at the confirmation.
- *Reading the first time:* the record of an epoch is sealed with the keys of those it follows, but holds the hashes its own keys are checked
  by. A new user has only the newest keys, so they open the older ones with them first, and check after.
- *Nobody asks for keys* (D3276): the device calls `Epochs::to_give` after every change of the people, until it says nothing more.
- *Waiting a random time* before sharing or beginning (D3260) is the device's.
- *When it may write nothing* (`None`), nobody can type, and the window says why (D3276).

## What comes with later steps

- *The recovery key, a changed password, roles and removing somebody* need records of their own. They only have to change who counts
  (`Counting::by`); the rest follows.
- *The cut-off* (D3197) names the last people record that counts of who is removed. An epoch they began before goes on being known, so
  that what others wrote with it can be read.

## Threat note

- *An editor with a changed claudia* can give keys to anybody, or begin epochs that shut somebody out: the price accepted in D3260. They can
  also begin epochs without end. Nobody uses one whose keys they lack, but each record takes room; see `doc/open-points.md`.
- *Somebody who is out* has no hand in the epochs begun since. A property test and three examples show it.

## Measured

`cargo run --release -p claudia-core --example epochs`, on 2026-12-28 on a development machine under very heavy load, so rather too slow (the best of three):

| Users | Records | Epochs | The list of people | The epochs |
| --- | --- | --- | --- | --- |
| 10 | 52 | 11 | 0.4 ms | 3 ms |
| 30 | 152 | 31 | 0.9 ms | 27 ms |
| 100 | 502 | 101 | 2.8 ms | 258 ms |

It is needed once after each change of the people, when somebody writes. Who came in is now worked out in one pass over the records;
before, there was one for each invitation.

## Assumptions

- Everybody has the same keys only once: two users who claim the same are told apart by their other key.
- Only the first owner is an owner, as everywhere in version 1 (D3197).
