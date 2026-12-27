# E18.14: devices find each other, documents can be shared

Dec 26, 2026 · agreed by the owner

The story (Taiga #1204): Ana invites Ben with a one-time code and sends "Thesis" to his laptop. He accepts, opens it with
his name and the code, and chooses his own password. From then on each laptop is a place on the other's front page, and
what one writes reaches the other. The scenarios are in `doc/specs/e18-14/sharing.feature`, the mocks in
`design/sharing.penpot`.

What the owner agreed in the refinement and on 2026-12-26 is in the story's comments and is not repeated here. This note
builds on the decisions on encryption (D3187, D3188, D3192 to D3198; the overview is `doc/notes/e18-9-cryptography.md`).

## As if encryption were there

What we build now is not thrown away later: E18.9 adds to it and seals what is in the clear. The formats of the file and of
the protocol between devices do change once more then, which costs nothing before the first release.

| | Built now | Comes with E18.9 |
| --- | --- | --- |
| People | Users with their own keys, key slots opened by name and password, signed people records, the one-time code and its confirmation (D3194, D3195, D3197) | Changing a role, removing someone, changing a password, the recovery key (#1228, #1231) |
| Document | People records and slots stand in the file and travel between devices | Everything is sealed; steps are signed, and opening ids come from keys (D3196); epochs and access keys (#1226). Someone who may only look gets a view instead of the history (#1230) |
| Devices | A lasting device key and id; reachable on the network from the start; a stranger learns only name and id; common documents are found by tags (D3187) | TLS, which proves the id and hides what is sent (#1229) |

**What this means until E18.9 is built.** Nothing on the network is encrypted, and a device only says who it is. Someone
on the same network with a changed claudia could pass for a place you know, and read and change the documents you share
with it. `listen = false` in the settings file turns off being reached. And someone who may only look has the whole history
in their file, with what was deleted; claudia just doesn't show it.

## Two new notions in the code

- **Place connection.** One connection between two devices, apart from those that carry a document (D3161). It says who
  is there, carries offers and their answers, and finds the common documents. A place is *online* while it stands.
- **Offer.** "Ana's laptop wants to send you Thesis": the document's name, app and size. It has a random number
  of its own, and is never kept on the disk.

## What goes where

```mermaid
classDiagram
  direction LR
  class Crypto["claudia-encrypt (new crate)"]
  class People["claudia-core: people (new)"]
  class File["claudia-document-file"]
  class SignIn["claudia-server: sign_in (new)"]
  class Host["claudia-server: DocumentHost"]
  class Places["claudia-server: places (new)"]
  class Connection["claudia-server: connection"]
  class Web["claudia-server: web"]
  class Window["claudia-server: window"]
  Window --> SignIn : name, password or code
  SignIn --> Crypto : opens a slot
  SignIn --> Host : as this user
  Host --> People : who is a user, with which role
  Host --> File : steps, people records, slots
  Places --> Connection : dials and answers places
  Connection --> Host : people records and slots, then steps
  Web --> Places : places, offers
```

- **`claudia-encrypt`** is the only crate that depends on cryptography (D3192). Now: Argon2id, HKDF, SHA-256, AES-256-GCM
  and P-384 signatures, each with its standard's test vectors. HPKE and TLS follow with E18.9.
- **`claudia-core: people`** works out the list of users from the people records, the same on every device whatever order
  they came in. It is pure: signatures are checked before a record reaches it. It also gives the rights check (D3038) its
  answer, which allows everything today. The kernel's lock entries get that check too: today only steps have it, so someone
  not confirmed could hold a paragraph and keep Carol from typing there.
- **`sign_in`** turns a name with a password, or with a code, into a user of the document, or says why not.
- **`places`** keeps this device's key and name (`device.toml`) and the places it knows (`places.toml`), holds a place
  connection to each, and passes on offers.
- **The document host** stops assuming that every window is the device's one author (D3086, D3105), and gets the locked
  state of D3188, below.

## Before anyone has signed in

Every document is open from the program's start (D3091). Today its host at once begins an opening, recovers from a crash and
may merge offline work, all as the device's one author. From now on a document starts **locked**: the host takes in and
passes on what comes, and makes nothing. The first sign-in begins the opening; crash recovery, going apart and merging
follow then, as that user. What a device keeps beside the file for its author (`author.toml`, `place.toml`, the unfinished
typing) is kept for each user. Otherwise Ben could sign in after Ana's crash, and her unfinished words would become his.

## Signing in

1. A window's `hello` brings name and password. Argon2id makes the slot's locator and key from them; the slot gives the
   user's id and keys. A wrong name and a wrong password look the same.
2. The user's id is the author id of what they write. So Ana is one author on her laptop and her desktop, and the history
   can name people who are away.
3. The role comes from the people records. An owner or editor may type. Someone who may only look gets the text; typing,
   history and chat are refused by the device, not only hidden by the window. Other devices refuse such a user's steps too.
4. Argon2id is slow on purpose. After the first success the device recognises the same name and password for the rest of
   the run without it, so a window that reconnects isn't held up.

Creating a document makes its first people record, with the creator as owner, and their slot. A document from before this
story has neither and doesn't open; claudia says that an older version made it.

**One user for each document and run of claudia.** An opening belongs to one user (D3196), and a document stays unlocked until
the program ends (D3188). So once Ana has opened "Thesis" on her computer, Ben can open it there only after claudia was
started again, or later with "Lock" (#1227). Several windows of Ana work as today. *See "Agreed by the owner".*

## The one-time code

- **Inviting** makes a people record (name, role, keys for this invitation) and a slot opened by the name and the code. The
  code goes to the window once and is stored nowhere.
- **Accepting:** Ben's device opens that slot, makes his own keys and slot, and a record "accepted". He reads and writes at
  once.
- **Confirming:** the first owner's device that sees the record confirms it by itself, once an owner has signed in there,
  as the record needs the owner's key. Until then the others don't show what Ben wrote: if Ana's claudia runs but she hasn't
  opened "Thesis" since it started, Ben's words wait.
- **Used twice** before that: nobody got in, and Ana's Share window says so and offers a new code. What Ben wrote until then
  counts nowhere, on his own device neither. His window tells him, and lets him copy his text, as when a file is lost
  (D3230).
- **Why a code fails.** The invitation's record keeps the locator of its slot. So a used or replaced code can be told from
  a mistyped one, as mock 2 shows, also after the slot is gone.
- **Unused slots** bring their number up to a multiple of 8 from the start (D3194).

When a record changes who counts, the device judges the history again from the start (D3197). The kernel does it in place, in
the same opening, so that undo, typing going on and steps still waiting for others are kept. Every window then gets the text
and the history anew. It takes 0.1 to 0.2 s for 200,000 characters in 10,000
steps, and about 1 s for a million (`doc/implementation-notes/e18-14-inviting.md`). A refused step's words count as inserted and deleted
(D3197) from #1214 on: a confirmed user whose code was replaced meanwhile is out, and others may have written beside their words.

## Sending a document

```mermaid
sequenceDiagram
  participant A as Ana's window
  participant AD as Ana's device
  participant BD as Ben's device
  participant B as Ben's windows
  A->>AD: send Thesis to 192.168.1.23
  AD->>BD: place connection: device id, name
  BD->>AD: device id, name
  AD->>BD: offer 7f3a: Thesis, text, 240 KB
  BD->>B: "Ana's laptop wants to send you Thesis"
  B->>BD: Accept
  BD->>AD: accepted
  Note over AD,BD: each keeps the other as a place
  AD->>BD: offer 7f3a is this document
  BD->>AD: document connection: a first replica of Thesis
  BD->>B: "Thesis is on your laptop now"
```

- After the answer the document comes as a first replica and lands in the working folder (D3220), its people records and slots
  before its steps. This replaces the 10 seconds a window waits and the tie to `--device` in D3191, which is still undecided.
- **What a wrong address learns:** the document's name and size, as Ben has to see what he is asked. Not its id, which is
  named only after the accept.
- Ana closing the window doesn't end the offer. Taking it back or stopping claudia does, and so does being offline for more
  than ten seconds; after a shorter break the offer is made again under its number, and Ben's question stays.
- Ben is asked also when he already has the document. Once he accepts, the two copies are connected; no second file is made.
- A stranger can have one offer open at a time, and only so many strangers can wait at once.

## Places

- **Each known place** gets a place connection, dialled by both sides as documents are today (D3164). Of two at once, the one
  dialled by the smaller device id stays. Each side says at which port it can be reached. If another device id
  answers at the address, the device says nothing further to it, and the front page shows "a different device answers".
- **Common documents.** Over the place connection each side sends a tag for every document it has. Equal tags are common
  documents, and each gets its own connection as today. A document that reached Ben on a USB stick syncs in the same way.
  Until E18.9 the tag is made with the document's id, later with its access key.
- **A stranger** who asks for a document is answered as if it were not here.
- **Removing a place** ends its connections and forgets it. The other side is told only "not here", tries again rarely, and
  shows it as not online. Changes can still come by way of a third place that both know.

## The front page and the windows

A window on a document has its WebSocket; the front page has only HTTP. Offers must show in both, and an answer in one must
clear it in all. So the device gets one `WebSocket`, `/api/device/events`, which every claudia page reads (D3214; not server-sent events: a
browser opens at most six connections to one address, counted over all tabs, and a `WebSocket` is not one of them):
its own name and address, the places and their state, the offers, and the answers to what was sent. Actions are HTTP routes
beside it. The check for the program's own address (Taiga #1195) covers them all.

The address shown is the one the computer uses to reach the network, without the port if it is the usual one, 8766. With
no network, the front page says so in its place.

## Seams that change

| Seam | Change | Decisions it touches |
| --- | --- | --- |
| Document file | Two new kinds of line, people records and slots; format 3 | D3087 |
| Protocol between devices, 0.2 | A random number in the preamble (for the tags), the device in the hello, the place connection, people records and slots before the steps, documents named by tag | D3160, D3161, D3162 |
| Protocol 4 | `hello` takes a one-time code; reasons why signing in failed; `add_user` gives a code instead of taking a password; `new_code`; `users`; the welcome says the real role | D3105, D3006 |
| HTTP | The device's events, places, sending, offers | D3099 |
| Author | The author id is the user's id, the name comes from the people records | D3082, D3086, D3098 |
| Settings, command line | `listen`; `--device` goes, as places replace it, and the tests connect devices the way a person does | D3085, D3160 |

## Order of the work

One pull request for each row, at most two sessions at a time.

| Step | Task | What a person can try |
| --- | --- | --- |
| 1 | The base for both tracks: `claudia-encrypt`; the new lines of the file and the new messages, with people records and slots before the steps; helpers with which the tests create a document with a password and connect two devices | Nothing yet |
| 2, track A | #1215 Name and password are checked, for the owner first; the locked state | A wrong password doesn't open a document |
| 2, track B | #1216 Sending a document, with the device's id and the place connection | A document goes from one laptop to another |
| 3, track A | #1214 The one-time code, with the kernel's part (rights on locks, judging again), and "only look" from #1215 | Ben comes in with his code |
| 3, track B | #1217 Places on the front page | Ben's laptop is there after a restart |
| 4 | #1218 Inviting and sending in one go | The whole story, end to end |

After step 1, track A works in the kernel, the document host and signing in; track B in the connections, the places and the
web routes. Both change the front page's form, which step 1 splits into parts.

## Agreed by the owner

1. **One user for each document and run of claudia.** If Ben tries while Ana's claudia has "Thesis" unlocked for her, it says:
   "Ana has opened this document on this computer. To open it as someone else, start claudia again." The other way would be
   two people in it side by side in one claudia, which costs much more.
2. **When a code was used twice**, what Ben had written is lost for the document. His window says so and lets him
   copy his text.
3. **Three small additions to the mocks:** the code used twice (Ana's side and Ben's), the message in point 1, and the front
   page without a network.

## Assumptions

- A device is called what the computer is called, until its person changes it with the pencil.
- Anyone who can open a document may send it. Whom it opens for is decided by the invitation, not by who has the file.
- Reloading a window or reconnecting doesn't ask for the password again; opening from the front page does, until #1227.
- Only IPv4 addresses are shown; an IPv6 address or a computer's name can be typed in.
- The system's firewall may ask once whether claudia may be reached. claudia doesn't change it.
- "Connect" tries at once; claudia also tries by itself, as mock 5 says.

Second opinion: Fable, whose points are folded in.
