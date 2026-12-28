# E18.14 · Inviting and sending in one go

Taiga #1218, step 4 in `doc/notes/e18-14-architecture.md`, on top of `e18-14-inviting.md` and `e18-14-sending.md`. The mocks are 1 (B), 2 (B)
and 3 (C) in `doc/notes/mockups/e18-14`. Only the web UI changed: the offers, routes and codes are those of #1214 and #1216.

| Item | Where | What it is |
| --- | --- | --- |
| `InviteDialog` | `web/app/components/dialogs` | "Send it to a device…" shows the Send window in place of the one with the code |
| `SendDocumentDialog`, `invited` | the same | The Send window with the code of who was just invited |
| `OneTimeCode` | the same | The code with its Copy button, large or in one line with the name |
| `hasArrived`, `openArrived` | `web/app/lib/document-form.ts`, `web/app/components/start/DocumentForm.vue` | "Open…" of a document that has just arrived asks for the code |

## Why it is so

- *"Open…" always asks for the code.* Who opens the document for the first time was invited; who has a password already, as Ana on
  her second computer, presses Back. The device can't tell the two apart: who is invited is sealed before signing in from E18.9 on, and whether
  the file was here before isn't known reliably, as after a restart a half-fetched document counts as here.
- *The code stays until the window closes,* also while it waits and once Ben has accepted, which mock 3's boards E and F don't draw: it is shown
  only once, and Ben may ask for it only when he opens the document. "Don't send" leads back to the form, with the code.
- *An older offer of the same document that still waits* is for somebody else. The window begins with whom to send to; a notice tells how
  the older one ended.

## Assumptions

- "Not now", and Escape before sending, lead back to the Share window, where "New code…" is. Once it is sent, closing the window
  closes all, so that Ana can go on writing.
- The place chosen first is one that is online and doesn't have the document yet, if there is one.
- Choosing another document in the list, after "Open…", leads back to the form for the password.
- A new code (mock 1, E) doesn't offer to send, as in the mock: whoever got an earlier code usually has the document.

## Deviations from BITV

None known. The code comes before the places in reading order, but the focus begins on the place or the address, as in the Send window
before. *Not checked with a screen reader.*
