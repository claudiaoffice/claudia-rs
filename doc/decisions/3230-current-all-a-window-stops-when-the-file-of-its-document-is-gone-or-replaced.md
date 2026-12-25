---
id: D3230
title: "A window stops when the file of its document is gone or replaced, and says which"
status: current
applies-to: all
date: 2026-12-25
round: "E18.13 A document is a single file on a device (Taiga #1205, #1213)"
supersedes: []
superseded-by: []
---

# D3230 · A window stops when the file of its document is gone or replaced, and says which

A person can delete, replace or rename the file of a document that is open. Its window tells the three apart:

| What happened | The window's socket closes with | What the person sees |
| --- | --- | --- |
| Deleted, or moved out of the working folder | 4404, final | "The file of “Thesis” is gone" |
| Another file is in its place, or another program wrote in it | 4514, final | "The file of “Thesis” was replaced" |
| Renamed within the working folder | 4512, connects again | Nothing: typing goes on |

- **Nothing of a new file is shown unasked.** Before, a window connected again by itself and showed the new file without a word.
  Now it stops with the text it had. *Open the new file* connects the same window again. It is offered only when claudia works on
  a file of the same document, which the window asks over HTTP (`GET /api/docs/{id}/files`, D3229).
- **Copy the text.** The window may hold the last copy of the text, so it gives all of it as plain text, with what was typed last.
  For the same reason the focus goes to the screen, not to a button that somebody still typing would press.
- **Nothing typed into the old file goes into the new one.** What the device had not answered is dropped as the new file opens.
- **What the file at a path is** the store says, which has its own file open: its own, as it left it; another, or its own after
  somebody wrote in it; or nothing (`FileAt`). So a renamed file is known by itself, whatever its name, length or time.
- **On Windows** the store now asks the system which file it is too, by the crate `winapi-util`, as the standard library cannot yet.
  A replaced file that has the same length and ending is noticed there as well.
- **Typing finds it before a look does.** The write is refused (D3223). If another file is there, the window is told so at once. If
  nothing is there, the file may just be renamed: the window connects again, is asked to wait, and is told once a look knows.
- **A copy lies beside a deleted file.** The window is told that its file is gone, though the document then goes on with the copy
  (D3225).

**Notes.** Amends D3225, by which a window of a changed file connected again by itself, and D3104, which it gives the code 4514: a
new code outside 4400–4513, which D3005 fixes. Amends D3223 on Windows. The owner agreed on 2026-12-25 to the mock
(`design/connection-indicator.penpot`, "Lost file"). *Why 4404 stays for a deleted file:* it already means that the document is not
here, and a window that was open knows by itself that it was. *Rejected:* `same-file` in place of `winapi-util`, which is built on
it and says no more. *Limits:* a window that comes back by itself is not told that the file was replaced: when claudia was stopped
meanwhile, or when the file was deleted and another put there within about two seconds as the person typed. Its text is then the new
file's (`doc/open-points.md`).
