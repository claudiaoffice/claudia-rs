# E18.10 · A person imports and exports OpenDocument texts

Slice K of `doc/notes/e18-10-build-plan.md` (Taiga #1234, #1235), over the mapping (`e18-10-odt-mapping.md`), in the dialogs of slices F and H. The decision
is D3286, how a file is refused when there are several formats; the owner agreed to it and to all new words on 2026-12-29.

| Where | What |
| --- | --- |
| `claudia-server`, `office_files/formats.rs` | `OfficeFileFormat::of::<OdtFormat>()`, after Word: all that import and export needed. `holds`: whether a kind of file is what documents of the format's app hold |
| … `imports/reading.rs` | Which refusal is told |
| `claudia-protocol`, `imports.rs` | `ImportRefusal::SingleXmlFile`, `ImportRefused::save_as`, `OtherFileKind::Spreadsheet` and `Presentation` |
| `web/app/lib/import-formats.ts` | The endings of each format, in its entry of `FORMAT_WORDS`; the sentences that name what is imported |
| … `import-refusals.ts`, `export-formats.ts` | The words for the new reasons; the entry for OpenDocument |

## Trying it

1. `(cd web && npm ci && npm run build)`, then `cargo run -- --data /tmp/claudia-try`, and open the address it logs.
2. **Open a File…**, or drop: `tests/office/odt/report.odt`, `Letterhead.ott`. The dialog is the one for Word.
3. In the document, **File ▸ Manage ▸ Export…**, choose **OpenDocument (.odt)**, and press **Export**.
4. Files that can't be imported, in the same folder: `table.ods`, `presentation.odp`, `flat-letter.fodt`, `Holiday.odt`, `password.odt`, `damaged.odt`.

## The next formats

- **ods or odp:** an entry in `OFFICE_FILE_FORMATS` with its code, one in `FORMAT_WORDS` and one in `WRITTEN_BY_THE_DEVICE`. The sentences that say what is imported
  name all formats at once, so they change with each.
- **The made-up slides** of the server's tests borrow the code of OpenDocument texts, as no code names slides. No format is made up for them in the protocol or
  the program. In the tests of the import they stand beside Word and OpenDocument, first or last, as files are told apart by what is in them. In those of the export
  they stand in the place of the format whose code they have. They also know a flat presentation without reading it, which shows that `.fodp` gets its
  way out by the entry alone. `each_format_is_listed_once` holds that the real list has no code twice.

## The scenarios of `opendocument.feature`

Files without a folder are in `crates/claudia-composes-office/tests`: `scenarios.rs` and `export.rs` in `odt/`, and `libreoffice.rs`. "Import spec" and "export spec" are
`opendocument-import.spec.ts` and `opendocument-export.spec.ts` in `tests/e2e/devices`, in Firefox and Chromium.

| Scenario | In the window | Beneath it |
| --- | --- | --- |
| A letter with two footnotes | import spec, the same name | `import_files.rs`, `must_not_break_a_report_with_two_footnotes_is_told_of_and_then_made`: also that the file is unchanged |
| A plain letter from LibreOffice | import spec, "…, dropped on the page" | `must_not_break_a_plain_letter_from_libreoffice_loses_nothing`, in `scenarios.rs` and `libreoffice.rs` |
| The same text as a Word file and as an OpenDocument text | import spec, the same name: the dialog's whole text is the same | `must_not_break_the_same_text_as_a_word_file_says_the_same`; `must_not_break_a_text_saved_in_both_formats_says_the_same` in `libreoffice.rs`, with every example |
| Changes Ben tracked in LibreOffice | import spec, the same name | `must_not_break_deleted_words_are_nowhere_in_what_is_made` |
| Ben has kept earlier versions in the file | import spec, the same name | `must_not_break_earlier_versions_are_nowhere_in_what_is_made` |
| The file has the wrong ending | import spec, the same name, both ways round | `web/imports/tests.rs`, `a_text_with_the_ending_of_another_format_is_imported_like_any_other` |
| A template | import spec, the same name | `a_template_is_an_ordinary_text` |
| A file that can't be imported | import spec, the same name, each example, and another file after it | `web/imports/tests.rs`, `must_not_break_a_refusal_is_the_one_of_the_format_the_file_is_of` |
| Ana exports a text for LibreOffice | export spec, the same name | `export_files.rs`, `must_not_break_ana_exports_what_she_typed_just_now`; `must_not_break_libreoffice_reads_what_was_written_as_opendocument` |
| Word is offered first | export spec, the same name | `export-dialog.test.ts`, "are those that this build writes" |
| Nothing but the text is in the file | export spec, "Words that are easily damaged, and nothing but the text" | `export_files.rs`, `must_not_break_only_the_text_leaves` |
| Words that are easily damaged on the way | the same | `export_files.rs`, `words_that_are_easily_damaged_arrive_as_she_wrote_them`; `must_not_break_libreoffice_reads_what_was_written_as_opendocument` |
| Ben sends the file back unchanged | in "Ana exports a text for LibreOffice, …" | `export_files.rs`, `a_file_sent_back_unchanged_becomes_the_same_text` |
| Ben corrects a word in LibreOffice | — | `a_word_corrected_in_libreoffice_comes_back` |
| A Word file goes on as an OpenDocument text | export spec, the same name | `a_word_file_goes_on_as_an_opendocument_text`, in `export.rs` and `libreoffice.rs` |
| A file with macros | the dialog's words, in "The same text as …" | `a_file_with_macros` |
| A file that points to the internet | — | `a_file_that_points_to_the_internet` |
| A small file that unpacks to something enormous | import spec, the last of "A file that can't be imported" | `a_small_file_that_unpacks_to_something_enormous` |

## What must hold

| Point of OpenDocument | Proven by |
| --- | --- |
| 3 · The same words for the same thing | import spec, "The same text as a Word file and as an OpenDocument text" |
| 5 · A password is seen in the manifest, and 6 · a file is what is in it | `must_not_break_a_refusal_is_the_one_of_the_format_the_file_is_of`, in either order of the list; `a_file_is_what_is_in_it_whatever_it_is_called`, each file of `tests/office` through the reader of the other format |
| 7 · Another entry, not another branch | `must_not_break_a_format_of_another_app_needs_one_entry_only`, `must_not_break_another_app_changes_a_refusal_by_its_entry_only`; `export-dialog.test.ts`, "are known to no component" |
| 8 · Nothing but the text leaves | `must_not_break_only_the_text_leaves`, for both formats |
| 9 · LibreOffice reads every export | the LibreOffice job, by slices I and J |

Points 1, 2 and 4 are those of slices I and J. Of the eight points for six formats, 6 and 8 are held by `cargo xtask layering`; the others are the libraries'.

## BITV

The same dialogs, with other words. No deviation is known. Nobody has tried a real screen reader.

## Assumptions

- A file called like one that claudia imports needs a reason if it is none, so there claudia says what it is. This holds for templates too: a picture called
  `Holiday.ott` "is of a kind that claudia can't import. It is a picture with another name.", not "is not an OpenDocument file", as `named_as` knows only a
  format's first ending. The same was true of `Holiday.dotx`.
- In claudia's words a spreadsheet is a "table", as in "claudia makes a table of it"; the glossary avoids the other word.

## Changed in other slices

- J: `a_file_is_what_is_in_it_whatever_it_is_called` reads every test file of each format with the reader of the other, not three. No code.
- E and G: the tests over real connections (`import_files.rs`, `export_files.rs`) run the scenarios about a file's content once for each format.
- F and H: what the browser tests of the dialogs begin with moved to `harness/office-tests.ts`, which both formats use.

## Not done

- Nobody has opened an exported OpenDocument text in Word (`doc/open-points.md`).
- An Excel or PowerPoint file called `.docx` "is not a Word file"; what it is, is not said, as nothing reads such files yet.
- Of the import and export dialogs, the test language `xx.json` has only what this slice and slice J added.

## Mutants

`cargo mutants` on the changed code of `claudia-server` and `claudia-protocol`, under a cap of 12 GB: 20 mutants, 8 of which do not build. None survives.

## Dependencies

None new.
