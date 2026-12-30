# E18.15 · What the windows of the three apps share

The first half of Taiga #1255: the session of a document window, without anything of its app (D3305). A person notices nothing:
only composes windows open on a device so far. The empty windows of creates and computes follow with the kinds of document
(Taiga #1254).

| Item | Where (`web/app/lib/`) | What it is |
| --- | --- | --- |
| `DeviceDocumentSession`, `WindowFeature`, `DocumentWindowState` | `protocol-4/device-document-session.ts` | What every document window does: connection, people, sharing, history, files, notices |
| `documentFields` | `protocol-4/document-window-state.ts` | What every document window draws, worked out from what its session keeps |
| `DeviceComposesSession`, `ComposesWindowState` | `protocol-4/device-composes-session.ts` | The thin session of composes: the text on top |
| `NOT_BUILT_COMMANDS`, `SILENT_READS` | `protocol-4/not-built.ts` | What no device does yet, of what every window asks (D3108) |
| `COMPOSES_NOT_BUILT_COMMANDS`, `COMPOSES_SILENT_READS` | `protocol-4/composes-not-built.ts` | The same, of what only composes asks |
| `SHAPE_KINDS`, `ObjectWorkspace.shapes` | `menus/object-handlers.ts` | Insert ▸ Shape, once for the three windows |

## How it works

- **An app's window brings three things** (`WindowParts`): what its session keeps, what its components draw, and the modules it has
  besides those of every window. For composes that is the text view.
- **What only the app's window knows** are three small methods: whether everything is sent, which text it shows, and how to let go
  of what isn't sent. They are abstract, so that no app can forget one: an export would lack the last words, or the last copy of
  a lost file would come out empty.
- **Menu actions** (D3108). A module names those it does in `actions`: the text view the clipboard, the invitations *Share…*.
  The window's frame and the app's own window name theirs. `builtActions` is all of them together, in place of the one list
  `BUILT_ACTIONS`.
- ***Export…* belongs to composes** for now, though making the file is shared: every format there is is one of texts. A window
  of slides then says that exporting isn't in this build yet, as the scenario asks.
- **Undo.** Composes goes on offering it so that it can say that it isn't built (D3108). The shared state offers none, as there is
  nothing to undo.

## Assumptions and limits

- The notes on steps that waited, and on who else wrote while devices were apart, are kept by the shared session, but only
  composes has a place to show them: the strip above its footer. An empty window has no such place in the mock.
- Insert ▸ Shape changed in the slides and sheet windows too. Those still speak protocol 3 and have no browser test here, so for
  them this is checked by types and by `object-handlers.test.ts` only.

## Tests

- `device-document-session.test.ts`: a window that has nothing of its own yet (must not break).
- `composes-window.test.ts`: the menu actions of composes, one by one (must not break); every command and read of both pairs of tables.
- `object-handlers.test.ts`: the three shapes.
- The browser scenarios of `tests/e2e/devices` pass unchanged.
