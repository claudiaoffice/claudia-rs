# E18.10: building the import and the export of Word files and OpenDocument texts, and printing

Dec 27, 2026 · the coordinator's plan for task #1233, with #1236 and #1237. The architecture is
`e18-10-architecture.md`, the rules are D3240 to D3243, the behaviour is `doc/specs/e18-10/word-import.feature`.

One session builds one slice. The coordinator does not code: it briefs, reviews every slice against "What must hold for
six formats", and joins them.

## The slices

| Slice | Builds | Needs | Touches |
| --- | --- | --- | --- |
| A · Package | `claudia-office-package`: the safe zip, the XML reader and writer, `Unread`, one declaration per type | — | its own crate |
| B · Exchange | `claudia-exchange`; `ExchangeText` and the creating step of an import in `claudia-composes`; `Loss` and `LossReport` in `claudia-office`; the layering check in `xtask` | — | its own crates, `claudia-composes`, `xtask` |
| C · Word library | `claudia-ooxml`, `claudia-docx`: paragraphs first, then what #1236 names; the missing Word test files | A | its own crates, `tests/golden` |
| D · Mapping | `claudia-composes-office`: docx to `ExchangeText`, the table of names to loss kinds; `OfficeFormat`; the check for `..` | B, C | its own crates, `xtask` |
| E · Device | a file comes in, its report goes out, Import makes the document or Cancel forgets it; off the document hosts' tasks, within limits | B, D, E18.14 | `claudia-server`, `claudia-protocol` |
| F · Window | the dialog as in mock 1, with the words for each loss kind | E, E18.14 | `web` |

A and B run side by side, then C, D, E and F. E and F wait until both tracks of E18.14 are merged, as they change the
same files. A person can try an import once F is in with plain paragraphs; C and D then grow kind by kind.

## The slices of the export

Dec 28, 2026 · task #1235, for Word. The behaviour is `doc/specs/e18-10/word-export.feature`, the dialog mock 2. The writer
(slice C) and the mapping (slice D) are there: a text goes to a Word file and back unchanged. What is missing is the way from the
window to the file.

| Slice | Builds | Needs | Touches |
| --- | --- | --- | --- |
| G · Export on the device | the text as the asking window shows it, as exchange values; the file and its report, made off the document host's task; how a window asks, is told the losses, and gets the file or forgets it | D, E | `claudia-server`, `claudia-protocol`, `claudia-composes-office` where needed |
| H · Export dialog | the dialog as in mock 2, the words for what a file can't hold, saving under a name that a file can have | G, F | `web`, `tests/e2e` |

H follows G, as it needs its protocol. OpenDocument (#1234) comes after both; its slices are below.

What the export must hold, besides the eight points below:

1. **The file has what the window shows.** The document host knows both parts: the text it keeps for each window, with that
   author's own pending words, and the previews of what others type. The words of a preview stand in the place of those it
   replaces. What another branch has is not in it. The window sends what is still being typed before it asks, as today.
2. **One list of formats for both ways.** A format is an entry in one place, with how it is read and how it is written.
   A made-up format of another app that loses something proves it, as for the import. It also stands in for the scenarios of
   the losses, as no text can lose anything in a Word file yet.
3. **One form for losses.** Import and export tell the window the same kinds and effects. The words differ ("won't come along",
   "won't be in the file"), so each way has its own table, and the component that shows the list is one.
4. **Nothing is saved before the person says so.** The report comes first. The file is held for as long as its window waits for the
   answer, and is forgotten after Cancel, a closed window or a crash, as an import is (D3254).
5. **Nothing but the text leaves.** A test searches the whole file, unpacked, for deleted words, people's names and ids.
6. **Whoever can read can export,** also who may only look, and nobody while the document is locked. No export is recorded until
   the exit record is built, which the owner accepted on 2026-12-28.
7. **LibreOffice opens the files.** The scenarios "in Word and LibreOffice" run against LibreOffice where it is installed; the
   owner opens a few files in Word before the export is offered to others.

Markdown is made in the window and stays in the list of formats as it is. The unencrypted claudia file is #1240.

## The slices of OpenDocument

Dec 29, 2026 · tasks #1234 and #1235. The behaviour is `doc/specs/e18-10/opendocument.feature`, and what it takes over from the two
Word files. The dialogs stay as they are. The package, the exchange values, `TextDraft`, the loss report, holding files on the
device and both dialogs are there; what is missing is the format.

| Slice | Builds | Needs | Touches |
| --- | --- | --- | --- |
| I · OpenDocument library | `claudia-odf`: the package with its manifest, texts, their styles, writing a text; the test files in `tests/office/odt` | A | its own crate, `claudia-office-package` where needed, `tests/office` |
| J · Mapping | odt to and from `ExchangeText` in `claudia-composes-office`, its table of names to loss kinds, the new kind for earlier versions with its code in the protocol and its words; the LibreOffice tests for odt | I | `claudia-composes-office`, `claudia-office`, `claudia-protocol`, `web/app/lib` for the words |
| K · Device and window | the entry in the list of formats, telling two formats and their refusals apart, the endings and sentences of the import, the entry in the export dialog, the tests in the browser | J | `claudia-server`, `web`, `tests/e2e` |

They run one after the other: each needs the one before.

What OpenDocument must hold, besides the eight points below:

1. **One library, three kinds of file.** What odt, ods and odp share (package, manifest, styles, paragraphs with their spans) stands
   apart from what only a text has. A test reads a paragraph in a table's cell and one in a slide's shape with the same types, and
   goes through a table with `number-rows-repeated` of a million without making a million rows. No reader for ods or odp is built.
2. **Deleted words are found, counted and left out.** They stand as ordinary paragraphs in `text:tracked-changes`, and earlier
   versions as whole files in the package. A test searches the document's creating step for them, not only the text.
3. **The same words for the same thing.** One text saved by LibreOffice as docx and as odt gives the same paragraphs and the same kinds
   of losses. Where the counts differ, the implementation note says why. A kind is added only for what Word has no kind for.
4. **A plain letter of LibreOffice loses nothing.** Its default styles, settings, thumbnail and empty scripts are harmless, each with
   its reason, as D3252 has them for Word.
5. **A password is seen in the manifest.** The zip of such a file looks sound, and its parts look damaged. It is neither "damaged" nor
   "something unknown".
6. **A file is what is in it.** A Word file called `.odt` and the other way round are read by the right format. With two formats, the
   refusal is the one of the format that the file is of; its name counts only when it is of none. An ods, an odp and an fodt are
   known for what they are, so that the sentence is true.
7. **Another entry, not another branch.** Neither the server nor a dialog asks "is it odt?". The made-up slides of the server's tests use
   odt's code today, as it was free, and need another way once it is taken.
8. **Nothing but the text leaves,** as for Word: no names, ids, dates or deleted words in any part, `meta.xml` among them.
9. **LibreOffice reads every export** in the same CI job, and what it saves again comes back the same.

## The slices of printing

Dec 30, 2026 · task #1239. The behaviour is `doc/specs/e18-10/printing.feature`. The preview, the layout library and the PDF writer are
there, from the predecessor. What is missing is what a server gave them: the document's page and the fonts.

| Slice | Builds | Needs | Touches |
| --- | --- | --- | --- |
| L · Page of the document | the page as a value of the document: paper, orientation, margins, page numbers; `set_page`, the `page` event and the page in the snapshot; its line in the history; the page in the view of who may only look | — | `claudia-composes`, `claudia-protocol`, `claudia-server` |
| M · Fonts and signs | claudia's own fonts beside the web build, pinned and checked; the print assets without a server's catalogue; the layout names the signs that no font has | — | `layout`, `web/app/lib/print`, the build of `web` |
| N · Page in Word and OpenDocument files | the page to and from docx and odt, in the exchange values and both mappings | L | `claudia-docx`, `claudia-odf`, `claudia-composes-office`, `claudia-composes` |
| O · Print preview on the device | File > Print on protocol 4, the page from the session, the preview's sentences, the PDF's name, the tests in the browser | L, M | `web`, `tests/e2e` |

L and M run side by side, as they share no file. N and O follow, and can run side by side too. O goes into main after N: from O on
people can change the page, and an export must then neither drop it nor claim that everything is in the file. N was not in the
agreed scenarios. The owner decided on 2026-12-30 that it is built, and agreed to its own:
`doc/specs/e18-10/page-in-files.feature`.

**Beside E18.15** (`doc/notes/three-apps-architecture.md`). Changing the page is the first command that is not typing, so L builds the one way
for every command (D3304), and no more of it than the page needs. L is in main before E18.15's slice "Texts have names" changes the document host. O builds on
the shared window session (D3305), so it starts once that is in main.

What printing must hold, besides the eight points below:

1. **One page for three apps.** The page's type says nothing of paragraphs. It stands where computes and creates can use it, and
   a made-up document of another app proves it. What only a sheet or a presentation has (scale, handouts) is not built.
2. **The page is the first value of a document that people change.** Until now only creating steps set registers. The
   write takes the way of D3304, with a lowering function, and is a step of its own, checked on receipt like any other: who may
   only look can't make one. A page that leaves less than 10 mm for the text, or isn't one, is refused as it is chosen. If one
   comes from another device all the same, every device takes the step and reads the default page (D3288). Two pages chosen
   apart end as one, the same on every device (D3037). Changing only the page doesn't count as having written apart (D3207).
3. **Reading the page ends nobody's typing.** Changing it ends the typing of the window that does it, as D3304 says, and nobody else's.
4. **Who may only look gets the page in their view.** They have no steps (D3198), so the view's form grows. A view
   without a page has the default one.
5. **One default page:** A4 upright, 2.5 cm on every side, no page numbers. Today the snapshot says an inch and the window 2.5 cm.
6. **Pages need nothing from outside the device.** A test lays out pages with every other address blocked. The fonts are files of
   claudia's build with their licences, checked by SHA-256 as today.
7. **No sign goes missing silently.** What no font has is a note of the layout with the signs in it, for a combined emoji the whole
   of it. It holds for every app that uses the layout library.
8. **The preview is still one component.** What the device does not have yet (language, exit record) is left out because the
   source says so, not because a dialog asks which protocol it runs on.
9. **The preview stands still** also for others' typing that is no step yet, and has Ana's own last words. It takes the text as
   the export does (D3258).
10. **Nothing but the text leaves,** as for the exports: a test searches the PDF, its streams unpacked, for deleted words, names and ids.

## What must hold for six formats

Checked in the review of every slice. A slice proves its part with a small test, not with a promise.

1. **No format's words below its library.** `claudia-office-package` names no Word, Excel or OpenDocument element. Its
   declarations are tried on a Word paragraph, a sheet row, a slide's shape and an `odf` paragraph, in tests.
2. **One schema, three kinds of OpenDocument.** Nothing in the package layer assumes OOXML's relationships: an
   OpenDocument package has a manifest and a `mimetype` part, stored first and not compressed.
3. **What repeats is read one after the other.** A part with a million rows is read in a bounded amount of memory. The
   declaration says which child repeats without end, and the reader hands those out singly.
4. **Order counts where the format says so.** Children of different kinds in one list (runs, links and tracked changes
   in a paragraph; shapes on a slide) keep their order.
5. **`Unread` sits in the value it was found in,** for parts, elements, attributes, values and relationships.
6. **Exchange values know no file format,** and no app but the one that owns them. What two apps share is in
   `claudia-exchange`, and only once a second app needs it or it plainly will (a paragraph).
7. **`LossKind` is a closed list that can grow by app** without the crates below knowing.
8. **The file libraries depend on nothing of claudia's** but each other (D3243). The layering check enforces it.

## Rules for the sessions

- Test first; the gate, `cargo mutants` on the changed files, and `/code-review` before a slice is done
  (`CONTRIBUTING.md`, "Definition of done").
- A design question goes to Fable first. What is settled that way is a decision marked undecided, for the owner. The
  numbers, of the range in `ranges.md`: A 3244 to 3246, B 3247 to 3249, C 3250 and 3251, D 3252 and 3253, E 3254 to 3256,
  F 3257, G 3256 and 3258, H 3259. From the second range: I 3280 to 3282, J 3283 to 3285, K 3286. Printing: L 3287 to 3289,
  M 3290 and 3291, N 3292 and 3293, O 3294 and 3295.
- Read `doc/open-points.md` first. New words go into `doc/vocabulary.md`, as composite words that clash with nothing:
  the kernel has `Content`, the glossary has "place" and "original".
- Code from the Python core is GPL. In the six file libraries it is a reference for behaviour, never copied or translated
  (D3243).
- One implementation note per slice in `doc/implementation-notes/`. No Taiga comments, no pull request and no push: the
  coordinator does those.
