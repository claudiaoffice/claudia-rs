---
id: D3086
title: "A document's folder holds its file, its saved session, and the program's two files beside them"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: the claudia program (#1041)"
supersedes: []
superseded-by: []
---

# D3086 · A document's folder holds its file, its saved session, and the program's two files beside them

`<data>/documents/<id>/` is one document's folder. `<id>` is made only of ASCII letters, digits, `-` and `_`, so that it
can name no other folder; its form is Taiga #1046's. Inside:

```text
document.jsonl  the document's store, one file (JsonLinesStore, D3087), opened by the document host alone
session         the saved session, beside the file, written by the same store (D3088)
author.toml     the author id (D3082)
openings.toml   the openings not closed cleanly (D3074)
```

The device's replica id for the document (Taiga #1058) lives in this folder too, beside `document.jsonl`, never in it,
and stays behind when the file travels. Whether it is a file of its own or a field of one is for the task that builds
it to decide.

Both files are TOML that names its format first (`format = 1`), with each id as 16 hexadecimal digits, since TOML's
integers stop at 2⁶³: `author = "…"` and `not_closed_cleanly = ["…", …]`. A newer format is refused and the file left
as it is; a file the program did not write is refused, never replaced. Both are written atomically (a temporary file,
flushed, renamed into place, the folder flushed; coding standards §13), as the store writes its own.

`DocumentFolder::open` reads or draws the author id, writing a new one before the store is first made, reads the list,
and draws a new opening id, drawn again should it be on the list. The document host adds its opening to the list
before its first claim (`add_this_opening`, on the disk before it returns) and removes the openings recovery released
(`remove_openings`), as D3074 says. Opening to read adds nothing.

**Notes.** The document's file is the one that travels (#1082); what belongs to this device's openings, the saved
session and the program's two files, stays beside it (D3088), and M9's document file takes its place without touching
them. `.jsonl` says what the file is; M9's encrypted file can take a name of its own. Two files, not one: the author id
is written once, the list often, and the list is what moves into the data folder as M9's recovery token. The atomic
write is a small copy of `claudia-document-file`'s, whose error type is the store's (sharing it: a Taiga item).
Rejected: the store's framed binary format (crate-private, and coupled to the store's kinds); plain lines (no format).
Second opinion (Fable), followed on every point. Taiga #1041. Amended 2026-12-17, in place as it is undecided: `store/`
became the file `document.jsonl` and the `session` beside it (D3087, D3088, Taiga #1098). Agreed with the owner on
2026-12-18 (Taiga #1041). Amended 2026-12-18 with the owner's agreement: the replica id lives in the folder (Taiga
#1058).

Superseded in part, 2026-12-19, by D3110: gone is "its form is Taiga #1046's"; `<id>` is the creating step's dot as
16 lowercase hexadecimal digits, `-`, and the counter in lowercase hexadecimal. What stands: everything else.

Amended, 2026-12-20, by D3183 (the owner's answer to the design skeleton's Q5, 2026-12-18): the folder also holds
`place.toml`, where the author works.

Extended, 2026-12-23, by D3098: `author.toml` also holds the author's `name` in the document, if they gave one.

Superseded in part, 2026-12-23, by D3220: gone is `document.jsonl`, as a document's file is a claudia file in the working
folder; `file.toml` is new. Gone too is that the author id is written before the store is first made: the file is made first.
What stands: everything else.
