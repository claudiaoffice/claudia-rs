---
id: D3225
title: "The documents follow the files in the working folder while claudia runs"
status: current
applies-to: all
date: 2026-12-23
round: "E18.13 A document is a single file on a device (Taiga #1205, #1210)"
supersedes: []
superseded-by: []
---

# D3225 · The documents follow the files in the working folder while claudia runs

claudia looks at the working folder every two seconds, and whenever the front page asks for its list, which it does every
three seconds while a person sees it. No service of the system that reports changes is used.

- **A file counts once it settled**: it stayed the same for a second and ends with a whole line. One cut short within a line
  counts after ten seconds: it may be a copy that stalled, or a whole copy made as somebody typed. At claudia's start every
  file counts at once. "The same" is by length, time changed and, on Linux and macOS, the file itself.
- **A file that comes** is opened as at the start, and the diallers are told of its document.
- **A file that changed.** At each look every document host is asked whether its file is where it was, as it left it: also when the
  file looks as it did, as a backup that keeps its time can look like the file before the last typing. One that a look misses
  is not asked about. If the file is not as it was, the document host ends, its unfinished typing saved as after a crash, and the document is opened again from what is there. Its
  windows close with 4512 and connect again by themselves; until the file settled, they are refused with `restarted`, and other
  devices with "stopping", after which they dial again at once.
- **A file renamed**, the same in all of the above under another name, needs not settle: its document opens again at once. Where the
  system does not say which file it is, as on Windows, a copy that lay there at the look before is none, though it looks the same.
- **A file taken out** is gone once no look has found it for a second, as a rename under way can hide it from one, and looks can
  follow each other closely. Only then is a copy of it that lies beside it taken for the document. Its windows
  close with 4404, which is final. For five seconds a window's hello for it is refused rather than fetching it from another
  device (D3190). When the file is put back, a dialler that waits because the document was not here dials at once.
- **A first replica that waits** (D3190) for a document whose file is put into the folder ends, and its windows are answered from the
  file. This holds up to the moment its creating step comes: the folder is looked at once more, before anything kept here for the
  document is dropped.
- **A document host that finds the change before a look does**, as its write is refused, ends too. What is there then may be half a
  copy, so windows wait until a look has found the file settled.
- **A document that could not be opened** is tried again once its file changed.

When the folder cannot be read, every document stays as it is.

**Notes.** Amends D3093: a document whose write was refused because somebody else changed its file (D3223) opens again without a
restart. Nothing was written then, so the reason for D3093, a failed line the system may still hold, does not apply. A flush
that failed still closes the document until the restart, whatever else happened to the file. *Why looking, not a service that
reports changes:* those differ on each system, miss changes on network drives, and a look would still be needed after them.
What a window says when its file is gone or was replaced is D3230, which amends this: the windows of a changed file close with
4514 and do not connect again by themselves. The store's check leaves a moment before each write in which the file can still change (D3223). Second opinion
(Fable), taken in: a stalled copy, a window that would fetch back what was taken out, and diallers waiting 30 s after a rename.
Follows `doc/notes/e18-13-architecture.md`, agreed by the owner on 2026-12-23.

Proposed to be superseded in part, 2026-12-27, by D3212, not yet agreed: the five seconds after a file was taken out go. A window's
`hello` never fetches a document any more, only a person who accepts an offer does.
