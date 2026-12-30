# Changelog

Changes to claudia's public interfaces: the protocol between the core and its clients, the protocol between peers and
the document file (CONTRIBUTING rule 5). Newest first.

## Unreleased

### Only the people I choose can read my document (E18.9)

- **Ids of documents are longer** (D3278, #1226): 32 hexadecimal digits before the `-`, not 16, in addresses, the working folder's files, the data folder, and the
  `CharId`, step, branch and `Version` texts of protocol 4, which clients keep opaque.
- **Document file: format 4** (D3278). Documents made before don't open any more, and claudia says that an older version made them.
- **Protocol between devices 1.1** (D3278): opening ids have 16 bytes, and a step's format is 2. A device with 1.0 is refused.
- In protocol 1.1 there is a message *openings* (kind 19), with the records of who opened a document (D3274, D3279). It goes right before the first step, and the first lock entry, of an opening.
  Steps and lock entries are sealed and signed, and one that doesn't fit is passed over; it no longer closes the connection.
- In format 4 of the document file the first line has the document's `id`, and there are lines `opening` and `take-back` (D3279). Steps and lock entries are sealed.
- Format 4 also has a line `cover` in the clear: `title`, `description`, `keywords`, `app`, `created` and `changed` (D3277). There are lines `epoch-keys`, `forget` and `drop`; a `people` line has a
  `hash`, no `id`, and `drop-key-slots` names `slots`, each with what became of its code (D3360).
- **What is in a document is sealed with keys that only its users have** (D3193, D3275, D3360). Whoever finds its file reads the cover and nothing else. In protocol 1.1 *people have* and *people* (kinds 17 and 18) also
  carry the lines with these keys, first.
- **Who can't type for now is told why** (D3276): an edit that waits for new keys is refused with `waits_for_keys`, and the window says so beside the caret. Keys that don't reach a device are asked for again.
- **Where somebody is, what they are typing, and typing left by a crash are sealed too** (D3361). In protocol 1.1 the body of a presence and preview is the opening's record and sealed bytes, in format 2; the message
  *acknowledgement* (kind 6) is gone. `place-<user>.toml` has no names.
- **What nobody of the document wrote is dropped for good** (D3360), and no device sends it again: *people have* names the openings dropped. A locked document takes an opening only once the record is here that begins its epoch.
- Opening a document of a kind this version doesn't know answers `made_by_newer_version` (D3277).
- A code that was used or replaced is told from a wrong one only on a device that had it before; elsewhere claudia says that the code is wrong.
- **A document's name is in its cover, not in its creating step** (D3277). `GET /api/docs` and the files of a document take name and time from there; `modified` is when this device last kept a step.
- `GET /debug/documents/{id}/fingerprint` answers 404 while the document is locked.
- **Protocol between devices 1.0** (D3187, D3272, #1229): everything two devices send each other goes through TLS 1.3, in which each proves its
  device key. The preamble has no random bytes any more, and `hello` and `device hello` no `device`: the id is that of the proved key. The tags
  of documents are made with TLS's exported secret. The 5 seconds for the hello are for TLS too.
- **A claudia of an earlier version is refused**, whichever of the two dials: it is told version 1.0 and ends with the reason "version", and the
  log of the newer one says that the device needs this version too. Both devices have to be updated.
- "A different device answers" at a place's address now rests on the proved key (D3273).
- The log no longer warns that what is sent between devices isn't encrypted.
- In protocol 1.0 a step or lock entry may come before one it follows, if only the one before it in its opening came. *Have* counts what a
  device keeps, delivered or not (D3265, which calls this 0.3).
- Document file: a step or lock entry may stand before one it follows (D3265). An older claudia may call such a file damaged. The format stays 3.
- `met.toml` beside a document may have the list `unjudged` (D3266). An older claudia refuses a `met.toml` that has it.
- Between devices, a step or lock entry with more than 1,024 parents no longer closes the connection. It is kept, passed on and delivered
  nowhere (D3267). The messages are the same.
- `met.toml` may have `let_go_up_to` and `together_once`, and `openings.toml` has `open` while the document is open (D3267). An older
  claudia refuses files that have them.

### Import (E18.10)

- Document file: the creating step of an imported document may set the registers `import-format`, `import-file` and
  `import-losses` (D3247). Older files have none.
- HTTP: `POST /api/imports` takes a Word file, and answers with what will not come along or why it can't be imported. The answer stays
  open for as long as what was read is held (D3254). Its lines are typed in the schema of protocol 4: `FileToImport`, `ImportRefused` and
  `ImportEnded`.
- Protocol 4: a `hello` with `create` takes `import`, the file the new document is made of; the new error code `import_gone`, closing
  with 4400, says that it is not held any more (D3255). Both are additions. Protocol 4 stays 4.0, as it is not released yet (D3006).
- Protocol 4 and document file: a new kind of loss, `earlier-version`, for earlier versions of a text kept inside an OpenDocument file. An older
  claudia tells of it as of a loss that only a newer one knows.
- HTTP: `POST /api/imports` takes OpenDocument texts too. `ImportRefused` has a new reason, `single_xml_file`, with `save_as`, the format that
  helps; `looks_like` can be `spreadsheet` or `presentation` (D3286).

### Export (E18.10)

- Protocol 4: `export_office` makes a Word file of what the window shows and answers with its size and with what it can't hold (`FileToSave`);
  `cancel_export` gives it up. New error codes: `export_failed` and `export_cancelled` (D3256). An `export_office` is answered later than
  requests that came after it.
- Protocol 4: `export_office` makes OpenDocument texts too, with the format `odt`.
- HTTP: `POST /api/exports` gives the file that a window made, by the token of `FileToSave` (`FetchFile`), as long as the window holds it.
- Protocol 4: import and export tell losses and formats with the same types. `ImportLoss`, `ImportLossKind`, `ImportLossEffect` and
  `ImportedFormat` are now `Loss`, `LossKind`, `LossEffect` and `FileFormat`; on the wire nothing changed.

### Printing (E18.10)

- Protocol 4: the device answers `page` and `set_page`, and sends the event `page` when anybody changed it. `PageSetup` has no `paper` any
  more, and `page_numbers` is true or false (D3287). New error codes: `paper_size` and `no_room` (D3288). A new kind of step description:
  `changed_page`.
- Protocol 4: `snapshot` has the document's page, by default with margins of 2.5 cm, no more an inch. It no longer ends the window's typing, so its text can have
  provisional ids (D3289).
- Document file: a step may set the register `page` (D3287). Older files have none.
- The view of a compose is in format 3, with the page (D3288) and ids of openings of 128 bits (D3278). Older ones are refused.

### Sharing a document (E18.14)

- A document opens only for its users, by name and password (D3205, D3206, #1215). Who creates it is its owner. The password needs at
  least 8 characters, with a capital letter, a small letter and a digit. One user can be signed in to a document on a device until
  claudia is started again. Documents without people records don't open.
- Protocol 4: `hello` checks `user` and `password`, and is refused with `unauthorized`, `signed_in_as_another` (with `signed_in`, who),
  `weak_password` or `made_by_older_version`, closing with 4401. The welcome's `user` and `role` come from the document's people. The device
  answers `roster`. The history names users who are away.
- Who wrote on two devices of their own while these were apart is told "You also wrote on another device" (D3207).
- The place a device keeps beside a document may have `also_wrote` in its table `apart` (D3207, issue 1248). An older claudia refuses a
  place that has it.
- HTTP: `GET /api/docs` names the files an older version made in `made_by_older_version`.
- The files a device keeps beside a document (D3206): `author.toml` is gone; `openings.toml` has another form; `met.toml` is new; the
  place and the unfinished typing are kept for each user. The flag `--author-name` is gone, and so is the setting `author_name`: a
  `settings.toml` that still has it is read, and the name passed over.
- Document file, format 3 (D3203): three new kinds of line, `people`, `key-slot` and `drop-key-slots`. A file of format 2 is
  refused, with an error saying that an older version of claudia made it, and left as it is; the working folder passes it over.
  The saved session's file has the same format number. Nothing is converted.
- Protocol between devices 0.2 (D3202, D3203). The preamble ends with 32 random bytes, and ends of different minor versions
  close "version". A hello names its device, and the document by a tag instead of its id. New kinds: device hello, tags,
  offer, offer answer, offer withdrawn, offered document, people have, people; new closing reason: no place. People records and
  key slots travel, before any step.
- **Sending a document** (D3212, #1216). File ▸ Manage ▸ Send Document… offers it to another device by its address, or to a place;
  the person there accepts or declines in any of their windows. Once accepted, the two are places of each other, and what both have
  is kept the same by itself, also after a restart.
- **claudia is reached on the network from the start**, at port 8766 of its IPv4 addresses (D3212). `listen = false` in
  `settings.toml` turns it off; `--listen` wins over the settings.
- **Places on the front page** (D3215, #1217). Each device one has met is in the list, also after a restart, with whether it is online
  and the documents both have. Connect tries at once; the pencil renames the place on this device or changes its address, and removes
  it. The pencil under "This place" renames this device. If a different device answers at a place's address, the page says so and no
  document goes there.
- After the last place that has a document is removed, claudia no longer waits for other devices: what was written apart is in the
  document, and writing goes on in it (D3218, #1246). If it is shared again and both texts came together, whoever removed the place is told.
- Protocol 4: `Branch` may have `together`, for main as somebody else wrote on it while the document was not shared (D3218).
- HTTP: `/api/device/places/{id}`, with `/connect` and `/remove`, and `/api/device/name`; in `/api/device/events`, a place has `state`,
  `other` and `documents`, and no longer `online` (D3215).
- The option `--device` is gone: a document is sent, and places connect by themselves (D3212). A window's `hello` for a document not
  here is refused at once, unless the document is on its way.
- New files in the data folder: `device.toml`, with the device's key and name, and `places.toml` (D3212).
- The listener for devices holds 512 connections by default, no longer 64, and closes the one longest in its hello when there are
  too many of those, of the address that has the most. claudia asks the system for 4,096 open files where it allows fewer. A device that is no place is told "not here" for every document (D3213).
- HTTP: the `WebSocket` `/api/device/events` tells the device's name and address, its places and the offers;
  `POST /api/device/offers` and `/api/device/offers/{number}/{accept,decline,take-back,dismiss}` act on them (D3214).

### A document is a single file (E18.13)

- A document is one claudia file, called as the document is (`Thesis.claudia`), in the working folder: `Documents/Claudia`,
  or the folder `working_folder` names in `settings.toml`; with `--data`, `Claudia` inside that data folder (D3220–D3222,
  #1209). A `.claudia` file put there is a document, whatever it is called. Documents made before are not moved: their `document.jsonl` files stay in the data folder and are not listed.
- The documents follow the working folder while claudia runs (D3225, #1210): a file put there opens, one renamed stays the
  document, one taken out is no longer listed, and one replaced is opened again. Protocol 4: a window's document closes with
  4404 when its file is taken out, and with 4512 when it changed; a hello is refused with `restarted` while it still changes.
- What is written in a copy of a file, in words somebody was typing in as it was made, shows on every device once the copy's
  device met another (D3228, #1211).
- A document with several files in the working folder opens none of them until the person has chosen, unless one is in use
  (D3229, #1212). HTTP: `GET /api/docs/{id}/files` names its files; `POST` there, with `open` and `set_aside`, goes on with one
  and moves the others to the folder `Set aside`; a refusal is 409 with an `error`. Protocol 4: a hello is refused with
  `restarted` until then.
- A window says when the file of its document is deleted or replaced, and stops (D3230, #1213). Protocol 4: the new close code
  4514, final, when another file is in place of the document's; 4512 now only when it was renamed.
- A second `claudia` on the same working folder does not start (D3222).
- A document fetched from another device gets an opening of its own from the start (D3220). Before, it wrote under the
  creator's opening until the next start, so that two different steps could get one id.
- Document file: a compose's text is stored under the name `body`, not `text` (D3111, #1185). Files made before are not
  converted.

### Creating and listing documents (E18.2)

- Protocol 4: `hello` takes `name`, what a new document is called, and the welcome gives `name` beside the id in `doc`
  (D3097). The welcome's `user` is the name typed as the document was created on this device (D3098). A name longer than
  200 characters is refused with `bad_request`.
- `GET /api/docs` lists the device's documents (D3099). A request whose `Origin` names another page is refused with 403,
  whatever it asks for.
- Document file: the creating step may set the register `name` of the document (D3097). Older files have no name.
- `claudia` starts without flags (D3096); `--debug` needs `--data`. The default idle time of a lock session is 2 s (D3118).

### History (E18.2)

- Protocol 4: `log` is built. It gives a line for each step the author's branch shows, and each new one comes as a
  `command` event (D3119). A `limit` outside 1 to 5,000 is refused with `bad_request`.
- Protocol 4: a `LogEntry` and a `command` event say what a step did as `description`, a tagged type with at most 40
  characters of the words, instead of the sentences `label` and `summary`; `LogEntry` has no `kind` any more, and `author`
  null is a person whose name is not known here (D3109).

### Between devices

- A first replica (D3190, D3191, #1062): a program started with `--device` answers a window's `hello` for a document
  it does not have by fetching it from the devices it dials. The welcome waits until a connection has caught up, up to
  10 s, and is otherwise refused with `not_found`; nothing is made on the disk until the document's creating step has
  come, which must be the first step another device sends it. Without `--device`, such a `hello` is refused at once,
  as before. No message or byte of the peer protocol changed.
- Presence and previews (D3162, D3175, D3176, #1061): each device sends its presence, keyed by its opening, and the
  preview of its typing, keyed by its claim, with a growing number and a body of format 1 (D3175): the author's id,
  name and colour, the branch and each window's caret and selection; a preview's place, text and caret. Only the
  latest per key is sent, before any steps; news is passed on to the other connections, never stored. Presence is
  resent every 2 s and forgotten 5 s after it last came or when every connection it came on has closed. Limits: 256
  openings with presence, 64 previews whose claim is not here per connection, 64 KiB per body. Another device's held
  words show while its claim holds on main, placed by its preview, or by the characters it holds in the text's order
  while its preview is not here (D3176).

- Peer protocol 0.1 (D3160–D3165, #1059): a document's devices connect over TCP, one connection per document. Each end
  sends the preamble `claudia\0` with the major and minor version (0, 1), then frames: a `u32` length, big-endian, a
  byte naming the kind and the message in `postcard` 1. Built: hello (the creating step's dot, the program run id, the
  step formats read), have message, steps (sealed as stored), caught up, ping, closing with its reason. Presence and
  previews have their kind bytes and are passed over until #1061. Of two connections between the same two programs for
  a document, both keep the same one and the other closes "twice" (D3161). Limits: a frame 5 MiB, a sealed step 4 MiB,
  1,024 parents, the hello within 5 s; a ping after 1 s without sending, closed after 3 s without a byte.
- Limits on what other devices send (D3163, #1028): a connection whose steps waiting in the causal buffer reach 1,000
  or 16 MiB, or that closes, has them dropped; it is sent a have message again, also after caught up, and its catch-up
  offers them again (D3166). A step that waited is passed on to every connection but the one that brought it. No
  message or byte changed.
- The program listens for devices on `127.0.0.1:8766`, or the address `--listen` names, with a warning in its log
  when other machines can reach it, and logs `listening for devices address=…` after the browser's line. Each document
  dials every `--device` address and dials again when its connection closes (D3164), from the moment it opens: a
  document created while the program runs too, without a restart (#1132). A connection kept after the
  hellos logs `connected to another device document=… program_run=…`, in the span `device{address=…}` that names the
  other end's address, as do the connection's other lines.
- The listener for devices holds at most 64 connections, 8 of them in their hello (D3186, #1131); both are settings
  in `[listener_for_devices]` of the settings file, `open` and `in_hello`. A connection over either is sent the
  preamble and the closing "limit", and dropped; the log says `a connection from another device was refused` with
  its address and the cap. No message or byte changed.
- What a device types goes to its connections: a lock session's result, and a step of its own, are sent live, sealed
  as stored, also when closing the document ends the session (#1059 with #1044).
- Lock entries and acknowledgements travel (D3167, #1060). Kind 4, locks: `{ entries: Vec<{ id, bytes }>, floor }`,
  each entry sealed as stored; kind 6, acknowledgement: `{ replica: [u8; 8], steps, locks }`. Catch-up sends the lock
  entries the other lacks and every acknowledgement kept after the last part of steps and before caught up; a have
  message's lock version vector is that of the entries delivered. Claims and releases go live to every connection, and
  entries that wait count in the buffer share. A device's acknowledgement is keyed by its replica id, 8 random bytes
  kept in `<data>/documents/<id>/replica.toml` (format 1), sent after the other's caught up and after a release, at
  most every 5 s, and passed on as it came; no floor is sent and nothing is pruned. Protocol 4's `waiting`,
  `released` and `other_waited` now come from another device's claims.
- Offline and back (D3180–D3184, #1063). A device whose document met another counts itself apart 1 s after its last
  caught-up connection went, and types on an offline branch whose sessions claim nothing. When a connection catches
  up again the two ends decide on its two first have messages: if only one wrote while apart, its offline branch is
  merged into main; if both wrote, each stays on its branch, unmerged, and is told. No message or byte changed.
  `<data>/documents/<id>/place.toml` (format 1) keeps where the author works: their branch, whether the device is
  apart and from where, whether the document ever met another device, and the branches others wrote while apart.

### The claudia program

- The program `claudia` (crate `claudia-server`, D3080) keeps a data folder, locked by `<data>/lock` while it runs
  (D3084): `<data>/settings.toml`, format 1, holds the lock times, the radius and the author's name (D3085);
  `<data>/documents/<id>/` holds one document: its file `document.jsonl` (file format 2, D3087), its saved session in
  `session` beside it (D3088), its author id in `author.toml` and the openings not closed cleanly in `openings.toml`,
  both format 1 (D3082, D3074, D3086). A file of a newer format is refused and left as it is.
- It serves on 127.0.0.1, port 8765 by default: the web build at `/`, and each window's `WebSocket` at
  `/api/docs/{id}/ws` (#1042), which speaks protocol 4: the `hello` within 5 s (another or no protocol refused with
  4426 before anything else; the password ignored, the welcome's `user` the device's author, `create: true` making a
  new document whose id the welcome's `doc` names, D3105); the methods `ping`, `replace_text`, `look`, `presence`,
  `paragraphs`, `snapshot` and `branches` (#1063), every other method of protocol 4 refused with `not_in_this_build`, an unknown one with
  `unknown_method`, the events a request caused before its answer (D3106); and the close codes of D3104: 4400 a bad
  hello, 4404 no such document, 4408 no hello in time, 4426 another protocol, 4512 the document host ended, 4513 the
  document closed until claudia restarts, 1011 a window that fell behind, 1001 claudia stops.
- A document's folder is named by its id (D3110, #1046): the dot of its creating step, as 16 lowercase hexadecimal
  digits of the opening, `-`, and the counter in lowercase hexadecimal, as `3f9a0c1d2e4b5a69-1`. Every other string is
  refused as an id, and a folder named otherwise is passed over. A new document's creating step holds the first
  paragraph break of the text `text` (D3111). A document whose file holds another creating step than its folder's
  name says is refused, as is one whose create did not finish: a file with no step whose folder lists the id's opening as
  not closed cleanly (D3112).
- With `--debug` it also serves `GET /debug/documents/{id}/fingerprint`, each open document's fingerprint in JSON for
  the end-to-end tests (version 1 of main's part, D3100, D3101); without it, nothing under `/debug` is served.
- Every request is refused with 403 unless its `Host` header is `127.0.0.1:<port>` or `localhost:<port>` of the
  listener it came to (the port left out only at 80), and a `WebSocket` also unless its `Origin` is `http://` and one
  of those, or it names none (D3101, #1195). A page served by another program, such as `nuxt dev` with `?server=`,
  can no longer open a window's `WebSocket`.

### Steps and the document file

- A step or lock entry of more than 4 MiB sealed or with more than 1,024 parents is never made (D3163, D3078, #1028):
  the kernel's `MakeError`, `UndoError`, `EndError` and `RecoverError` gain `Limit(OverLimit)`, and
  `claudia_core::storage` holds the limits `SEALED_LIMIT` and `PARENTS_LIMIT`. `Replica::is_waiting`,
  `drop_waiting`, `is_lock_waiting` and `drop_waiting_locks` drop what waits by id. Steps and files are unchanged.
- Saved session format 3 (D3079, #1140): the saved lock session keeps each undo and redo unit as the slot splices that
  take the locked text back, not as a copy of it, so a session that typed a paste of 32,767 characters of words saves
  233 KB, not 563 MB. Format 2 is no longer read: recovering such a session fails as an older format, and the session
  stays. None was stored outside development. Steps, lock entries and the file format are unchanged.
- Saved session format 2 (D3126, #1052): the saved lock session (D3067) has a format of its own, apart from the steps'
  (`SESSION_FORMAT`, its first byte). Format 2 names each character typed in it by a local number and keeps the next
  number, so that the typing window can name those characters while the session lives (D3120). Format 1, the steps'
  format before, is no longer read: recovering such a session fails as an older format (`UnsealError::OlderFormat`),
  told apart from a newer one, and the session stays. None was stored outside development. Steps, lock entries and the
  file format are unchanged.
- File format 2 (D3087, #1098): a document's store is one file of JSON Lines, unencrypted, readable with `jq`. The
  first line is `{"claudia":2,"kind":"document-store"}`; each other line is one record, its type `t` first: `step`
  and `lock` (`id` as `{"o":"<16 hex>","n":<counter>}`, sealed bytes in `b`), `prune` (`ids`, and the lock stream's
  `floor`) or `blob` (`address` as 64 hex digits, `b`), base64 with padding. Every line ends in
  `,"crc":"<8 hex>"}`, the CRC-32C of its bytes before `,"crc"`. Steps stay sealed in step format 1, so `jq` shows the
  file's structure, not a step's content. A torn last line is passed over and cut off at the next write; a damaged
  line with any line after it is refused; a file another store in the program has open is refused; a newer format is refused and the file left as it is; an unknown type or
  field is refused. Dead lines (pruned lock entries) are compacted at opening. The saved session is not in the file:
  `session` beside it holds `{"claudia":2,"kind":"saved-session","b":"<base64>"}` (D3088). It replaces file format 1,
  the plain-file store's folder (D3053), which is removed; no migration, as nothing was stored in it to keep.

- The id in every dot names one opening of a replica, drawn anew each time it is opened and never used again (D3074,
  #1087), not one device in one document (D3024). Its encoding is unchanged, 8 bytes, so step format 1 and file
  format 1 stay; a version vector gains an entry per opening that made a change. The kernel's `DeviceId` is
  `OpeningId`.
- Step format 1 (D3052): a sealed step is one byte naming its format, then the step encoded with `postcard`. Until
  M9 sealing is the identity (D3025). A newer format is refused. A step names the branch it was made on by a dot, main
  included: a document's first step, its creating step, comes after nothing and names main by its own id (D3055,
  #1021; amended a second time, `branch` was an optional dot with none for main), and deleting ids from an id list is
  a primitive of its own, apart from deleting characters (D3058). Reviving the characters or ids of a delete, which an
  undo does, are primitives of their own, and a step names the step it undoes (D3031, D3059).
- Lock claims and releases (P2P design, decisions 22–25; #1014): a stream of `LockEntry`s beside the steps, sealed in
  step format 1 and passed between peers; a document's store keeps them, the floor of the entries pruned, and the
  draft of a lock session. In the plain-file store: `locks/`, `lock-floor` and `draft`, framed as every file is. Steps
  are unchanged.
- File format 1 of the unencrypted store of development (D3053): a document is a folder with one file per step,
  numbered in the order appended, and one per blob; every file names its kind, its format and its length. A newer
  format is refused and the file left as it is. No migration: nothing was stored before.

### Protocol 4

- Offline and back (D3184, #1063): the welcome's `connected` and `apart`, and the `connected` event, now say what the
  device knows (D3164, D3181). `offline_branch` is sent when both devices wrote while apart, and again once the
  other's presence names its author; its branch is of kind `main`, by main's own id, when the other wrote on main.
  `branches` is served: `main`, active unless the author is on a branch of their own, that branch active, then each
  branch others wrote while apart, as `offline_branch` names it; a window asks for it after each welcome, so that its
  notes survive a reload. No schema changed.
- Whose lock a refusal names (D3177, #1061): a `locked` error carries `own_window`, true for the device's author in
  another window, and `held_by`, the holder's name: the author's for their own other window, another device's
  person's from their presence, left out where they cannot be named. Before, `held_by` was always left out.
- Other devices in `people`, `held` and `previews` (#1061): another device's carets come in `people`, its held words
  in `held` and its previews in `previews`, with `own_window` false and `user` the name its presence carries, or null
  until that has come. A caret's id is the number the device names that window by (D3178), a held words' and a
  preview's the claim's dot.
- Who is here, other devices (D3178, #1061): each window of another device on the device's branch is a `Person` in
  the welcome's `people` and comes and goes with the `joined` and `left` events, with the name and colour its presence
  carries; its `id` is a number from 2^31 up that the device gives it, the id its caret has in `people`. A device's
  presence lists every window attached, also one that shows no caret.

- Presence between a device's own windows (D3107, #1047): new events `held { items }` and `people { items }`, each the
  window's whole set now, sent when it changed, `[]` for none. A `HeldWords` item is `{ id, user, own_window, after,
  char_range }`, its id `~k` as the preview of that session's; a window is never sent its own lock. A `WindowPlace`
  item is `{ id, user, own_window, caret: { after } | null, selection }`, its id the connection's, by real ids only.
  `user` is a name, null only where it is not known (as in `other_waited`); `own_window` marks the device's author
  in another window, whose name `user` then is. They follow the welcome, whose `presence` stays empty. The `released`
  event is sent to the window whose result waited, once it is let through.
- Previews as one set (D3133, #1054): the new event `previews { items: Preview[] }` gives every preview the window is
  to show now and replaces the set it showed; `[]` = none. A `Preview` is `id` (opaque), `user` (null: not known here,
  as in D3130), `own_window` (typed in the device's other window, by its author, then named), `after`,
  `char_range` (now nullable), `text` and `caret` (Unicode scalar values). It replaces
  `PreviewData` and the ephemeral kind `preview`, which are gone. The typing window is not sent its own session's
  preview. At a release `previews` comes before the `text` event with the real characters. The ephemeral kind `typing`
  is typed as `{ on: boolean }`.
- For the first P2P cut (#1053): characters typed in a lock session have provisional ids, `["~k", n]` (D3120). The
  event `named { series, ids }` tells the typing window what they became; a provisional id the core cannot resolve is
  `not_found`. `replace_text`'s `after` may be null, for the head of the text, and its answer's `cursor` is then null
  when nothing was put in (D3122); the `insert` and `paragraph` text events' `after` may be null too. `PreviewData`
  gains `after` and `caret`, counted in Unicode scalar values (D3120, D3123). New events
  `connected { connected, apart }` (D3164, D3129) and `other_waited { step, user }`, and the welcome's `connected`
  and `apart`. The `text` event's data is now one change, `{ cause?, operations: TextEvent[] }`, with the request's
  id as `cause` (D3127; breaking). The `waiting` event's `region` and `held_by` may be null, and a step or branch id
  is its dot as a document's id writes one, `<16 hex>-<hex counter>` (D3130). Error codes are typed,
  `ErrorCode` and `ProtocolError`, with the new `not_in_this_build` (D3128). Protocol 4 stays 4.0, since nobody
  speaks it yet.
- A range of characters is a `CharRange`, not a `Span`, since the glossary avoids "span" (D3136, #1124). Six JSON field
  names change: `span` is `char_range` in `Proposal`, `propose`, a `languages` event's mark and `PreviewData`, and
  `spans` is `char_ranges` in `set_words_language` and the `delete` event. Protocol 4 stays 4.0, since nobody speaks it
  yet.
- "Run" keeps only the glossary's reading (D3135, #1113): `TextRun` is `TextChunk`, and three JSON field names change:
  `TextParagraph.runs` is `chunks`, the insert event's `run` is `chunk`, and a chunk's `run` is `series`, a
  character id's id series (`CharId = [series, counter]`). Protocol 4 stays 4.0, since nobody speaks it yet.
- The types of protocol 4 are Rust types in `claudia-protocol` (D3014): the handshake, the 19 methods and 12 events of
  M2 and the 21 methods and 4 events of M3, as `doc/protocol/protocol-4.md` part 3 designs them. They derive the
  schema `doc/protocol/protocol-4.schema.json`, from which the web's `protocol-4.generated.ts` is generated (D3015).
  No core speaks it yet; the Python server speaks protocol 3.
