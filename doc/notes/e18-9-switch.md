# E18.9, step 4, part 4: real keys and the cover

Dec 30, 2026 · detailed plan of the design agreed in `e18-9-sealed-file.md` · being built

After this part the keys of a document are secret. Whoever finds its file reads its cover and nothing else. Parts 2, 3 and 4 are then merged together.

## Who has which keys, and where they are

`SlotHolder` gets the user's `OwnKeys` (the secret of their slot and the pairs they receive with). From them and the people part of the file, `ReadPeople::of` gives the keys of the
epochs and the people records. This replaces every place that reads people records without a key: signing in, "is this user out", "what became of this code".

| | Holds | Until |
| --- | --- | --- |
| `SignIns` | The `SlotHolder` of each document unlocked in this run | The program stops, or #1227 locks it |
| `SignedIn` in the document host | The `Keyring`: the keys of each epoch, which one to write with, and which one the opening's record names | The document is locked |
| `DocumentSeals` | The same `Keyring`, shared, as `Openers` is | As above |

As the keyring is shared, the replica needs nothing new when an epoch begins. An entry whose epoch's keys are lacking is `Opened::Waits`, which waits for its opening. When keys come, the records of openings not judged yet are judged first, and then `Replica::openings_judged` is
asked again for every opening that has something waiting.

**Keys changed** is an event of its own. `People` stays the same when an editor begins or shares an epoch, or when a line comes. So the people part is read again after each of these, and what follows is done if keys or people changed.
A record that names a line which isn't here makes the device send *people have* anew to every connection caught up: after 3 seconds, and four times more, each after a wait twice as long, as it asks for steps. A line that a record names is always taken, whatever share its sender has used up.

**Who may only look** gets all four keys until #1230, as the design says: there is no view to give them yet. The records already say *people and view*, so that #1230 changes only what is sealed. Their presence is sealed with
the newest epoch they have that nobody can read who is out.

## The people part

- **Kept, sent and dropped by the hash of its bytes.** The id in the clear is only read. So `SealedPeopleRecord.id` becomes `hash`, and *people have* names hashes.
- **Four new lines:** `epoch-keys` (with its hash), `forget` for the oldest of these that no record names, and for what of the people somebody changed in the file, so that it comes again, `cover`, and `drop` for openings and people records. `drop-key-slots` also says a code's locator and why it went.
- **Order:** in a message and in catch-up, lines with keys go before records, and records before key slots. Written in the same order.
- **`Invited` and `Accepted` name their lines** (built), and `Invited` says which epochs they open. So everybody knows what a code reads, and no junk can crowd these lines out. The records' version is 3.
- **Junk:** every device brings at most 1,024 lines, and 4 MiB of them, that no record names, until somebody signs in anew. As somebody signs in, 256 of these are kept, and 4 MiB; the oldest go. Which lines the own secret and the marks were tried on is remembered.
- **A record is sealed** for every epoch here that no other follows; one that begins an epoch, for those it follows; what a document is founded with, for the first epoch without a name. *One that gives keys* also for an epoch that each
  who gets them can read already (`Epochs::sealed_for`, built, D3320).

## What is written when

| | In this order |
| --- | --- |
| Creating | Lines of keys with the founder's own entry; `Founded`, `KeySlotMade`, `EpochBegun`, `CoverSet`; key slots; the cover line; the opening record; the creating step |
| Inviting | The slot; lines with the code's own entries; `Invited`; then what `to_give` says |
| Coming in | The slot, which also holds the invitation's pair; lines with the own entries; `Accepted` |
| Confirming or voiding | `Confirmed` or `Voided`; then what `to_give` says, which is a new epoch |

The creating step no longer holds the title.

## Which epoch, and giving keys

- **Before each step, claim, presence or preview** the document host asks `Epochs::for_writing`. *Share* or *begin* is done at once, in the same call. It is worked out anew only when the people or the keys changed.
- **`None`** means they can't type for now. An edit is refused with a reason of its own, `waits_for_keys`: the window takes back what was typed, and says why beside the caret until the next key. Its words, agreed with the owner on 2026-12-30: "You can’t type yet. Someone who can edit this document has to be online first, so that nobody with an old code can read what you write."
- **Keys given unasked:** after each change of the people or keys, and as somebody signs in, `Epochs::to_give` is asked until it says nothing, at most 8 times. Signing in heals a crash between a record and the keys it calls for. If the change was made here, at once. If it came from another device, after a random time of 1 to 10 seconds,
  so that not all devices do it, and so that a line that comes just after its record is here by then. Nobody signed in gives nothing.
- **The access key** of an epoch is drawn, sealed and hashed, but not used yet. Naming devices and using it is part 5. Until then a line has no devices.

## The cover

- The line in the clear is written from `People::cover` as somebody signs in, and whenever it changes while the document is unlocked. Only if it differs.
- *Last changed* is when this device last kept a step. It goes into the line at most once a minute, and as the document closes or is locked. So a copy of a file claudia works on, and the list after a crash, are right to the minute. Of two copies that say the same time, the one with more steps counts as the newer.
- **The list no longer reads a locked document.** It takes the cover line. `Sealing::to_read` and taking everybody at their word go away, and with them the time it took. The debug fingerprint of a locked document goes too.
- A first copy has no line yet. It takes the title from the offer, so `fetch` gets it, and its file is named by it. One fetched without an offer has neither until somebody signs in; its file then keeps the name it got.
- An app this version doesn't know is kept as its number (D3277).

## What a locked device takes

An opening record only if the people record it names as its epoch is here. If one is passed over for that, its epoch is remembered (at most 256), and every connection caught up is asked anew once a record with that id comes, not at every record.
All else is as in part 3. *An unlocked device* has the same shares for openings it can't judge yet. What an opening took of a share is given back once it is known whose it is. A first copy has no shares.

**Dropped for good** only while somebody is signed in, and only what D3320 says. An opening that is nobody's isn't even kept if it comes while somebody is signed in; one that came before goes as they sign in, with all it made. Nothing of it was ever delivered. What counts steps by their
number (meetings to be judged, a catch-up that goes on) follows. Its bytes stay in the file until the next compaction. A people record that is dropped is passed on to nobody.
Dropped ones are named in *people have*: records among the others, openings in a list of their own, and the other end sends nothing these made. What another device dropped makes nobody drop anything. The list has at most 4,096 entries, and the oldest line of them is forgotten: that
costs one more refusal. Each device may bring 1,024 things, and 4 MiB, that are dropped, until somebody signs in anew: then only what a user of the document signed is taken from it.

**Always kept,** however many records there are, is how a confirmed user came in. If it was passed over before the confirmation named it, it is asked for like a line with keys.

**Also limited:** a connection that brought 64 presences or previews their openings didn't sign is not listened to for these any more. Missing lines with keys are asked for in one round at a time, so that made-up ones don't have devices talk without end.

## Beside the file, and between devices

- **Unfinished typing** is sealed with a key made from the slot's secret, through `Seals`. A saved session of format 3 is passed over like any damaged one.
- **Names of others** go from `place-<user>.toml`. They are looked up by the id.
- **Presence and previews** are sealed and signed, and each brings its opening's record along (D3321): so nothing has to be kept in memory for others. The name goes, the author's id stays
  and is checked. A locked device checks the signatures and passes them on. What could not be read as it came is read once keys or people records come.
- **No acknowledgements.** The message, the kind, and what keeps them go. Pruning brings them back.
- What a step says of the people records its author knew is written as they change. It is judged only with #1231, but older documents would lack it then.

## Order of work

1. *Bytes and lines* (built): the slot with the invitation's pair and the two records, the kernel's store, the file's lines.
2. *The cover* (built), the list, first copies, the title. These work with the placeholder keys, and nothing reads a locked document any more.
3. *Real keys* (built) for founding, signing in, inviting, coming in and confirming at once, as every test with an invitation needs all of it. Unused slots are derived from the people key of the first epoch. `known_to_everybody` is gone. While nobody is signed in, a device
   brings at most 1,024 new lines with keys, and 4 MiB of them.
4. *Giving keys* (built) unasked, and what waits for keys. The code came with step 3; then came asking anew for a line that a record names, the reason and words for who can't type for now, and tests with several devices that give keys, one first or all at once.
5. *Presence, previews, unfinished typing,* names, acknowledgements (built, D3321). Tests search every file below the data folder while Ana types, and everything a stranger hears.
6. *What is dropped,* and what a locked device takes (built). Also that opening a document of a kind this version doesn't know says that a newer claudia is needed (D3277): by the cover that counts, as somebody signs in or comes in with a code, which stays open then.

Each ends with all tests green.

## How it is checked

- **The placeholder is gone:** nothing makes keys from a document's id. A test opens a file with everything in it but no password, and gets the cover only.
- **Nothing in the clear:** known words and names are typed, claudia is killed, and every byte below its data folder and working folder is searched, also in base64. The same over a recorded connection.
- **Order** (property): keys, records, openings and steps come in any order over three devices, with restarts and locking. In the end everybody who counts reads the same.
- **Who may read:** after each invitation and confirmation, each set of keys opens exactly what D3193 says.
- **Crashes** after every line of creating, inviting, coming in, confirming and beginning an epoch.
- **Dishonest devices:** a false line for a code, 100,000 unnamed lines, an opening of an epoch nobody began, a cover from somebody who may only look, a presence of another opening.
- **Time:** signing in and the list, with 10,000 steps, before and after.

## Review of step 3

Fable read the code and found eight points; all are fixed. The gravest: anybody with an old people key could say falsely how the entries of a line are marked, and who counts then never tried the right mark, at every
sign-in, for good. Now everything said of a line is tried. The others: a connected device brings only so many lines that no record names, also while somebody is signed in, and 64 MiB of people records; a record is sealed for at most 64
epochs, and more come together a few at a time; and what a crash left of somebody who can't write for now waits until they can. *Left for step 6:* who has a people key can name lines and marks of their own, each of which costs a sign-in up to four tries.

## Review of step 4

Fable read the code. Fixed: a connection that catches up after the asking ended is asked too; a line that is here and that this version can't read is not asked for; what two ends
have is compared by sets. *Left for step 6:* a user of the document can name lines that never existed, or junk, and so have devices tell each other what they have every few seconds, or pass the share for lines. *As designed:* what a live
session still has to finish as somebody can't write any more, also an undo in it, is sealed as before.

## Review of step 5

Fable read the code and found eight points. The gravest: the record that went along with a presence was made just like the one that is kept, so a stranger could plant it, and that device would never have taken the opening's text. It is signed as a kind of
its own now; a test plants one. Also fixed: checked records are remembered; previews of who is out, only looks or isn't confirmed are not shown; an old presence sent again shows nobody; made-up openings keep nobody out; long previews aren't dropped for
being sealed. *Left:* how long a preview is can be seen; who sends falsely signed places isn't cut off (step 6). *For #1230:* who may only look then has no key to seal their presence with; it needs a way of its own.

## Review of step 6

Fable looked above all for honest text that could be dropped for good, and found none. It found honest things that were passed over for a while; fixed: a relay where nobody is signed in is not made to pay for a stranger's junk with what is honest; an epoch begun on the device itself
is known as here; made-up epochs keep no real one from being waited for, and a connection not caught up yet is asked later; a kill while something is dropped is no file that went back in time; dropping what was never here goes through no steps. *Left:* a kill between dropping steps
and correcting the numbers of a meeting still to be judged can have it count a few steps too many. *For #1230:* who may only look then has too few keys to judge an opening, so all of them count against the shares while they are signed in.

## Second opinion

Fable read the plan against the code and found twelve points; all are worked in above. The gravest was a mistake in the agreed design. When Ana's laptop invites Ben while her desktop confirms Dave, the record that gives Ben the newer keys was sealed so that he
couldn't read it. By the records he had them, so nobody would ever have given them again. A test showed it, and a property with two devices acting apart now guards it. The second gravest: three of the reasons to drop something for good weren't final.

## Not in this part

Access keys and devices (part 5), "Lock" in the menu (#1227), recovery keys (#1228), only the current text for who may only look (#1230), removing somebody (#1231).
