# E18.13: a document is a single file on a device

Dec 23, 2026 · agreed by the owner

The story: Ana creates "Thesis" and finds exactly one file for it, `Thesis.claudia`, in `Documents/Claudia`. She can
copy it, back it up and pass it on. The scenarios are in `doc/specs/e18-13/one-file.feature`.

What the owner agreed in the refinement is in the story's comments (Taiga #1205) and is not repeated here.

## Today and after

| | Today | After |
| --- | --- | --- |
| The document | `<data>/documents/<id>/document.jsonl` | `<working folder>/Thesis.claudia`, the same format (D3087) |
| What belongs to this device only: author, openings, place, replica id, unfinished typing | beside it, in `<data>/documents/<id>/` | stays there, with one more file, `file.toml` |
| How claudia knows a document's id | the folder's name | the first step in the file, its creating step (D3055, D3110) |
| Which documents there are | the folders in the data folder | the `.claudia` files in the working folder |

The file's format does not change, so nothing in the kernel or the protocol between devices does either.

## What goes where

```mermaid
classDiagram
  direction LR
  class WorkingFolder["claudia-server: WorkingFolder (new)"]
  class FileNames["claudia-server: file names (new)"]
  class DataFolder["claudia-server: DataFolder"]
  class DocumentFolder["claudia-server: DocumentFolder"]
  class Documents["claudia-server: Documents"]
  class DocumentHost["claudia-server: DocumentHost"]
  class JsonLinesStore["claudia-document-file: JsonLinesStore"]
  Documents --> DataFolder
  DataFolder --> WorkingFolder : which files, which documents
  Documents --> DocumentHost : one per document
  WorkingFolder --> FileNames : a free name for "Thesis"
  DataFolder --> DocumentFolder : this device's part
  DocumentHost --> DocumentFolder : author, openings, place
  DocumentHost --> JsonLinesStore : the claudia file
```

- **`WorkingFolder`** is the only code that lists the folder. It says which claudia files there are, each with its
  document's id, and what changed since it last looked: come, gone, renamed, replaced. It opens no document.
- **File names** turn a document's name into a file name every system accepts: characters no system takes become `-`,
  names Windows reserves are avoided, long names are cut. "Taken" ignores capitals on every system, so that a folder can
  move between them (#1188). A file is made only if none has the name, never over another.
- **`DocumentFolder`** keeps what is this device's. `file.toml` is new: the name of the file this device last worked on,
  which says which of several files is in use (D3229), and lets a half-made document be recognised (#1126). It is
  written before the claudia file is made.
- **`JsonLinesStore`** gets a call of its own for making a file, which fails if the name is taken; opening a missing file
  fails too. Today opening makes it, so a deleted document would come back empty. Before each write the store checks that
  the file is as long as it left it and still ends in its last line, and on Linux and macOS that the name still leads to
  the same file. If not, it writes nothing and cuts nothing off.
- **`Documents`** starts and stops document hosts as files come and go.

## How claudia notices a file

It looks at the folder every 2 seconds and when the front page asks for the list. A new file counts once it has stayed the
same between two looks, so a file still being copied is not opened half-way. Looking works the same on every system and on
network drives, and needs no new dependency; the systems' own change notices do not.

The check before a write leaves a moment in which a file can still go away. A line written then is lost with the file;
the window says that the file is gone within 2 seconds.

## Two claudias on one working folder

Two programs with different data folders could be set to the same working folder, and would damage each other's files. So
claudia locks the working folder as it locks its data folder (D3084), with a hidden file `.claudia-lock` in it. It is the
only other file claudia keeps there. For a moment while it tidies a file at the start, there is also `Thesis.claudia.tmp`.

## A file that comes from elsewhere

**It counts as shared from the start.** A file this device has nothing of its own for came from another device, or from a
backup. claudia can't know whether somebody else goes on writing in the original. So it treats the document as one that has
met another device (D3181): with no other device connected, Ben types on his own offline branch, and when he and Ana meet
and both have written, nothing is mixed without asking (D3180). Without this, both would write on main, and their words
would be mixed when they meet.

*What Ben sees:* the bar "Not connected" in that document, as long as no other device is there.

**Words held in the copy (#1100).** On his offline branch, Ana's hold on her passage doesn't count, so Ben can edit it and
sees what he writes. Her hold matters again when his branch is merged into main. So once this device has caught up with
another for the first time, it releases the claims that were in the file when it came and that nobody present holds. The
kernel takes a release from anyone, and of two releases of one claim every device counts the same one (D3070), so all
devices judge alike. Claims of documents that were not copied keep today's rules.

## A file that goes back in time

After a backup is put back, what this device keeps beside the file can be newer than the file. As the document opens:

- **Where the author works** (`place.toml`) names a branch the file lacks: back to main, as a document that has met others.
- **Unfinished typing** that doesn't fit the file is lost. It was typed after the backup was made.
- **Claims of this device's earlier openings** may come back from other devices. They are released when they do; today
  they would stay held for good.
- **The replica id** is drawn anew, since the old one vouched for steps the file no longer has.

## Seams that change

| Seam | Change | Decisions it touches |
| ---- | ------ | -------------------- |
| Document file | Its name and place. The text is stored as `body` (#1185) | D3086, D3087, D3111 |
| Data folder | `document.jsonl` leaves it; `file.toml` is new | D3086, D3112 |
| Working folder | A lock file | D3084 |
| Author's place | A file from elsewhere has met another device; a place the file doesn't know is reset | D3181, D3183 |
| Locks | Claims that came with a file are released after the first catch-up | D3065, D3074 |
| Settings | `working_folder` | D3085 |
| Command line | With `--data` and no setting, the working folder is `Claudia` inside that data folder, so a trial never touches your own documents | D3084, D3096 |
| HTTP | A new route, `/api/docs/{id}/files`, names a document's files and takes the person's choice (D3229) | D3099 |
| Protocol 4 | Two new reasons why a window's document stopped: its file is gone, its file was replaced | D3104 |

## Order of the work

One pull request for each task; each can be tried in the browser.

1. **#1209** A new document is one file. With `body` (#1185), cleaning up half-made documents (#1126), the lock, and the
   checks in the store. A document fetched from another device lands in the working folder too.
2. **#1210** A file put into the folder opens. With the copied-file test as a person would do it (#1128), and a file that
   goes back in time.
3. **#1211** A copy made while someone is typing: the release after the first catch-up.
4. **#1212** A document with several files asks on opening which one to go on with; the others go to the folder "Set aside" (D3229).
   Changed with the mock on 2026-12-24: the front page shows no conflict.
5. **#1213** An open file is deleted or replaced. Needs a mock first.

## Assumptions

- `Documents` is the folder the system calls so: `Dokumente` on a German Linux.
- claudia looks only at files directly in the working folder, not in folders inside it.
- The working folder is made at the start if it is missing. If it can't be made, claudia says so and does not start.
- A working folder that OneDrive or Syncthing keeps in step is not supported yet. Such a program replaces files, so an open
  document would say that its file was replaced, and two devices sharing the folder would get conflicts again and again.
- Pruning locks between devices is not built yet. Before it is, it has to cover files that go back in time; this goes into
  `doc/open-points.md` with slice 2.

Second opinion: Fable, whose points are folded in.
