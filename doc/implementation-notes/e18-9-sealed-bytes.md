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
- *Only 256 lines that no record names (part 4)* may be kept, and few records that name no epoch, as nobody can tell yet whether these are junk.
- *A code needs its own entry (part 4):* `EpochKeysLine::for_oneself` with the code's secret, and with a viewer's keys if it lets in a viewer. The invitation and the
  acceptance are to name these lines, or junk could crowd them out of the 256.
- *A line that comes just after its record (part 4)* makes a device begin an epoch that nobody needed. It should wait a moment first.
- *An access key sealed for a locked device proves nothing of who sealed it (part 5):* somebody removed can seal one of their own. The device checks each against the hash in the record at the next unlock,
  and until then has to give little for it.
- *Reading again:* `ReadPeople::of` starts anew each time. With many records it should go on from where it was; measure first.
- *The order of writing:* the line, then the record that names it.

## Threat note

- *Not our own cryptography,* but the way it is put together is ours: what each signature covers, and what a key is bound to. This wants the second look coding
  standards §7 asks for, before the file is encrypted.
- *Tampering:* a property changes or cuts any byte of a step or claim, and tests every byte of an opening record and a people record. None passes.
- *Without a key:* tests cut epochs out of records, and mix the cut ones among the right ones as they arrive.
- *A dishonest user with keys:* tests play a record sealed twice or by somebody else, one sealed falsely for one of its epochs, false lines, an epoch that doesn't open the one
  before, an opening in somebody else's name, and a step that says a wrong number of dots.
- *What is seen from outside:* sizes, how many dots a step takes, how many entries, epochs and devices there are.
- *In memory:* keys and opened contents are wiped. The `Step` and `PeopleRecord` made of them are not, as today.

## The second program

`vectors/make.py` makes one of each object from the decisions alone, with Python's `cryptography`; it shares no code with claudia, but one author. HPKE and HKDF are
written out in it. `sealed/tests/vectors.rs` opens what it made. It needs running only when a decision changes the bytes.

## Mutation tests

406 deliberate faults in the changed code. Of those the tests first missed, all have a test now: what a log shows of a cover, the limits of a cover and of a device's key,
bytes left over at an end, and keys that several lines give. That last one guards the time it takes to open a document: without it, a junk line for each epoch doubles the work each time.

## The review

Fable read the code against the decisions and found nine points. All that concern this part are fixed; those above marked with a part are for that one. *Accepted:* of a user's devices beyond 32, those with the lowest
ids count, not the newest, as ids don't say which is newer.
