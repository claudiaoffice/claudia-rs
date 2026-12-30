---
id: D3229
title: "A document with several files asks on opening which one to go on with; the others are set aside"
status: current
applies-to: all
date: 2026-12-24
round: "E18.13 A document is a single file on a device (Taiga #1205, #1212)"
supersedes: []
superseded-by: []
---

# D3229 · A document with several files asks on opening which one to go on with; the others are set aside

A person can copy a claudia file within the working folder, once or ten times. The front page lists the document once and says
nothing of it. When the person opens the document, a dialog says how many files it has and asks: merge them, which is not built
yet, or go on with one. Cancel changes nothing.

- **The file in use** is the one `file.toml` names (D3220). claudia goes on working on it, and the dialog has it chosen.
- **None in use.** When `file.toml` names none of several files, the document is *undecided*: no document host opens it, no file of
  it is written to, and nothing is exchanged with other devices. A window's hello is refused with `restarted`, so that it tries
  again; another device is told "not here", and is dialled at once when a file was chosen. It is not fetched from another device
  either. In the dialog nothing is chosen. The same holds when the file in use is taken away and several others stay; its windows are
  told that it is gone. A file still
  being copied counts among the several, so that the first of ten to arrive whole is not taken.
- **What the dialog says of a file**, its name and when its last step was made, is read from the file without writing to it. A copy's
  own time says when it was copied, not when somebody last wrote in it.
- **Opened first, then moved.** The file chosen is read whole and opened by its document host. Only then are the others moved, and
  only those the dialog named: one that came meanwhile stays, and is asked about the next time. A file that cannot be opened is
  said, no file was moved, and claudia goes on with the one it used before.
- **Set aside.** The others go to the folder `Set aside` in the working folder, which claudia does not look into. A name taken
  there is numbered (D3221), never written over (D3223). One that cannot be moved is said; the document is then not shown, and
  can be opened again. The name is first taken by an empty file, which a crash at that moment leaves there.
- **Another file than the one in use** is refused while a window of this device has the document open. What is kept beside the file
  is made to fit the new one, as when a person replaces the file by hand (D3227, D3228).

The web UI asks over HTTP, beside the list of documents (D3099): `GET /api/docs/{id}/files` names the files, and `POST` to the same
address takes the one to open and the ones to set aside.

**Notes.** Amends D3220, by which the first file by name was taken when none was in use. Agreed by the owner on 2026-12-24, with the
mock (`design/connection-indicator.penpot`, "Several files"). *Rejected:* marking the conflict on the front page, which spread one
question over three places and asked it before it mattered; and leaving the files where they are, so that the question comes back
at each opening. *Later:* with passwords (M9), only the files that open with the person's name and password are offered, and the
others stay where they are (`doc/open-points.md`). *Limit:* steps that only the file set aside has come back when another device
that has them connects, as after a backup is put back.

Changed in part by D3277 (2026-12-30): what the dialog says of a file comes from the cover in it.
