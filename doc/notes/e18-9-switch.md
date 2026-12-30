# E18.9, step 4, part 4: real keys and the cover

Dec 30, 2026 · detailed plan of the design agreed in `e18-9-sealed-file.md` · not built yet

After this part the keys of a document are secret. Whoever finds its file reads its cover and nothing else. Parts 2, 3 and 4 are then merged together.

## Who has which keys, and where they are

`SlotHolder` gets the user's `OwnKeys` (the secret of their slot and the pairs they receive with). From them and the people part of the file, `ReadPeople::of` gives the keys of the
epochs and the people records. This replaces every place that reads people records without a key: signing in, "is this user out", "what became of this code".

| | Holds | Until |
| --- | --- | --- |
| `SignIns` | The `SlotHolder` of each document unlocked in this run | The program stops, or #1227 locks it |
| `SignedIn` in the document host | The `Keyring`: the keys of each epoch, which one to write with, and which one the opening's record names | The document is locked |
| `DocumentSeals` | The same `Keyring`, shared, as `Openers` is | As above |

As the keyring is shared, the replica needs nothing new when an epoch begins. An entry whose epoch's keys are lacking is `Opened::Waits`, which waits for its opening. When keys come, `Replica::openings_judged` is asked again
for every opening that has something waiting.

## The people part

- **Kept, sent and dropped by the hash of its bytes.** The id in the clear is only read. So `SealedPeopleRecord.id` becomes `hash`, and *people have* names hashes.
- **Three new lines:** `epoch-keys` (with its hash), `cover`, and `drop` for openings and people records. `drop-key-slots` also says a code's locator and why it went.
- **Order:** in a message and in catch-up, lines with keys go before records, and records before key slots. Written in the same order.
- **`Invited` and `Accepted` name their line.** Otherwise junk could crowd the lines with a code's or a newcomer's own entry out of the 256 kept unnamed. This changes the bytes of both records, so their version becomes 3.
- **A record is sealed** for every epoch here that no other follows; one that begins an epoch, for those it follows; what a document is founded with, for the first epoch without a name.

## What is written when

| | In this order |
| --- | --- |
| Creating | Lines of keys with the founder's own entry; `Founded`, `KeySlotMade`, `EpochBegun`, `CoverSet`; key slots; the cover line; the opening record; the creating step |
| Inviting | The slot; a line with the code's own entry; `Invited`; a line for the invitation's keys; `EpochShared` |
| Coming in | The slot, which also holds the invitation's pair; a line with the own entry; `Accepted` |
| Confirming or voiding | `Confirmed` or `Voided`; then a new epoch: its line; `EpochBegun` |

The creating step no longer holds the title.

## Which epoch, and giving keys

- **Before each step, claim, presence or preview** the document host asks `Epochs::for_writing`. *Share* or *begin* is done at once, in the same call. It is worked out anew only when the people or the keys changed.
- **`None`** means they can't type for now. An edit is refused with a reason of its own. Its words for the window are the owner's to agree.
- **Keys given unasked:** after each change of the people or keys, `Epochs::to_give` is asked until it says nothing. If the change was made here, at once. If it came from another device, after a random time of 1 to 10 seconds,
  so that not all devices do it, and so that a line that comes just after its record is here by then. Nobody signed in gives nothing.
- **The access key** of an epoch is drawn, sealed and hashed, but not used yet. Naming devices and using it is part 5. Until then a line has no devices.

## The cover

- The line in the clear is written from `People::cover` as somebody signs in, and whenever it changes while the document is unlocked. Only if it differs.
- *Last changed* is when this device last kept a step. It is in memory and goes into the line as the document closes or is locked.
- **The list no longer reads a locked document.** It takes the cover line. `Sealing::to_read` and taking everybody at their word go away, and with them the time it took. The debug fingerprint of a locked document goes too.
- A first copy has no line yet. It takes the title from the offer, so `fetch` gets it. One fetched without an offer has no title until somebody signs in.
- An app this version doesn't know is kept as its number (D3277).

## What a locked device takes

An opening record only if the people record it names as its epoch is here. If one is passed over for that, every connection caught up is asked anew once a people record comes. All else is as in part 3.

**Dropped for good**, only while somebody is signed in, and only when every record back to the first is here: what D3275 and the design say. Openings and records dropped are named to other devices in *people have*. An acceptance that a confirmation names is
always kept. Of the lines no record names, 256 are kept; of the epochs one signer began, 256 that nobody uses.

## Beside the file, and between devices

- **Unfinished typing** is sealed with a key made from the slot's secret, through `Seals`. A saved session of format 3 is passed over like any damaged one.
- **Names of others** go from `place-<user>.toml`. They are looked up by the id.
- **Presence and previews** are sealed and signed. The name and author in a presence go: the opening record says who it is. An opening that has written nothing sends its record along; others keep it in memory, not in the file, at most 256.
  A locked device checks the signature and passes them on.
- **No acknowledgements.** The message, the kind, and what keeps them go. Pruning brings them back.
- What a step says of the people records its author knew is written as they change. It is judged only with #1231, but older documents would lack it then.

## Order of work

1. *Bytes and lines:* `claudia-encrypt` (slot with the invitation's pair, unused slots from the people key), the kernel's store, the file's lines.
2. *Real keys:* founding, signing in, the keyring, sealing with the epoch in use. `known_to_everybody` goes.
3. *Inviting, coming in, confirming, giving keys.*
4. *The cover,* the list, first copies, the title.
5. *Presence, previews, unfinished typing,* names, acknowledgements.
6. *What is dropped,* and what a locked device takes.

Each ends with all tests green.

## How it is checked

- **The placeholder is gone:** nothing makes keys from a document's id. A test opens a file with everything in it but no password, and gets the cover only.
- **Nothing in the clear:** known words and names are typed, claudia is killed, and every byte below its data folder and working folder is searched, also in base64. The same over a recorded connection.
- **Order** (property): keys, records, openings and steps come in any order over three devices, with restarts and locking. In the end everybody who counts reads the same.
- **Who may read:** after each invitation and confirmation, each set of keys opens exactly what D3193 says.
- **Crashes** after every line of creating, inviting, coming in, confirming and beginning an epoch.
- **Dishonest devices:** a false line for a code, 100,000 unnamed lines, an opening of an epoch nobody began, a cover from somebody who may only look, a presence of another opening.
- **Time:** signing in and the list, with 10,000 steps, before and after.

## Not in this part

Access keys and devices (part 5), "Lock" in the menu (#1227), recovery keys (#1228), only the current text for who may only look (#1230), removing somebody (#1231).
