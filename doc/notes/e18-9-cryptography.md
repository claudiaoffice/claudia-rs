# E18.9: only the people I choose can read my document

Dec 26, 2026 · agreed with the owner

How the pieces of E18.9 (Taiga #994, tasks #1226 to #1231) fit together. The rules themselves are in the decisions named
here. What the owner agreed in the refinement is in the story's comments.

## Which decision says what

| Decision | What | Tasks |
| --- | --- | --- |
| D3192 | The methods, their version, the crate `claudia-encrypt` | all |
| D3193 | The four parts of a document and when their keys change | #1226, #1231 |
| D3194 | A user's keys, the key slot, password and recovery key | #1226, #1228 |
| D3195 | The one-time code and who confirms it | #1226 |
| D3196 | What of a step is in the clear, and who signs it | #1226 |
| D3197 | The list of people, and removing someone | #1231 |
| D3198 | What someone who may only look gets | #1230 |
| D3187 | Connections between devices | #1229 |
| D3188 | A locked document, and what lies beside the file | #1227 |
| D3260 | When an epoch is usable, and who begins one when none is | #1226 |
| D3261 | The file of an editor who may only look from now on | #1230, #1231 |
| D3262 | A new code for a user who forgot their password | #1228 |

## Who can read what

| | Owner, editor | Viewer | Only has the file | Relay |
| --- | --- | --- | --- | --- |
| Title, description, keywords, app, times, id | yes | yes | yes | yes |
| Number and size of changes | yes | no | yes | yes, and when they come |
| Names, roles | yes | yes | no | no |
| The text as it is now | yes | yes | no | no |
| History, deleted text, chat | yes | no | no | no |

## Ana invites Ben, and later removes him

1. Ana creates "Thesis". Her device makes her keys, the first epoch and the first people record, and shows the recovery key.
2. She invites Ben. The code opens a slot with the invitation's keys.
3. Ben types his name and the code, and chooses a password. His device makes his own keys. He can read and write.
4. Ana's device confirms him, and a new epoch begins. Carol's device now applies what he writes.
5. Ana removes Ben. The record names the last of his steps that counts, and a new epoch begins, sealed for Ana and Carol.
6. Ben's device tells him. He keeps his copy and goes on in it. The others refuse to connect to him for this document.

## What this doesn't protect

- Whoever has the file can try passwords and codes without limit; only Argon2id slows them down.
- Whoever has the file and a user's password can read and write as that user.
- Until an owner's device has confirmed a password change, whoever has a copy and the old password can still write as that
  user. With an old password of an owner, they can also make a password change of their own, and so keep or take rights.
- A user keeps what they have already read.
- An editor who signs two different steps under one dot can make devices differ for good.
- A dishonest editor can show viewers a false text until they are removed.
- Keys sealed with HPKE, and recorded connections, could be opened by a future quantum computer.

## Not checked yet

HPKE with P-384 in `rustls` is checked and can be used: `e18-9-architecture.md`, "The HPKE check".

- Building `aws-lc-rs` on Windows and macOS.
- How long Argon2id takes with 256 MiB on a slow laptop.
- Whether the kernel can count a refused step as inserted and deleted at once, also for tables and pictures (before #1231).

Second opinion: Fable, three times. It found four grave gaps, then 16 points, then eight smaller ones in the revised text.
All are folded into the decisions. The changes after the third round have not been checked again: the opening id of 128 bits
(D3196), and that steps signed with an old password are refused (D3194).
