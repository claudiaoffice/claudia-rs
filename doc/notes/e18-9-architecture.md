# E18.9: how sealing is built

Dec 27, 2026 · agreed by the owner

The story (Taiga #994) is that only the people I choose can read my document. What is protected, and how, is agreed:
D3187, D3188 and D3192 to D3198, with `e18-9-cryptography.md` as the overview. This note says what goes where in the code,
what those decisions leave open, and in which order it is built. The scenarios are in
`doc/specs/e18-9/sealed.feature`, the mocks in `doc/notes/mockups/e18-9/`.

## Checked before this note

| Question | Answer |
| --- | --- |
| Can we rely on `rustls` for HPKE with P-384? | Yes. See "The HPKE check" |
| Can two devices prove P-384 keys in TLS 1.3 without certificates? | Yes, with `rustls` 0.23 and raw public keys (RFC 7250), both ways, and both get the same exported secret |
| What do signatures cost? | 0.09 ms to sign, 0.20 ms to check. Hashing or opening a step of 500 bytes takes less than 0.001 ms |

The times are from a release build on the development machine (Core Ultra 7 165H). A slow laptop, Windows and macOS are
not checked yet.

## What goes where

```mermaid
classDiagram
  direction LR
  class Crypto["claudia-encrypt"]
  class Kernel["claudia-core: replication"]
  class People["claudia-core: people"]
  class File["claudia-document-file"]
  class Keeper["claudia-server: DocumentKeeper (new)"]
  class Unlocked["claudia-server: UnlockedDocument"]
  class Keys["claudia-server: DocumentKeys (new)"]
  class Connection["claudia-server: connection"]
  class View["claudia-composes: ComposeView (new)"]
  Connection --> Keeper : what other devices send
  Keeper --> File : keeps it as it came
  Keeper --> Crypto : is it signed by its opening?
  Keeper --> Unlocked : what was kept
  Unlocked --> Keys : opens and seals
  Unlocked --> Kernel : steps in the clear
  Unlocked --> View : makes the view
  Keys --> Crypto
  Keys --> People : which epoch, whose keys
  Connection --> Crypto : TLS
```

- **`claudia-encrypt`** gets sealing for each kind of object, the opening's key, HPKE, the recovery key, and TLS around a
  connection. It stays the only crate that depends on cryptography.
- **`DocumentKeeper`** is what a locked document is: the file, what others have, and passing on. It never sees a key. It
  is there in an unlocked document too, so both behave alike towards other devices.
- **`UnlockedDocument`** is today's document host with its replica. It exists only while somebody has the document
  unlocked, and is dropped by "Lock", keys and all.
- **`DocumentKeys`** holds the user's keys and those of the epochs, and wipes them when it is dropped.
- **The kernel** still knows no cryptography. It gets steps in the clear and gives steps to be sealed, through a trait the
  server fulfils (D3054). `people` also works out which epoch a writer uses, and from which step on someone no longer
  counts.
- **`ComposeView`** is the text as it is now, with the ids of the characters that are there, so that a viewer's window
  keeps its place when a new view comes. Which app a view belongs to is not the kernel's business.

## What a locked document can do

A step comes in. The keeper checks that its opening signed it and that it follows that opening's step before it (D3196),
keeps it, and passes it on. If the document is unlocked, the step is then opened and delivered.

What follows from this, and is otherwise today:

- **Kept and delivered are two things.** "Have" (D3162) counts what is *kept*, the same whether locked or not.
  Acknowledgements, views and the question who wrote while apart (Taiga #1215) count what is *delivered*, as nobody can
  judge a step that is still closed.
- **The order in the file.** A locked device can't see which steps a step follows, so the file no longer promises that
  order. Unlocking sorts them. A step whose parents are missing waits: its id in memory, its bytes in the file. It is
  asked for only a few times, as a dishonest device can name parents that never existed.
- **Bytes stay as they came.** Today a received step is encoded again when it is stored or passed on. Sealed twice, it
  would have other bytes and no valid signature. So the kernel keeps a step's bytes beside it.
- **Junk.** Whoever may connect can draw openings and send steps that no user made, and a locked device can't tell. Until
  it is unlocked, a limit for each connection holds. Then an opening is dropped for good if the key of its epoch is right
  and its record still doesn't open. The ids of dropped openings are part of "have", or others would offer them again for
  ever, as with key slots (D3203). If a key is still missing, the opening waits. If its user no longer counts, its steps
  are refused, not dropped.
- **Pruning locks stays off** (D3066), as a locked device could not check what is left.

## The file

Format 4 stays one file of JSON Lines (D3087). Steps, lock entries, people records and key slots stay lines, now sealed
ones. New are:

| Line | What | Readable without unlocking |
| --- | --- | --- |
| cover | Title, description, keywords, app, times | all of it |
| opening | The opening record (D3196) | version, document, epoch, public key |
| epoch keys | The keys of one epoch, for everyone who may have them | version, epoch |
| view | The text as it is now (D3198) | version, epoch, the opening that made it |

Beside the file, a user's unfinished typing is sealed with a key from their slot. The access key stays readable there
(D3188). A document of format 3 doesn't open, and claudia says that an older version made it.

## The keys of an epoch

D3193 gives each user the keys of every epoch their role may read. This is how, and where it goes further than D3193:

- **One entry for each holder**, with the keys their role gives: all four parts, or people and view. The entries have one
  length, and unused ones bring their number up to a multiple of 8, as with key slots. A holder tries each.
- **Entries can be added** to an epoch that is there: for a new invitation, for a viewer who becomes an editor, and for a
  changed password. The entry for the old password stays until the change is confirmed, as the change may still turn out
  void.
- **Older epochs through the newer one.** Each part's new key seals that part's key of every epoch its maker knew that no
  other of them follows. So whoever has today's keys can read back. Someone who may only look finds no way to the steps,
  in no epoch.
- **The record that begins an epoch** can be read with the key of any of the epochs it follows. So everyone who was there
  can read it, and so can Ben when he is the one removed: that is how his device can tell him. The next records are closed
  to him, and the new access key isn't in this one. The document's first record is sealed with its own epoch.
- **An epoch is usable when its holders are exactly those who count today.** An invitation that isn't confirmed counts
  with the keys of the invitation, a password change that isn't confirmed with the old keys. D3193 asks only that all its
  holders still count. Then someone just confirmed on another device would be left out, and what is written meanwhile
  would stay closed to them.
- **When none is usable, the writer's own device begins one**, also an editor's (D3260).

*Example.* Ana's laptop removes Ben while her desktop confirms Dave. Each begins an epoch, and neither knows of the other.
When both reach Carol, no epoch has the right holders: one lacks Dave, the other still has Ben.

## Reading a long document

Every step names the hash of its opening's step before it. So when a file is read, only the last step of each opening
needs its signature checked, and the rest are checked by hash. For 10,000 steps of one opening that is 3 ms instead of 2
seconds. A step that comes over a connection by itself is checked by its own signature.

If the last step doesn't pass, the ones before it are tried backwards, and what follows the last good one is dropped.

A document opened 10,000 times would still take 4 to 6 seconds, as each opening has two or three signatures to check. If
that is ever felt, the device can keep a mark of how far it has checked.

## Connections

- TLS comes first, then the frames of today (D3160). The version of the protocol becomes 1.0, and older devices are
  refused.
- Each side takes the device id from the key the other has proved. The device id in the hello goes.
- The tags of the documents are made with the exported secret and the access key of the epoch (D3187).
- A device says in its hello whether it wants the steps or only people and view. A device where everyone may only look
  asks for no steps. This saves sending them; what protects them is that they are sealed.
- When a user signs in on a device for the first time, a people record names the device with its key, so that it gets the
  access key while the document is locked there.

## The HPKE check

D3192 asked for a check with test vectors before we rely on `rustls`, since its HPKE is made for another purpose. In a
throwaway program outside this repository:

- The standard's own vectors (RFC 9180) have none for P-384. `rustls` 0.23.46 opens all 16 messages tried for P-256 and
  P-521, which run through the same code.
- The draft for post-quantum HPKE has one vector with our key exchange, P-384 with HKDF-SHA384, but another key schedule.
  A small HPKE in Python, written from the standard and checked with the vectors of the RFC, gives the shared secret
  published there. From it comes a vector for exactly our set of methods. `rustls` opens it.
- `rustls` and the independent crate `hpke` 0.15 open what the other sealed, 500 times each way.
- Changed bytes, wrong keys and points that are not on the curve (Wycheproof) are refused without a panic.
- **One thing to mind:** `rustls` also takes a public key written in another form than the usual 97 bytes.
  `claudia-encrypt` accepts only those 97 bytes.

The vectors go into the tests of `claudia-encrypt`, the one made here with a note on how it came about.

## The order of the work

One pull request for each row, at most two sessions at a time.

| Step | What | Needs | What a person can try |
| --- | --- | --- | --- |
| 1 | `claudia-encrypt`: sealing for each kind, the opening's key, HPKE, entries of an epoch, recovery key, TLS | nothing | Nothing yet |
| 2, track A | The keeper and the unlocked document; kept and delivered apart. The riskiest step, still in the clear | 1, #1214 | Nothing changes |
| 2, track B | #1229 Connections over TLS | 1, #1217 | Two devices still work together; the network shows nothing |
| 3, track A | Epochs in `people`: who holds what, which one is usable, two at once. Pure, with property tests | #1214 | Nothing yet |
| 3, track B | `ComposeView`; the kernel leaves out what comes after a cut-off (D3197) | #1214 | Nothing yet |
| 4 | #1226 The file is sealed: opening ids of 128 bits, format 4, the cover, access keys, the recovery key's entry | 2, 3A | The file shows only the cover |
| 5 | #1227 Lock | 4 | "Lock" in the menu |
| 6 | #1228 Password and recovery key | 4 | A new password, and the way back in |
| 7 | #1230 Only the current text | 4, 3B | Carla reads along and has no history in her file |
| 8 | #1231 Changing a role, removing someone | 6, 7 | Ben is out |

Steps 5 and 6 can run side by side, and so can 7 with either. Everything that changes the file comes in step 4, so that
documents stop opening only once. Only step 1 can start before E18.14 is finished. Step 4 is likely more than one pull
request; its session proposes the cut.

Two checks come first in their step. In 3B: whether what a refused step inserted can count as inserted and deleted at
once, also for tables and pictures. In 4: Argon2id's time on a slow laptop, and building on Windows and macOS.

## Also changes

| Decision | What |
| --- | --- |
| D3087 | Format 4; the order of steps |
| D3050, D3162, D3163 | A step is kept before it is delivered; what "have" counts; waiting steps are no longer dropped and sent again |
| D3097 | The name is on the cover, no longer in the creating step |
| D3110 | A document's id becomes longer, as the opening id has 128 bits |
| D3193 | How the entries work |

They become decisions in the step that builds them. D3193, D3194 and D3198 already changed by D3260 to D3262.

## Agreed by the owner, 2026-12-27

1. **An editor's device may renew the keys** when no usable ones exist and the owner's is off (D3260).
2. **An editor who may only look from now on** keeps the history in the file, no longer shown and no longer added to (D3261).
3. **Someone who forgot their password** gets a new code and stays the same user; everyone sees that it was given (D3262).
4. **The sealed download and the exit record** go to a story of their own. A copy of the file is sealed anyway once #1226 is
   built.

## Assumptions

- A document's title can't be changed, as today. The wiki says that the owner may; that is for a later story.
- Editors may change description and keywords, as today.
- "Lock" has no key of its own until the owner names one for the menu workbook.
- A new code for someone who is there already is refused for an owner; for them there is the recovery key.
- Words left unfinished in a crash are lost on that device if the user's password is replaced by a new code meanwhile.
- When several devices could renew the keys or make a view, each waits a short random time first.

## Not in this story

Hand-over, leaving, deleting a document, redaction, personal keys and post-quantum methods. Private notes of a removed
user wait for the scrapbook.

Second opinion: Fable, twice. It found that the draft had no answer for steps written while no usable keys exist, that two
epochs begun at once left people out, and that a changed password could lock its user out. All of its points are folded in.
