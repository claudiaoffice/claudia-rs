---
id: D3220
title: "A document is one claudia file in the working folder; what is only this device's stays in the data folder"
status: current
applies-to: all
date: 2026-12-23
round: "E18.13 A document is a single file on a device (Taiga #1205, #1209)"
supersedes: []
superseded-by: []
---

# D3220 · A document is one claudia file in the working folder; what is only this device's stays in the data folder

A document is one file, `Thesis.claudia`, directly in the working folder (D3222), in the store's format (D3087). A
person can copy it, back it up and pass it on. Its id is read from its first step, the creating step (D3055, D3110),
never from its name, so a renamed file is the same document. A `.claudia` file without a step, or one that is no store, is
passed over and said in the log; so are folders inside the working folder.

What belongs only to this device stays in `<data>/documents/<id>/`, beside one more file:

```text
file.toml       format = 1, name = "Thesis.claudia": the file this device last worked on; last_step (D3227)
session         the saved session (D3088)
author.toml     the author id (D3082) and name (D3098)
openings.toml   the openings not closed cleanly (D3074)
place.toml      where the author works (D3183)
replica.toml    the device's replica id (Taiga #1058)
```

- **Two files of one document.** The one `file.toml` names goes on; when it names neither, the first by name. The log says
  that there are two. The front page shows the conflict with Taiga #1212.
- **A document fetched again.** When its file is gone and the document comes from another device (D3190), what fits only the
  file before is removed: `session`, `place.toml`, `replica.toml` and `file.toml`, which is written anew. The author stays, and so does the list of openings, but
  for the one that made the creating step. A file that is there but cannot be read is not gone: the document is refused.
  claudia looks at the working folder again before it fetches, so that a file put back is not fetched beside.
- **An opening of its own.** A document fetched from another device is opened under a new opening of this device's, as any
  document is (D3074), never under the one its creating step names.

**Notes.** Agreed by the owner with the architecture note `doc/notes/e18-13-architecture.md` on 2026-12-23. Supersedes
D3086 in part and D3112 in part: `document.jsonl` is gone, and the document's folder is no longer the place of the document.
The device's files are apart so that a copy never carries them. The last point corrects a fault: a fetched document was
opened under its creator's opening id until the program was next started, so two devices could give two steps one id.
