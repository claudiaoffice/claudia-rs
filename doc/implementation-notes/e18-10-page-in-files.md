# E18.10 · The page in Word and OpenDocument files

Slice N of "The slices of printing" in `doc/notes/e18-10-build-plan.md` (Taiga #1239), over the page of the document (`e18-10-page.md`) and the two
mappings (`e18-10-mapping.md`, `e18-10-odt-mapping.md`). Behaviour: `doc/specs/e18-10/page-in-files.feature`. Decisions: D3292 (which page a document
gets, and what is told) and D3293 (page numbers), both agreed by the owner on 2026-12-30.

| Where | What |
| --- | --- |
| `claudia-office-package`, `length.rs` | `length_in_mpt`: `21cm`, `8.5in` as thousandths of a point, for every format |
| `claudia-docx` | `PageSize`, `PageMargins`, `PageNumbering`, `Settings` (left and right pages); `NewPages` and `complex_field` for a new file |
| `claudia-odf` | `PageLayout` with margins, header and footer rooms; which kind of page a paragraph begins; `own_look`; `NewPages` for a new text |
| `claudia-office`, `page_in_file.rs` | `PageInFile`: what a file says becomes a `PageSetup`. The known papers, rounding, what is refused |
| `claudia-composes`, `exchange_text.rs` | `ExchangeText` has a page (`on_page`, `page`), and its creating step sets it |
| `claudia-composes-office` | `pages_of_text.rs` (the first page, the others, the numbers), `number_line.rs` (only a number?), `claudias_page.rs` (how claudia writes one), `docx/pages.rs`, `odt/pages.rs`, `odt/page_lengths.rs`, `odt/number_look.rs` |

## The scenarios

In `crates/claudia-composes-office/tests/pages/scenarios.rs`, each for both formats:

| Scenario | Test |
| --- | --- |
| Ana exports a text with a page of her own | `must_not_break_ana_exports_a_text_with_a_page_of_her_own`; in LibreOffice `must_not_break_libreoffice_shows_the_page_that_ana_chose` (`libreoffice.rs`) |
| Nobody has changed the page | `nobody_has_changed_the_page` |
| The file comes back unchanged | `must_not_break_the_file_comes_back_unchanged`; through the device `must_not_break_the_page_goes_along_and_comes_back` (`export_files.rs`) |
| A letter on Letter paper | `must_not_break_a_letter_on_letter_paper`; through the device `must_not_break_a_new_document_has_the_page_of_the_file` (`import_files.rs`). The print preview itself is slice O's |
| Page numbers in the footer | `page_numbers_in_the_footer`, and the same test of the device |
| A footer with words | `a_footer_with_words` |
| Pages of several kinds in one file | `pages_of_several_kinds_in_one_file` |
| A page that claudia can't have | `a_page_that_claudia_cant_have` |
| Things on the page that claudia doesn't have | `things_on_the_page_that_claudia_doesnt_have` |

The sentences are checked in `web/tests/import-dialog.test.ts`. Every paper of the window's list, both ways round, with each of its margins, and pages of any
size go there and back in `there_and_back.rs`. Odd and hostile files are in `in_word.rs` and `in_opendocument.rs`.

## What LibreOffice does

Measured on the PDFs that LibreOffice 26.2 makes: size of the page, margins on the left and on top, no room for one line more below, "1 / 3" in the middle of the margin.

- **It forgets the look of a short field** (`w:fldSimple`), so page numbers are written as long ones.
- **The height of a footer has the room above it in it** (`fo:min-height` with `fo:margin-top`), against the letter of the standard. claudia writes and reads it so.
- **It counts the room for the binding into the left margin,** and a border's room stands beside the margin. Both were found by comparing the two formats.
- **It writes footers for first and left pages that are switched off.** So Word's settings are read, which say whether they are seen.
- **Lengths move by up to 0.025 mm** on the way through both formats, which is why 0.035 mm counts as rounding.
- What it saves of claudia's file, in either format, comes back with the same page and without a loss (`the_page_comes_back_from_libreoffice`).

## Expected losses that changed

No file that was in `tests/office` or `tests/golden` is told of differently. Only pieces in the tests changed, all as the page comes along now:

| Test | Before | Now |
| --- | --- | --- |
| `word/losses.rs`, `pages_that_somebody_set_up_are_one_loss`: a page of 16838 × 11906 | page layout | nothing |
| the same: a page of 500 × 500, less than 9 mm | nothing | a page that can't be had |
| `odt/losses.rs`, the same name: 29.7 × 21 cm, 11 in × 21 cm, `landscape` alone | page layout | nothing |
| the same: 100 × 9 mm | page layout | a page that can't be had |
| the same: a width of `30` without a unit | nothing | a page that can't be had |

**The local corpus.** Of 283 Word files, 7 have pages of several kinds and 2 page numbers that will look different; the layout of pages is told of in 36 instead of 41, headers and
footers in 45 instead of 48. "Something unknown" stays at 3. Of 269 texts that LibreOffice saved
in both formats, 262 have the same page in both. Six differ by less than 0.01 mm, and one by the width of the line of its border.

## For sheets and slides

- **ods and odp** have the same page layouts, master pages, headers and footers as odt. `PageLayout`, `MasterPage`, `DocumentStyles::layout_of` and `length_in_mpt` can be used as they are.
  `odt/page_lengths.rs` and `odt/number_look.rs` know nothing of paragraphs of a text, and move to where the other mapping can reach them with the first that needs them. Which page counts is
  each app's own: a table names its page in its style, a slide its master.
- **xlsx** has other words (`pageSetup` with a number for the paper, `pageMargins` in inches, `&P / &N`), and **pptx** has only a size, in its own unit. Of this slice they can use
  `PageInFile`: they give it lengths in mpt, and get the known papers, the rounding and the refusals.
- **The three kinds of loss** are said without a word of texts.

## What must hold for six formats

| Point | Proven by |
| --- | --- |
| 1 · No format's words below its library | `length.rs` has units and no name of an element |
| 4, 5 · Order and `Unread` | The conservation tests of both libraries, now over settings and the new files too |
| 6 · Exchange values know no format | `PageSetup` got only `with_page_numbers`; the known papers and the rounding are in `claudia-office` |
| 7 · `LossKind` grows without the crates below | three kinds more |
| 8 · File libraries use only each other | `cargo xtask layering` |

## Assumptions

- What a file leaves out is as on claudia's default page, also single margins, though a program may take another value there.
- A margin of Word's below 0, above or below, is as wide as without the sign, as Word has it. At the sides no page has one.
- A page that can't be had becomes A4, and page numbers stay on.
- A section whose end a tracked change took out is none.
- Whether a text is long enough for a second kind of page isn't known, so it is told of.
- Page numbers are 9 points and `#595959`: black, as pale as claudia draws it on white. If the body text ever has another colour, the export has to follow.
- Broken settings of a Word file say nothing of the pages, and the text is read.

## Limits

- The room of a header in OpenDocument is what the file says it has at least. With many lines it is higher in LibreOffice, and claudia's margin is then smaller.
- Extra room for the binding on top or on the right (`gutterAtTop`, `rtlGutter`) is told of like any other.
- "Page 3 of 5" is a lost footer (`doc/open-points.md`).
- Nobody has opened an exported file in Word.

## Changed in other slices

- `claudia-exchange` (L): `PageSetup::with_page_numbers`.
- `claudia-server`, `host/document_host/text_to_export.rs` (G): the exported text has the document's page. It is the one line in `src/host`.
- `claudia-office`, `claudia-protocol`: three kinds of loss. `write_word_file` and `write_text_file` take the pages of the new file.
- The CI job "LibreOffice" installs `poppler-utils`, which reads the PDFs.

## Dependencies

None new for the program. `claudia-office` now uses `claudia-exchange`, as its layer may. The LibreOffice tests start `pdftotext`. No code comes from the Python core.

## Mutants

`cargo mutants --in-diff` on the slice's code, under a cap of 14 GB, with 24 random cases for a property test. In the libraries 202 mutants, 11 of which do not build; in
the mapping 283, 18 of which do not build; in the server 4. 14 survived at first: 11 have a test now, and 3 showed code that could be simpler and is gone. Two run into the time limit, since fields
then never end (`end_field` in both formats).
No build was killed.
