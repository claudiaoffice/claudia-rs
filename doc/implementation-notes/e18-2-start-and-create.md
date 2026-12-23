# E18.2 · Starting claudia, creating a text, and the list on the front page

The first of three slices of E18.2 (`doc/notes/e18-2-architecture.md`; scenarios in
`doc/specs/e18-2/typing-with-history.feature`, its first rule). A person starts claudia with no flags, creates a text on the
front page, and finds it there again. They still land in the bare window of Taiga #1048; the real composes window is the
second slice, the history the third.

| Item | Where | What it is |
| --- | --- | --- |
| `defaults` | `claudia-server`, `program::defaults` | The system's data folder and the checkout's web build (D3096) |
| `NewDocumentNames` | `host::document_host::creating` | The two names a `hello` that creates gives; its `Debug` leaves them out |
| `DocumentHost::create`, `document_name` | the same | Sets and reads the register `name` (D3097) |
| `DocumentFolder::author_name` | `program::document_folder` | The author's name in `author.toml` (D3098) |
| `DocumentOverview`, `Documents::overviews` | `host::document_host::overview`, `documents` | What the list says of each document |
| `document_list` | `web::document_list` | `GET /api/docs` (D3099) |
| `documentToOpen`, `labelOf` | `web/app/lib/document-choice.ts` | Which document the text of the field "Document" means |

## How it works

- **The names** go from the front page's form through the `hello` into `Documents::create`. The document's host writes the
  author's name with the author id as it makes the folder, and the document's name with the creating step. Each window learns
  both from its host as it attaches, so the window module no longer knows the settings' name.
- **The list** asks every document host at once, then waits a second at most for the answers, and starts a host that
  panicked again. `modified` is the greatest time of a
  step, found by going through the history: linear in the number of steps, each time the front page opens.
- **The front page** shows names and keeps the id of the document chosen beside the field. Typing another name lets the
  choice go. A text the list does not know is sent as an id, as a device may fetch that document from another (D3190).

## Assumptions and limits

- The list's buttons for details and deleting speak protocol 3, which claudia refuses. They were there before, but on a
  claudia device the list was always empty, so nobody saw them. The story leaves what is not built as it is.
- "Mine · opened before" stays empty on a claudia device, as it was.
- The check on two VMs (`tests/e2e/devices/two-vms`) uses the default idle time, now 2 s. It was not run for this change.
