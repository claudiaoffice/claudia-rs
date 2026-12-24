---
id: D3222
title: "The working folder is `Documents/Claudia` unless the settings name another, and one program locks it"
status: current
applies-to: all
date: 2026-12-23
round: "E18.13 A document is a single file on a device (Taiga #1205, #1209)"
supersedes: []
superseded-by: []
---

# D3222 · The working folder is `Documents/Claudia` unless the settings name another, and one program locks it

Where the documents are:

1. the folder `working_folder` names in `settings.toml` (D3085), if it names one: a whole path, or claudia does not start and
   says why (`~` is not a whole path);
2. else, with `--data`, `Claudia` inside that data folder, so that a trial never touches a person's own documents;
3. else `Claudia` in the folder the system calls the person's documents: `Dokumente/Claudia` on a German Linux.

The folder is made when it is missing; if it cannot be made, claudia does not start. The settings are read at the start.
Naming another folder moves no document: the front page then lists what is in the new one.

A program locks the working folder as it locks its data folder (D3084), with the hidden file `.claudia-lock` in it, which
is never deleted. A second program on the folder, with whatever data folder, does not start and says why.

**Notes.** Agreed by the owner with `doc/notes/e18-13-architecture.md` on 2026-12-23. Adds to D3084, D3085 and D3096, which
stand. The system's folder comes from the `dirs` crate, since it depends on the language and on what the person set. A folder
that OneDrive or Syncthing keeps in step is not supported yet: such a program replaces files.
