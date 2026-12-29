---
id: D3256
title: "An export is asked for over the window's socket, and its file fetched with a token that lives as long as the window"
status: current
applies-to: all
date: 2026-12-28
round: "E18.10 Import, export, printing: slice G (Taiga #1235)"
supersedes: []
superseded-by: []
---

# D3256 · An export is asked for over the window's socket, and its file fetched with a token that lives as long as the window

**What a person sees.** Ana presses Export. claudia makes the file while she and Cem type on, and says what it can't hold. Nothing is
saved yet. She presses Save and has the file; she cancels, closes the window or her browser crashes, and claudia has forgotten it at
once. After a failed Save she can press it again.

**How the window asks.** `export_office { format }`, on its `WebSocket`. The document is taken as the window shows it at that moment
(D3258). The answer comes once the file is made, and other requests are answered meanwhile: `FileToSave`, with a token (`export`), the
format, the size and the losses in the form that the import uses too. `cancel_export {}` stops an export or forgets its file.

**How it gets the file.** `POST /api/exports` with the token in the body. The answer is the file, as often as it is asked for, or 404 once
it is forgotten; the window then asks for the export again.

| `error` of `export_office` | When |
| --- | --- |
| `export_failed` | The file could not be made, or not in time. She can try again |
| `export_cancelled` | The window cancelled it, or asked for another before it was made |
| `not_in_this_build` | A format this claudia doesn't write, or not from documents of this app |
| `restarted` | The document closed meanwhile |

**Nobody gets a text by an id.** Only a window that signed in to the document can ask. The token has 128 random bits. It stands in no
address, so it gets into no history and no log, and no browser keeps the answer (`no-store`).

**The limits,** as for the import (D3254) where there is no reason for others:

| Limit | Value | Why |
| --- | --- | --- |
| Made at a time | 2 | Two threads leave those who write alone. They are not the import's two: a slow or harmful file that comes in would hold up an export |
| Making one | 60 s | The longest text takes far less |
| Held | One for each window, 8 in all | A further one takes the place of the oldest, whose window asks again |
| Held for | 30 minutes | As the import |

**Notes.** *Rejected:* an open answer over HTTP as the import has. The window would need something to prove who it is, which only its
`WebSocket` can give, and the socket already lives as long as the window. *Rejected:* the bytes over the `WebSocket`. It carries text
only, and a file of 100 MB would hold up what others type. *Rejected:* an answer at once and an event later, which Fable preferred
so that the window's own typing isn't held up. The device answers out of order instead, which keeps typing as free and leaves the
window one answer to wait for.

The one list of formats of D3255 now says for each how it is read and how it is written. Its names there changed with that: `IMPORT_FORMATS` is
`OFFICE_FILE_FORMATS`, `ImportFormat` is `OfficeFileFormat`, and `ImportedPiece` is `AppPiece`.

Second opinion (Fable): chose this split over the two others, and asked for the token in the body of a `POST`, permits apart from the
import's, a file that can be fetched twice, and a limit over all windows.

Agreed by the owner on 2026-12-28.
