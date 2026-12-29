# E18.9 · The bytes of what is sealed

Part 1 of step 4 (`doc/notes/e18-9-sealed-file.md`): the bytes of everything sealed in a document's file and between its devices, and the
keys of a document as one user has them. The decisions are D3274 to D3277. Nothing uses it yet, so nothing changes for a person.

| Item | Where in `crates/claudia-server/src/sealed` | What it is |
| --- | --- | --- |
| `seal_opening`, `check_opening`, `open_opening` | `opening.rs` | Who opened a replica |
| `seal_step`, `seal_lock`, `check_entry`, `open_step`, `open_lock` | `entry.rs` | Steps, claims and releases, each naming the one before |
| `seal_place`, `check_place`, `open_place` | `places.rs` | Presence and previews |
| `seal_people_record`, `open_people_record` | `people.rs` | A people record, with a key of its own |
| `EpochKeysLine` | `epoch_keys.rs` | The line that gives an epoch's keys |
| `ReadPeople`, `DocumentKeys` | `document_keys.rs` | From one's own keys to all keys and records there are |

The kernel got `Epochs::to_give` (`people/epochs.rs`), and `People::cover` and `People::devices` (`people/cover.rs`).

**Three kinds of functions.** `seal_…` needs keys, `check_…` only the opening's public key, and `open_…` keys again. So a locked device can use
everything named `check_…` and `read_…`. `open_…` checks no signature: whoever calls it has checked before.

## What the next parts have to do

- *Ids of 128 bits (part 2):* until then `kernel_opening` and `DocumentBytes::of` use only the first half. Both go with it, and `vectors/make.py` changes in
  the two places that build a document's and an opening's id.
- *The chains (part 3):* `hash_of` gives what the next entry names, `check_entry` checks one signature. Walking along them is the store's.
- *Who signed an opening (part 3):* `OpenedOpening::is_signed_by` has to be asked with the key of the user the people records name.
- *Only 256 lines that no record names (part 4)* may be kept. `ReadPeople` tries a key pair on every line when nothing opens with the user's own
  secret, which is so only while somebody comes in with a code.
- *Reading again:* `ReadPeople::of` starts anew each time. With many records it should go on from where it was; measure first.
- *The order of writing:* the line, then the record that names it.

## Threat note

- *Not our own cryptography,* but the way it is put together is ours: what each signature covers, and what a key is bound to. This wants the second look coding
  standards §7 asks for, before the file is encrypted.
- *Tampering:* a property changes or cuts any byte of a step or claim, and a test every byte of an opening record. None passes.
- *A dishonest user with keys:* tests play a record sealed twice, one sealed falsely for one of its epochs, false lines, an epoch that doesn't open the one
  before, an opening in somebody else's name, and a step that says a wrong number of dots.
- *What is seen from outside:* sizes, how many dots a step takes, how many entries, epochs and devices there are.
- *In memory:* keys and opened contents are wiped. The `Step` and `PeopleRecord` made of them are not, as today.

## The second program

`vectors/make.py` makes one of each object from the decisions alone, with Python's `cryptography`; it shares no code with claudia, but one author. HPKE and HKDF are
written out in it. `sealed/tests/vectors.rs` opens what it made. It needs running only when a decision changes the bytes.
