# E18.9, step 4: the encrypted file

Dec 29, 2026 · agreed by the owner

Task #1226: whoever finds a document's file sees only its cover. To read the rest, they need a name and password for it.

What is protected, and with which methods, is agreed (D3187, D3188, D3192 to D3198, D3260 to D3264). Steps 1 to 3 built the parts:
`claudia-encrypt`, the keeper, connections over TLS, and which epoch a device writes with. This note says how the file is made of them. It
also names what the decisions leave open, and where they don't fit together.

## The file

Format 4 stays one file of JSON Lines (D3087). The first line also names the document: `{"claudia":4,"kind":"document","id":"<id>"}`. So the
working folder finds out which document a file is without reading on. Every other line has a CRC, as before.

| Line | What is in it | Readable without unlocking |
| --- | --- | --- |
| `cover` | Title, description, keywords, app, when it was created and last changed | All of it |
| `epoch-keys` | One epoch's keys, sealed for everybody who may have them, those of the epochs it follows, and its access key | The fingerprint of the keys, how many entries and devices |
| `people` | A people record | Its id, which epochs open it, its size |
| `key-slot`, `drop-key-slots` | As in format 3 | As in format 3 |
| `opening` | The opening record (D3196) | Document, epoch, the opening's public key |
| `step`, `lock` | As in format 3, now sealed and signed | Dot, how many dots, sizes |
| `drop` | What is dropped for good: openings by id, people records by the hash of their bytes | All of it |
| `take-back` | From which step or lock entry on an opening is read as not here | All of it |

A document of format 3 doesn't open, and claudia says that an older version made it, as today. Its lines `blob` and `prune` go: nothing writes
them. Pictures come back sealed. When pruning comes back, the chain of locks needs a point to start from. A line for views comes with #1230. Adding a kind of
line leaves older documents as they are.

### One step

| Part | Bytes | What |
| --- | --- | --- |
| Clear | 1 | The version |
| | 8 | The counter; the opening stands beside the bytes, and is signed with them |
| | 4 | How many dots it takes |
| | 1 or 33 | Its epoch, if it isn't that of the opening record |
| | 4 + 4 | The sizes of the two sealed pieces |
| | 32 | The hash of the opening's step before it; for the first, of the opening record |
| Sealed | | *Past:* parents, branch, what it undoes, Lamport and wall time, and the people records its author knew, if they changed since the step before |
| Sealed | | *Command:* 16 random bytes, then the primitives |
| Signature | 96 | By the opening, over the document's id, the opening's id, the clear part and the hashes of the two pieces |

A lock entry is built the same way with one sealed piece, and has a chain of hashes of its own. The author is not in either: it is the user
whom the opening record names.

**The hash covers all bytes of the step before, its signature too.** So nobody but the author can have changed anything before a last step whose
signature is good. Were it only the content, somebody could swap a signature in the middle: this device would load the file, but no other
would take that step from it. An author with a changed claudia can still do that to their own steps. It is no worse than two different steps under
one dot, which is accepted. *(Found wrong as part 3 was planned: `e18-9-openings.md`, "Two steps under one dot".)*

**How large it gets.** By my estimate a step or lock entry takes about 500 bytes in the file, about two and a half times as much as today.
10,000 stretches of typing, each with a claim and a release, come to about 15 MB. Leaving out the epoch where it doesn't change saves about 1 MB
of that.

### People records and the keys of an epoch

A people record can't name the epoch it is sealed with in every case. The first record of a document would name an epoch whose id is made from a
record that comes after it. So:

- A record is sealed with a key of its own. That key is sealed for each epoch that can open it, one to a few times. Its signature is inside.
- The record names these epochs in the clear. The records a document is founded with name none, which stands for the first epoch.
- The sealed key is bound to the document's id and the record's own id, so that it fits no other record.
- What is sealed is filled up to a multiple of 256 bytes, so that sizes don't tell which record adds somebody with a long name.

**Two names for a record.** Whoever can read a record can also seal it again, with other bytes. Were its id the hash of the bytes, one acceptance could
be turned into two, and Ben's invitation would be void. So the id is the hash of the signed content. It stands in the clear and is checked as the
record is opened. For keeping, sending and dropping, the hash of the bytes counts. A locked device keeps several under one id, as it can't tell
which is right.

**An `epoch-keys` line** holds the entries (D3263), the older epochs, and the access key, once sealed with the people key and once for each device.
Several lines can be there for one epoch, as entries are added. The line is bound to the hashes of the keys, not to the epoch's id, so that a record can name it:

- **Every record that gives keys to somebody names the hash of its line:** an epoch begun, keys shared, and an acceptance, for Ben's own entry.
- An unlocked device tries HPKE only on lines that a record names. Of the others it keeps 256, as their record may still be on its way. Entries look alike on
  purpose. Without this, somebody removed could hand over 100,000 false lines, and nobody could tell them from Ben's entry.

**What is written first:** the line with the keys, then the record that names it. Only then is either sent. A crash in between leaves keys that nobody
has and no record names. They do no harm, and the device does it again. As a document is created, the creating step comes last. Without
it the file is removed at the next start (D3224).

**Ben before he is confirmed.** Until then an epoch is sealed for the keys of his invitation (D3260). So his own key slot also holds the
invitation's key to receive with. Otherwise he couldn't read after a restart once somebody has begun an epoch. Every slot becomes 48 bytes longer.

## Unlocking

1. Name and password open a slot. It gives the user's keys and the first record's id.
2. Their own secret is tried on every entry, which costs next to nothing. Everybody has one entry of their own, from founding the document or coming in.
3. With these keys the first people records open. One that begins an epoch opens with the keys of any epoch it follows, and names its line. So the
   device gets from one epoch to the next, and tries HPKE only there (0.3 ms for each entry). The keys of a later epoch open those of every one before.
4. Every epoch's keys are checked against the hashes in its record. Those that don't fit are passed over, with all that only they opened.
5. The rest is as today (D3267): is it their document, read the steps, judge what came meanwhile.

`DocumentKeys` holds the user's keys and those of the epochs. It lives in `SignedIn`, so it goes as the document is locked, and wipes itself.

## What a locked document checks

The keeper knows no key. It checks that an opening record is signed by its opening, that the opening's id is made from that key, and that each step and
lock entry is signed by its opening and follows the one before. What doesn't pass is passed over, takes no dot, and is not passed on. The
connection stays, as an honest device can have it from a file.

**At opening a file** only the last step and the last lock entry of each opening are checked by signature, the rest by hash. If one doesn't fit,
those before it are tried backwards. What follows the last good one is read as not here (`take-back`), so other devices send it again. No line
is deleted then: a person may want to look at the damaged file. For what this device keeps beside the file, it counts as a file that went back in time
(D3227), as positions in it have changed.

*Time:* 0.7 ms for each opening. After 1,000 sign-ins that is 0.7 s, on several cores at once less.

**Junk.** Somebody who has the access key but no key for steps could fill a locked device with openings of their own. So:

- It takes an opening record only if the people record whose epoch it names is here.
- Since the last unlock it takes at most 4,096 new openings of a document, and 256 MiB of steps and lock entries of them. What is more comes once
  somebody signed in. This also bounds an honest first copy of a very old document. It gets the rest as its user signs in.

**Dropped for good** is only what can't become right any more:

| | When |
| --- | --- |
| An opening | The right key doesn't open its record; or the user's signature in it is bad; or all people records it names are here and its user is none of them; or its epoch turns out to be none |
| A people record | A right key doesn't open it; or its content has another id; or it was here already in other bytes |

Everything else waits, as a missing record may still be on its way. The dropped ones are told to other devices with *people have*, so that they aren't sent
again. An acceptance that a confirmation names is always kept. Each user can name 32 devices. Of the epochs one signer begins, those beyond
256 that nobody uses are dropped.

A `drop` line isn't signed. Somebody who can write in the file could make a device refuse the first people record for good. claudia then says that the file is
damaged, and it has to be fetched again.

## Writing

The kernel still knows no cryptography. It gets two traits, which the server fulfils: one for the keeper, that reads what is in the clear and checks
signatures, and one for the replica, that opens and seals. The kernel's own tests keep today's plain bytes behind them.

A step or lock entry that can't be opened *yet*, as its epoch's key is missing, waits as one that lacks a parent does.

**Which epoch.** `Epochs::for_writing` says it. If an epoch has to be shared or begun first, the device does so in the moment somebody types,
without waiting. It waits a random time only when nobody is typing.

**Who isn't confirmed yet** also uses an epoch that only *lacks* somebody. D3264 would have them wait, but whoever is lacking gets the keys later,
and nobody reads it who shouldn't. What stays is the case that every epoch they know can be read by somebody who is out. Then they can't type, and the
window says why. This is rare and ends as soon as an owner's or editor's claudia is online. D3264 says that what they write "stays on
their device". But a step sealed with the wrong epoch can't be sealed again without changing all that follow it.

**Nobody asks for keys** (D3264, step 3). Instead, whoever has keys gives them unasked: a confirmed device that has an epoch which somebody who counts today
can't open shares it. If somebody who is out could read it, it begins one that joins them. It does so also when it already has a good epoch to write with.

*Example.* Ana's laptop removes Ben, and Carol writes with the new epoch. Ana's desktop, not knowing, confirms Dave with another. Dave's device begins
a third one, and everybody writes with it from then on. Without this rule nobody would ever give Dave the first, and his text would stop at
Carol's words.

## Inviting and coming in

| What happens | What is written |
| --- | --- |
| Ana invites Ben | His slot, the invitation, an entry for the invitation's keys, and *shared* |
| Ben comes in with the code | His slot, an entry for his own new keys, and his acceptance, which names both |
| Ana's device confirms him | The confirmation, and at once a new epoch. The code's slot is dropped |

**A code that was used or replaced.** Today claudia tells it from a mistyped one by the people records, which nobody without a key can read any more. So
`drop-key-slots` also keeps the locator of a code's slot and why it went. A locator is worth nothing without the code. A device that got the
document only afterwards says "wrong code".

## The cover

The cover in force is a people record: title, description, keywords, app and time of creation. Whoever may edit can make a new one. Of two that
didn't know of each other, the one with the lower id counts. Another title counts only from an owner; nothing offers it yet. The title is no longer in
the creating step (D3097).

**The line in the clear is each device's own.** It is written from that record as the document is unlocked, and as the record changes. A locked device doesn't
take another cover from others. It couldn't tell who made it, and anybody connected could put any words on Ana's front page. The one
exception is a first copy, which has none yet: it shows the title from the offer until its user signs in. So a new description shows on the front page of a
device where the document is locked only once somebody signs in there.

*When it was last changed* is what the device itself saw: when it last kept a step. It is written into the line as the document closes or is locked.
So Ana's front page shows that a locked "Thesis" has just changed, without reading it.

## Beside the file

| What | Now |
| --- | --- |
| Unfinished typing | Sealed with a key from the user's slot |
| Names of others in `place-<user>.toml` | Gone: looked up by the user's id, once unlocked |
| The access keys known | In the clear, as a locked device needs them (D3188) |
| Openings, whom the document met | As they are: ids only |

A test types known words and names, kills claudia, and searches every byte below the data folder and the working folder for them.

## Between devices

The protocol becomes 1.1, and 1.0 is refused.

- **An opening record goes before the first step or lock entry of its opening.** Who has either has the record too, so *have* stays as it is.
- **Presence and previews** are sealed and signed by the opening. An opening that hasn't written anything sends its record along. Others keep
  it in memory only. So signing in to read leaves nothing in the file.
- **Acknowledgements are no longer sent.** They are there for pruning locks, which stays off (D3066), and a locked device could no longer tell which of
  two says more. They come back with pruning.
- **The access key of the epoch** replaces the one made from the document's id (D3187). Each device gets a second key pair, to receive keys with. As a user
  signs in on a device for the first time, a record names the device and that key. An epoch's access key is sealed for every device of a user who
  counts.
- **Who comes with an older access key** to an unlocked device gets people records, slots and epoch keys, and can hand over what they have, but gets no
  steps. Once they have the new one, they connect anew.
- **A locked device doesn't rank keys**, as only sealed records say which is newer. It gives steps to whoever has one of its keys, at most eight. A new one that was sealed for it
  comes to them.

## Where the decisions change

| Decision | What |
| --- | --- |
| D3087, D3203, D3220 | Format 4 and its lines; the document's id stands in the first line |
| D3110 | A document's id has 32 digits, then `-1` |
| D3097 | The title is in a people record |
| D3162, D3167 | The messages; no acknowledgements |
| D3163 | A step with a wrong signature is passed over, and the connection stays |
| D3187 | How a locked device treats several access keys |
| D3192, D3205, D3263 | A people record has a key of its own, sealed for each epoch that opens it, and an id made of its content; what `epoch-keys` is bound to |
| D3194, D3201 | Unused slots are derived from the first epoch's people key. Today they come from the first record's id, which is in the clear, so anybody could tell them from real ones. A slot is 48 bytes longer |
| D3196 | The epoch is left out where it is the opening record's; the hash covers the signature; the opening record also names the user's key it is signed with, which #1228 needs |
| D3197 | Users sign records that name a device, and editors those of the cover and of epochs |
| D3208 | How a used code is known |
| D3260, D3264 | Who isn't confirmed yet; keys are given unasked; records name the lines with keys, and the hash of the access key |

They become decisions in the pull requests that build them.

**One rule stays as it is today**, against D3196: every confirmed user who may edit can let go of somebody else's claim, not only an owner. Otherwise an
editor who opens a copied file, or goes on without the others, couldn't write where somebody had been typing (D3228, D3218). A dishonest editor
gains nothing: they can change the text anyway.

## Pull requests

| | What | Where one sees it |
| --- | --- | --- |
| 1 | The bytes of every sealed object and record, `DocumentKeys`, giving keys unasked. Pure, used by nothing yet | Nowhere |
| 2 | Opening ids of 128 bits, through the kernel, protocol 4 and the web. Large but mechanical | Longer addresses |
| 3 | Openings: their record, signatures, the two chains, what the keeper checks and drops | Nowhere |
| 4 | The switch: unlocking opens, writing seals, epochs at every change of the people, the cover | The file shows only its cover |
| 5 | Which connections get what: access keys, devices, who comes with an older key | Nowhere |

Documents made before stop opening with 2, 3 and 4. So each of these is built on the branch of the one before, and you merge the three together: then
it happens once. 5 changes no bytes in the file. 1 can start now. 2 is best done while little else is open, as it touches about 170 files.

## Not in step 4

- **The recovery key** comes whole with #1228. The plan had its entry here. But a key that nobody is shown helps nobody, and a document made
  before can be given one later without a new format. *Until then, whoever forgets the only owner's password has lost the document.*
- **Changing description and keywords** has a scenario but no mock. The cover has both from the start, empty.
- **Who may only look** still gets all keys, as they see the whole document today. With #1230 they get only the current text.
- "Lock" in the menu (#1227), changing a password (#1228), roles and removing somebody (#1231).

## How it is checked

- **Every test there is stays**, now with sealed documents.
- **Nothing in the clear:** the search described above, also over a recorded connection, as the scenarios say.
- **Tampering** (property): any byte of any line is changed and the CRC made right again. The document then shows either the same words or fewer, never others,
  and gets the missing ones back from another device.
- **Same bytes:** a step written on one device is byte for byte the same in every file.
- **Order of keys and steps** (property): keys, records, openings and steps arrive in any order, over several devices, with restarts and locking. In the end everybody
  who counts reads everything, and the same.
- **Dishonest devices**, each played by a test: a record sealed twice, false lines of keys, an opening nobody made, a step of another opening, document or place.
- **Who may read:** after each invitation and confirmation, each set of keys opens exactly what D3193 says.
- **Crashes** after every line of creating, inviting, coming in, confirming and beginning an epoch.
- **Vectors** for each object, worked out by a second program in Python.
- **Time and size** with 10,000 steps, before and after.
- Argon2id takes 0.6 s here. *A slow laptop and macOS are not checked:* that needs somebody who has one.

## Known limits

- *A key that comes late changes the order of delivery.* A step that waited for its key is delivered after others that stand behind it in the file. After
  a restart it comes before them. The text is the same, but whether somebody "wrote while Ana was apart" can come out differently.
- *A device that is locked since before Ben was removed* goes on giving his device sealed steps until somebody signs in there. He can't open them.
- *Whoever has the file* sees how many openings, steps and people records there are, how large they are and in which order they came.
- *What was in memory* can be in the computer's swap file. claudia wipes its keys, not the text.

## Changed as part 1 was built

A review of the code found that three things here were not enough; D3274 to D3277 say what holds now. The hash a step names is made from the hashes of its pieces, so that a command can be taken out later. A people record's signer also
signs for whom it is sealed. And entries have a mark by which their holder finds them, instead of trying all of a line. A code gets an entry for the secret in its slot.

## For part 4, from E18.15

Texts, tables and slides are to be created, listed and sent (Taiga #1253; #1254 waits for this part). Passed on by the session that refined E18.6 on 2026-12-29 as the owner's choice; the change of D3277 still
needs the owner's word here.

- The first cover is written as a document is created, with its kind.
- A cover keeps a kind this version doesn't know as its number, as `OfferedApp` does. Whoever writes a new cover over it writes the same number again.
- Unchanged: only the owner's cover says the kind, and a document without a cover counts as a text.
- Once part 4 is merged, or if the plan for the cover changes, that session (`local_e2d7ed90-96f9-4a70-948e-bead8e7471ba`) wants to be told.

## Second opinion

Fable read the draft against the code and the decisions and found 16 points, two of them grave: a record sealed a second time would have got a second id, and
somebody could have stayed shut out of what was written in an epoch begun apart. All are folded in. It agreed with every departure from the decisions but one,
that nobody asks for keys, which now has the rule it asked for. It didn't check the estimates of size and time. The text after its points were folded in has not
been checked again.
