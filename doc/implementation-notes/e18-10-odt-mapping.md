# E18.10 · OpenDocument texts and the text of a compose

Slice J of `doc/notes/e18-10-build-plan.md` (Taiga #1234, #1235), over the library (`e18-10-odf.md`) and beside the mapping of Word files
(`e18-10-mapping.md`). The decisions are D3283 (what each thing is), D3284 (why a file can't be read) and D3285 (where the two formats differ), all
agreed by the owner on 2026-12-29.

| Where, in `crates/claudia-composes-office/src` | What |
| --- | --- |
| `odt.rs` | `OdtFormat`: `.odt` and `.ott` in, `.odt` out |
| `odt/parts.rs`, `odt/pages.rs` | The file from its text to what stands beside it; notes; pages, headers and footers |
| `odt/blocks.rs` | `OdtText`, a text while it is read: paragraphs, lists, sections, indexes. `show` is the one way for words, `lose` the one for losses |
| `odt/items.rs`, `fields.rs`, `tables.rs`, `shapes.rs`, `controls.rs`, `changes.rs` | What stands in them |
| `odt/unknown.rs`, `odt/meanings.rs` | What the library does not know, and the table of names |
| `open_fields.rs`, `signs.rs`, `last_change.rs`, `words_look.rs`, `write_blocks` in `whole_text.rs` | Moved out of `docx/`, as both formats need them: Word's fields (LibreOffice keeps them under Word's names), fonts of signs, changes next to each other, how words look, writing until somebody stops it |

## For slice K

```rust
OfficeFileFormat::of::<OdtFormat>()   // the entry in the list of formats
```

- **Ask Word and OpenDocument in either order.** Each says `NotThisFormat` of the other's files, a Word file with a password included
  (`a_file_is_what_is_in_it_whatever_it_is_called`). A file cut in half is `Damaged` for the first that is asked.
- **Two new reasons** (D3284): `OtherKind(kind)` and `SingleXmlFile(kind)`, with `OfficeFileKind`: `Text`, `Spreadsheet`, `Presentation`, `Other`.
  `imports/reading.rs` goes on to the next format for both, as for `NotThisFormat`, and then says what it says today. K keeps the reason and
  tells it if no format reads the file.
- **The words for earlier versions** are there, in English and German. In the test language `xx.json` they are too, but the other words of the import dialog are not.
- `.ott` is read as any text, and `is_template` is not needed.
- The made-up slides of the server's tests use odt's code (`FileFormat::Odt`), and need another once the format is listed.
- `ReadError::TooLarge` for `too-much-text.odt` comes after about 2 s in a debug build.

## What must hold for OpenDocument

| Point | Proven by, in `tests/odt` where no other file is named |
| --- | --- |
| Deleted words are nowhere in the creating step | `must_not_break_deleted_words_are_nowhere_in_what_is_made`, `must_not_break_nothing_that_was_taken_out_comes_back` (27 things between two marks), `must_not_break_what_the_list_of_changes_keeps_is_no_text` |
| Earlier versions are counted, and nowhere | `must_not_break_earlier_versions_are_nowhere_in_what_is_made` |
| What is around a deletion stays, also across a table | `what_is_around_something_taken_out_is_one_paragraph`, `a_deletion_can_end_within_a_table`, `a_mark_in_a_text_of_its_own_ends_nothing_outside` |
| The same words for the same thing | `must_not_break_the_same_text_as_a_word_file_says_the_same`; with what LibreOffice saves, `must_not_break_a_text_saved_in_both_formats_says_the_same` in `libreoffice.rs` |
| A plain letter loses nothing | `must_not_break_a_plain_letter_from_libreoffice_loses_nothing`, and the same test in `libreoffice.rs` |
| Why a file can't be read | `a_file_that_cant_be_imported`, `a_small_file_that_unpacks_to_something_enormous` |
| There and back it is the same text | `whatever_a_person_can_type_goes_there_and_back`, `must_not_break_a_text_exported_and_imported_again_is_the_same_text` |
| Nothing but the text leaves | `must_not_break_nothing_but_the_text_is_in_the_file` |
| LibreOffice reads every export | `must_not_break_libreoffice_reads_what_was_written_as_opendocument`, `a_word_corrected_in_libreoffice_comes_back`, `libreoffice_reads_a_very_long_text`, `a_word_file_goes_on_as_an_opendocument_text`, all in `libreoffice.rs`; `libreoffice_saves_the_same_text` of `claudia-odf` runs in the same CI job |
| Nothing unknown is dropped in silence | `what_no_table_has_is_something_unknown`; `cargo xtask mappings` |
| An untrusted file costs no more than others | `must_not_break_rows_that_stand_for_many_come_as_often_and_empty_ones_end_at_once`, `must_not_break_the_deepest_file_fits_the_stack_of_a_thread`, `reading_very_many_headers_can_be_stopped` |
| Exchange values know no format, the library no claudia | `cargo xtask layering` |

## The scenarios of `opendocument.feature`

All of them have a test in `tests/odt/scenarios.rs`, `tests/odt/export.rs` or `tests/libreoffice.rs`, but for what a person does in the window: choosing a file and
another one, "no new document yet", the file's name, the list of formats. Those are slice K's.

## The same text in both formats

275 texts, the local corpus and the golden files, saved by LibreOffice 26.2 in each format; 274 can be read in both.

| | |
| --- | --- |
| Reports of the odt with "something unknown" | 0 |
| The same words | 251 |
| The same kinds of losses | 214 |

To do it again: a folder with `odt` and `docx` in it, and
`CLAUDIA_TWIN_CORPUS=<folder> cargo test -p claudia-composes-office --test odt corpus -- --nocapture`; `CLAUDIA_TWIN=<name>` shows one closely.

**Where they differ,** it is in what LibreOffice writes (D3285). Of the kinds: the look, told of only in the Word file (42), as LibreOffice repeats
there what the style says; tables that float, which are in a text box in odt (12); a page that begins with another kind of page (5); six single ones. Of
the words: floating tables come after the paragraph in odt and before it in Word, and LibreOffice puts empty paragraphs around column breaks into Word files.

**Where counts differ:** headers and footers, as a Word file has them for each section, and an odt for each kind of page, with one for left pages only if it is
switched on. Tracked changes agree in the files at hand; both join those of one kind, author and time that follow each other in the text.

## Assumptions

- What a field drawn over the text says stands in the line if the field does (`as-char`), else after the paragraph.
- Several entries chosen in a list are joined with a comma.
- A hidden column is one stretch of hidden words, however many cells it has.
- The blanks at the start of a note go with its number, as for Word: files that came from Word have one there.
- Where a picture leads to when it is clicked on is gone with the picture. Titles and descriptions of drawings are too, as for Word.
- A table whose rows were all deleted is still told of as a table, as in a Word file.
- An unknown attribute of something that is told of as a whole belongs to it. One of a paragraph or of words is something unknown.

## Limits

- Headers of kinds of pages that no paragraph uses are told of (`doc/open-points.md`), and so is their layout.
- A page break in the style of a table's row is not told of.
- No file of Word, Google Docs or an older LibreOffice was at hand, and no real file with a password or with earlier versions among the tests.
- Nobody has opened an exported file in Word.

## Changed in other slices

- `claudia-odf`: see "Added by slice J" in `e18-10-odf.md`.
- `claudia-office`: `LossKind::EarlierVersion`, `ReadError::OtherKind` and `SingleXmlFile`.
- `claudia-server`: the new kind of loss to the protocol, and the two reasons in `imports/reading.rs`; what a person reads is as before.
- The mapping of Word files: code moved out of it, nothing it does. The 303 files of the local corpus give as many reports of each kind as before.
- Test files: `text-box.odt`, `page-number.odt`, `tracked-changes-in-words.odt`.

## Mutants

`cargo mutants` on the changed code of the three crates: 424 mutants, 31 of which do not build. None survives: six did at first, five of them have a
test now and one showed a count that was never reached and is gone. Three run into the time limit, loops that never end, which is how the tests notice
them. No build was killed (no `SIGKILL` in the logs, cap 24 GB).

## Dependencies

None new. No code comes from the Python core.
