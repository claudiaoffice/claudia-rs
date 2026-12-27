# E18.10 · Word files and the text of a compose

Slice D of `doc/notes/e18-10-build-plan.md` (Taiga #1233, #1236, #1237), over the package (`e18-10-package.md`), the exchange values
(`e18-10-exchange.md`) and the Word library (`e18-10-word.md`). The decisions are D3252, with the whole table of losses, and D3253, both agreed by the owner on 2026-12-27.

| Where | What |
| --- | --- |
| `claudia-office`, `office_format.rs` | `OfficeFormat`, `PieceReader`, `PieceWriter`, `OfficeFile`, `ReadError`, `WriteError` |
| `claudia-composes-office`, `lib.rs` | `read_text`, `write_text`, `ImportedText`; `WordFormat` is docx |
| … `text_draft.rs`, `let_go.rs`, `whole_text.rs` | What odt needs too: joining paragraphs, boxes and notes, counting losses and their spots, the size limit; the reasons for leaving something out; a text as one piece |
| … `docx/` | Word alone: `parts` (the file), `blocks` (paragraphs, tables), `runs`, `fields`, `changes`, `drawings`, `signs` (fonts), `unknown`, `meanings` (the table of names), `writing` |
| `xtask`, `mappings.rs` | The check of the mapping crates; a step of the gate, and `cargo xtask mappings` alone |

## For slice E

```rust
let limits = ReadLimits { stop: StopSignal::new(move || cancelled.load(Ordering::Relaxed)), ..ReadLimits::default() };
match read_text::<WordFormat>(&bytes, limits) {
    Ok(ImportedText { text, report }) => { /* show the report; on Import: text.creating_step(), ImportRecord::new(name, WordFormat::FILE_FORMAT, report) */ }
    Err(error) => { /* ReadError: NotThisFormat, PasswordProtected, Damaged, TooLarge, Stopped */ }
}
let OfficeFile { bytes, report } = write_text::<WordFormat>(text, StopSignal::never())?;
```

- `creating_step` never fails for an imported text: one that is too long was refused as `TooLarge`.
- It needs 2 MiB of stack, as a thread has by default, for the deepest file within the default limits, in a debug build too.
- It computes and never waits: run it off the document hosts' tasks. The stop signal is asked while the file is read and written.
- `ReadError` may be logged. A `Loss` may be in its `Debug` form, which leaves out its details.
- That a file is "a picture with another name" (mock 1, G) is more than `NotThisFormat` says. Whoever wants to say it looks at the
  first bytes.
- Give the bytes to the reader of the format that the file is, whatever its name ends in. With docx alone that is the only one.

## For slice F

Words are needed for ten new kinds: `Drawing`, `Chart`, `EmbeddedFile`, `DigitalSignature`, `PageLayout`, `Link`, `UpdatingField`,
`Formula`, `Symbol`, `HiddenText`. `FormField` and `UpdatingField` can be gone as well as changed, `SomethingUnknown` too. The count of
`TextLook` and `PageLayout` is always 1 and says nothing. D3252 has what each means. The words for `TextLook` should name the numbers
in front of lines, those for `Formula` that it is worth a look.

## For odt

`TextDraft` takes `say`, `end_paragraph`, `add_box`, `append` for notes, `lose`, `lose_beside`, and `finish` gives the text and the report.
A new kind of loss makes `is_all_one` ask whether it is one line without a count. `LetGo` has the reasons; a table like `meanings.rs`
is odt's own.

## The scenarios

| Scenario | Test in `tests/word/scenarios.rs` | Left for the window |
| --- | --- | --- |
| A report with two footnotes | `must_not_break_a_report_with_two_footnotes` | no document before Import; the file in the folder |
| Ana cancels; the Word file stays as it is; there is a "Report" already | — | all |
| Nothing is lost | `nothing_is_lost` | no further question |
| What is gone comes before what is changed | `what_is_gone_comes_before_what_is_changed` | |
| Many of one kind are one line | `many_of_one_kind_are_one_line` | |
| Bold words, headings and lists | `bold_words_headings_and_lists_until_claudia_has_them` | |
| Something claudia has no name for | `something_claudia_has_no_name_for` | |
| Words inside something claudia doesn't have yet | `must_not_break_words_inside_something_claudia_doesnt_have_yet` | |
| The words of a table come row by row | `the_words_of_a_table_come_row_by_row` | |
| Changes Ben tracked come in as if accepted | `must_not_break_changes_ben_tracked_come_in_as_if_accepted` | |
| Comments, headers and footers stay out | `comments_headers_and_footers_stay_out` | |
| A file that can't be imported | `a_file_that_cant_be_imported` | choosing another file |
| The open documents don't notice | — | all, slice E |
| A small file that unpacks to something enormous | `a_small_file_that_unpacks_to_something_enormous` | goes on running |
| A file with macros | `a_file_with_macros` | |
| A file that points to the internet | `a_file_that_points_to_the_internet` | |

## What must hold for six formats

| Point | Proven by |
| --- | --- |
| 3 · What repeats goes one after the other | `a_workbook_goes_through_one_row_at_a_time`, `reading_and_writing_stop_between_two_pieces` |
| 4 · Order counts | `must_not_break_every_word_comes_in_once_and_in_its_place` |
| 5 · `Unread` is asked where it was found | the same, `what_no_table_has_is_something_unknown`; the check, `must_not_break_a_pattern_that_passes_over_something_is_refused` |
| 6 · Exchange values know no format | Nothing was added to `claudia-exchange`; the layering check |
| 7 · `LossKind` grows without the crates below | Ten kinds more, and no crate below `claudia-office` changed for them |
| 8 · File libraries use only each other | The layering check, `cargo xtask layering` |

Points 1 and 2 are about the package. The trait was also tried on slides with pictures: `a_picture_travels_as_a_handle_with_its_bytes_beside_it`.

## The local corpus

`CLAUDIA_WORD_CORPUS=<folder> cargo test -p claudia-composes-office --test word corpus -- --nocapture` reads a folder that is not in the
repository, and `CLAUDIA_WORD_KIND=Drawing` names the files with one kind. The 303 Word files of LibreOffice and Apache POI:

| | Without the table | With it |
| --- | --- | --- |
| Reports that say "something unknown", of 283 | 277 | 3 |
| Lines in a report | 2.8 | 1.8 |
| Reports without a loss | 4 | 25 |

Most of it came from revision numbers (`rsid…`, `paraId`, `textId`), spelling marks, bookmarks, and the relationships to settings, fonts,
properties, theme and web settings. The 3 left have an element where Word has none, such as the end of a line outside any paragraph.
Most often lost: the look (136 files), tables (58), headers and footers (48), page layout (41), drawings (38), pictures (36), text
boxes (30). They are files made to test programs, so ordinary ones will have less. 20 files are refused: 16 damaged, 2 with a
password, 1 nested too deep, 1 no Word file.

## Changed in slices A to C

- Package: `StopSignal::check` is public, for whoever writes.
- Exchange: `bytes_in_creating_step`, so that an import counts as the creating step does. The test of the largest record allows 42 KiB
  instead of 32, as there are more kinds (`doc/open-points.md`).
- Word library: `PageSize` and `SectionColumns` of a section; `names_inside`, which says what a drawing is made of; formulas with `/`, `^`,
  `_`, `√` and brackets; `BodyEnd` can be taken apart field by field.

## Assumptions

- The spot of a footnote is where the text refers to it. Losses beside the text have none.
- An empty cell leaves no line. Empty paragraphs of the running text stay.
- A field inside another, and a link inside a field, belong to the outer one.
- Changes next to each other of one kind, author and time are one. Word writes one edit as many.
- The look of a style is not asked for in notes: Word gives each note one. Bold words in a note count.
- The default style and the document's defaults are no look, whatever they say. A letter all in another font by its default style loses that
  without a word.
- The titles of content controls go into the report as details, as "Birthday". Web addresses and hidden words do not.

## Not done

- Nobody has opened an exported file in Word (`doc/open-points.md`).
- Words of charts, diagrams and whole files inside the file do not come in. The owner's rule is that words survive; these are named
  as gone (D3251, D3252).
- Signs of Webdings, Wingdings 2 and 3, and the rarer ones of Wingdings and Symbol read `�`.

## Dependencies

`syn` 3 and `proc-macro2` in `xtask`, to read Rust code for the check. Both were in the build, by `serde` and others; MIT or Apache-2.0.
The alternative was to search the text of the files, which cannot tell `..` in a pattern from a range.

No code comes from the Python core.

## Mutants

`cargo mutants` on the slice's code: 372 mutants, 32 of which do not build. None survives: those that did have a test now, or showed code
that did nothing and is gone. Five run into the time limit, loops that never end, which is how the tests notice them.

A memory cap needs a `TMPDIR` on a disk and outside the repository. Where `/tmp` is in memory, what is built there counts against the
cap, builds are killed, and `cargo mutants` calls such a mutant "unviable": look for `SIGKILL` in `mutants.out/log`.
