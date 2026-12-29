---
id: D3206
title: "A document is locked until a user signs in; what a device keeps for a user is theirs alone"
status: current
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: who opens a document (Taiga #1204, #1215)"
supersedes: []
superseded-by: []
---

# D3206 · A document is locked until a user signs in; what a device keeps for a user is theirs alone

How D3188 and D3194 are built before anything is encrypted.

**Locked.** A document host starts locked. It takes in, stores and passes on steps, lock entries, people records, key slots, and
others' presence and acknowledgements, and answers the front page's list. It makes nothing: no step, claim, release,
acknowledgement or presence, and it doesn't go apart.

**Signing in.** A window's hello carries name and password. They are tried on the document's key slots, one try at a time in the whole
program, as Argon2id takes 256 MiB. The slot says who they are; its keys must be those the people records name. A wrong name, a wrong
password and somebody who is no user get the same answer. The first sign-in unlocks the document, in this order: the opening is noted
as this user's, what their crashed openings left is recovered (D3095), they go on where they worked, and a meeting with other devices
that came before is decided (D3207).

**Until the program stops,** the document stays unlocked for this user, also when its document host is started again, as when the file
was renamed. The same name and password are recognised without Argon2id, by an HMAC under a key drawn for the run and kept only in
memory. Somebody else, with the right password, is told who has opened the document.

**A new password** has at least 8 characters, with a capital letter, a small letter and a digit; the device checks it. A document
can't be created without a name.

**A user is one author on all their devices** (D3082). So the device keeps which openings were made on it, and by whom. Only claims of
this user's earlier openings *here* are released as nobody's; what they hold on another device stays held. Their words that wait behind
somebody's claim show as theirs on all their devices.

**Beside the document** (D3086), in its folder:

| File | What | Whose |
| --- | --- | --- |
| `openings.toml` | The openings made here: whose, and whether running, crashed or closed; of those closed, the last 1,000 | the device's |
| `met.toml` | Whether the document met another device or came as a file (D3181, D3226, D3228), and what is left to do about it once somebody signs in | the device's |
| `file.toml`, `replica.toml` | as before | the device's |
| `place-<user>.toml` | Where the user works (D3183) | the user's |
| `session-<user>` | Their unfinished typing (D3088) | the user's |

`author.toml` is gone: the id and the name come from the people records. So do the names of users who are away. The settings'
`author_name` and `--author-name` are gone; a `settings.toml` that still has `author_name` is read, and the name passed over.

**A document without people records** is said to be made by an older version.

**Notes.** *Example, whose:* Ana's claudia crashes while she types, and Ben signs in there next. Before, her unfinished words would have
become his. *Example, two devices:* Ana types on her desktop and signs in on her laptop. Before, the laptop would have let go of the
words she holds on the desktop. Changes D3086, D3088, D3095, D3098 and D3183 in these points, and D3105, whose hello didn't read the
password. Second opinion: Fable.
Agreed with the owner on 2026-12-27.

Extended by D3266 (2026-12-29): `met.toml` may have the list `unjudged`.
