---
id: D3254
title: "A picked file is read at once, and held as long as the page keeps the answer open"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: slice E (Taiga #1233, #1237)"
supersedes: []
superseded-by: []
---

# D3254 · A picked file is read at once, and held as long as the page keeps the answer open

**What a person sees.** Ana picks `Report.docx`. claudia reads it once and says what won't come along. Until she presses Import
there is no document. When she cancels, closes the window, or the browser crashes, claudia has forgotten the file at once.

**The route.** `POST /api/imports`, the file as the body and its name in the header `x-claudia-name`, percent-encoded. The file
is what its bytes say, not its name.

- **It can be imported:** 200 and one line of JSON (`FileToImport`): a token, the name, format, app and size, a suggested name for
  the document, and the losses by their codes. **Then the answer stays open,** and what was read is held exactly as long.
- **It ends from this side** with a last line that says why (`ImportEnded`): `used`, `expired`, `replaced`, `stopping`.
- **It can't be imported:** a whole answer with the reason (`ImportRefused`), 413 for a file that is too large, else 422.

| `error` | When |
| --- | --- |
| `not_this_format` | Its name ends in that of a format claudia imports, and it is none. `named_as` says which; `looks_like` that it is a picture |
| `unknown_kind` | It is none, and its name claims nothing else |
| `password_protected`, `damaged` | As `ReadError` says (D3253) |
| `too_large` | More in it than a document can be created with, or than claudia unpacks |
| `file_too_large` | The file itself; `most_bytes` says how large one may be |
| `took_too_long` | The file did not come in time, or reading it was stopped after its time |

**What is held** is the document's content and its import record, ready for the creating step (D3255), never the file. None of it is
written to the disk.

**The limits,** for a person's own computer, on which claudia runs beside other programs:

| Limit | Value | Why |
| --- | --- | --- |
| A file | 128 MiB | A text of 4 MiB with some hundred photos. More than two of these at a time would be felt |
| Unpacked | 512 MiB | Photos hardly pack, so four times a file is plenty |
| Held of the XML at a time | 64 MiB | See below. A table of some 40,000 cells fits |
| Read at a time | 2 | The others wait before their first byte is taken in. Two threads leave those who write alone |
| Nothing comes from the page | 30 s, and 5 minutes for the whole file | A page that hangs keeps nobody waiting; a slow drive still can |
| Reading | 60 s | The largest text takes less than one |
| Held | 4 | At most 16 MiB of text. A browser opens six connections to claudia, and each takes one. A fifth takes the place of the oldest, whose page is told |
| Held for | 30 minutes | Whoever comes back later has the file still in the window, which can send it again |

**Held at a time.** Without a limit, 32 MiB of XML in one paragraph took 2.7 GB of memory, and packed files of a few megabytes can
have a hundred times that. `ReadLimits::held` counts what is held of a file: of an item that is let go before the next only that one,
of all that is kept the whole; and 128 bytes more for each element and attribute. 200 MiB of the worst XML found stayed below 700 MB with the default of 128 MiB.

**Notes.** *Rejected:* an answer that ends, with a request to forget it on Cancel and as the page goes. A page that crashes sends
none, and the text of a stranger's file would stay in memory until a timer finds it. *Rejected:* a `WebSocket` for the whole import.
It would do the same as the open answer, with a way of its own to send files. *Rejected:* the file on the disk until Import: it would
have to be cleaned up after a crash, and D3240 says that claudia forgets it.

The price of the open answer: the page reads its first line while the request goes on, and must not leave the page before the new
document's window is welcomed.

Second opinion (Fable): preferred the open answer, and asked for the last line, for a place in the queue before a file is taken in,
for four held instead of eight, and for `imports` instead of the predecessor's `uploads`, as nothing leaves the computer. It would
have refused requests without an `Origin`. They are let through as everywhere (D3101): a browser names one with every `POST` to
another site, and the header with the name makes it ask first.

Agreed by the owner on 2026-12-27.
