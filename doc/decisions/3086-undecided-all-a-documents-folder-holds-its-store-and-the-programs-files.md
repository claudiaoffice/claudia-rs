---
id: D3086
title: "A document's folder holds its store in a folder of its own, and the program's two files beside it"
status: undecided
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: the claudia program (#1041)"
supersedes: []
superseded-by: []
---

# D3086 · A document's folder holds its store in a folder of its own, and the program's two files beside it

`<data>/documents/<id>/` is one document's folder. `<id>` is made only of ASCII letters, digits, `-` and `_`, so that it
can name no other folder; its form is Taiga #1046's. Inside:

```text
store/          the document's store (PlainFileStore, D3053), opened by the document host alone
author.toml     the author id (D3082)
openings.toml   the openings not closed cleanly (D3074)
```

Both files are TOML that names its format first (`format = 1`), with each id as 16 hexadecimal digits, since TOML's
integers stop at 2⁶³: `author = "…"` and `not_closed_cleanly = ["…", …]`. A newer format is refused and the file left
as it is; a file the program did not write is refused, never replaced. Both are written atomically (a temporary file,
flushed, renamed into place, the folder flushed; coding standards §13), as the store writes its own.

`DocumentFolder::open` reads or draws the author id, writing a new one before the store is first made, reads the list,
and draws a new opening id, drawn again should it be on the list. The document host adds its opening to the list
before its first claim (`add_this_opening`, on the disk before it returns) and removes the openings recovery released
(`remove_openings`), as D3074 says. Opening to read adds nothing.

**Notes.** The store in a folder of its own keeps its names apart from the program's, and lets M9's document file take
its place without touching the program's files. Two files, not one: the author id is written once, the list often,
and the list is what moves into the data folder as M9's recovery token. The atomic write is a small copy of
`claudia-document-file`'s, whose error type is the store's (sharing it: a Taiga item). Rejected: the store's framed
binary format (crate-private, and coupled to the store's kinds); plain lines (no format). Second opinion (Fable),
followed on every point. Taiga #1041. Undecided until the owner confirms it.
