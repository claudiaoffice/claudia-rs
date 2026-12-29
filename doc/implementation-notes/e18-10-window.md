# E18.10 · The dialog that imports a file

Slice F of `doc/notes/e18-10-build-plan.md` (Taiga #1233, #1236, #1237), on the route of slice E (`e18-10-device.md`). It is mock 1,
boards A to G. The decision is D3257, agreed by the owner on 2026-12-27, as are all new words.

| Where, in `web/app` | What |
| --- | --- |
| `lib/import-request.ts` | `sendForImport`: sends the file, reads the first line while the answer stays open, and knows whether claudia still holds it |
| `lib/file-import.ts` | `useFileImport`: where the import is (`reading`, `asking`, `making`, `refused`), a second file, Cancel, sending again |
| `lib/import-loss-words.ts` | The words for each of the 21 kinds of losses, in one `Record<ImportLossKind, …>` |
| `lib/import-refusals.ts` | The words for each reason why a file can't be imported |
| `lib/import-formats.ts` | What depends on the app or the file format: the lead sentence, the kind of file, what the file picker offers |
| `components/start/ImportDialog.vue`, `ImportForm`, `ImportRefusal`; `components/ui/LossReport.vue` | The dialog and its parts; the list of losses, which the export shows too |
| `lib/document-form.ts` | `importDocument`: the hello that creates the document, with the file's token |

## Trying it

1. `(cd web && npm ci && npm run build)`, then `cargo run -- --data /tmp/claudia-try`, and open the address it logs.
2. **Open a File…**, and choose `tests/office/docx/report.docx`. The dialog says that two footnotes come along changed.
   `/tmp/claudia-try/Claudia` is empty.
3. Type a name and a password, such as `Thesis-2027`, and press **Import**. "report" opens with five paragraphs, and
   `report.claudia` is in the folder.
4. In the document, **File ▸ Open ▸ Import from Disk…** does the same.
5. Files that can't be imported: `password.docx`, `damaged.docx`, `Holiday.docx` and `too-much-text.docx` in the same folder.

## The next formats

- **xlsx or odt:** an entry in `FORMAT_WORDS`, its ending and its name in `IMPORTED_NOW`, and words for new kinds of losses. The compiler
  asks for the first and the last, as both tables are `Record`s over the generated types.
- **Nothing in the dialog changes.** `import-dialog.test.ts`, "takes a file of another app and format as it is told of it", shows it
  slides with a loss that no Word file has in that form.
- A kind that is gone where its words only foresee "changed", or the other way round, reads "It won't be in the document" or "It comes
  along in another form".

## The scenarios

In a browser against the real program: `tests/e2e/devices/import-dialog/word-import.spec.ts`, in Firefox and Chromium. What needs no
dialog is in `imports/word-import.spec.ts`, what a file loses in Rust (`e18-10-device.md`).

| Scenario | In the window |
| --- | --- |
| A report with two footnotes | the same name; its text is read in the window, typed in, and kept |
| Ana cancels | the same name; the request ends with the dialog |
| Nothing is lost | the same name |
| What is gone comes before what is changed | the same name |
| Many of one kind; bold words; something unknown; words inside a table, form field, text box, footnote; a macro | "The report speaks of things Ana knows, and no words get lost" |
| Changes Ben tracked | the same name |
| Comments, headers and footers | "What is gone comes before what is changed" |
| A file that can't be imported | the same name, with a file chosen after each refusal |
| The Word file stays as it is; a "Report" already; the open documents; a small file that unpacks | without a dialog, slice E |

Besides: a refused password, claudia started again while the report is read, the keyboard alone, and File ▸ Import from Disk.

## Keyboard and screen reader

The focus starts in Name, with the suggestion selected; then your name, password, the eye, Import, Cancel. Escape is Cancel. The report is
two lists under headings of level 3. Somebody who goes from field to field would pass over it, so Import is described by it: a screen
reader reads the report out with the button. A refusal is an alert, and the focus is on the button that helps. After a refused
password it is in the password. axe finds nothing in boards A to D, light or dark. No BITV deviation is known; nobody has tried a real screen reader.

## What was removed, and what stayed

- **Removed from `web`:** the upload of office files and of `.claudia` files to `/api/uploads`, "Keep the file inside", tags and description
  at import, the bar with three parts, and the sentence after an import. The claudia device never had that route, so none of it worked.
- **`.claudia` files:** the dialog says to put one into the folder with the documents (D3225).
- **Stayed:** `upload` and `keepOriginal` in protocol 3's `Link`, as templates of presentations use them, and its `description` and `tags`,
  which nothing sends now; all go with protocol 3 (#1138). `DetailsFields.vue`, for Details…. The Python tests of `/api/uploads` in
  `tests/e2e` and `tests/conformance`, which test the predecessor's server and use nothing of `web`.

## Tried

- **Line breaks inside a paragraph** (`special-characters.docx`) are drawn as lines in both browsers. Down, End, typing and Enter work
  in them, and the device keeps the same text.
- **Nuxt's development server** passes the open answer on at once: the dialog asks after 59 ms. It needs a `nitro.devProxy` for `/api`, which
  `nuxt.config.ts` doesn't have, and that has to set the `Origin` too, as claudia refuses another page's (D3101). A document's
  `WebSocket` was not tried there.

## Assumptions

- Cancel while the document is being made lets go of the file. If claudia has made the document by then, it opens.
- A document with a header or a footer, or both, reads "Header and footer" from two on, as in the mock, whichever they are.
- "claudia imports Word texts here", not "Word and OpenDocument" as in board G, until odt can be imported (#1234).
- Details, such as a form field's title, stand in quotation marks under the line; the mock has none.
- The file picker offers `.docx`, `.docm`, `.dotx` and `.dotm`. Any other file can be dropped, and is refused in words.

## Not done

- The front page's button still says "Open a File…", and the menu "Import from Disk…" (`doc/open-points.md`).
- The history says "created the document" for an import; that is Taiga #1238.
- How long the window takes to draw the largest text.
