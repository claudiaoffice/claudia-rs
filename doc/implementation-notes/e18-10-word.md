# E18.10 · Word files

Slice C of `doc/notes/e18-10-build-plan.md` (Taiga #1233, #1236, #1237), on `claudia-office-package`. The decisions are D3250
and D3251, both agreed by the owner on 2026-12-27, over D3240 to D3246.

| Item | Where | What it is |
| --- | --- | --- |
| `OoxmlFile`, `OoxmlWriter` | `claudia-ooxml`, `ooxml_file.rs`, `ooxml_writer.rs` | Parts found by relationships, what nobody followed, and writing both |
| `AlternateContent`, `read_alternatives` | `claudia-ooxml`, `alternate_content.rs` | One form of several, for any list of any format |
| `ContentTypes`, `RelationshipType`, `OnOff`, `namespaces` | `claudia-ooxml` | What else the three formats share |
| `WordFile`, `WordPart`, `BodyReader`, `PartReader` | `claudia-docx`, `word_file.rs` | The parts of a file, each read one item after the other |
| `Block`, `ParagraphItem`, `RunItem`, … | `claudia-docx`, `block.rs`, `paragraph.rs`, `run.rs`, `properties.rs`, `parts.rs` | Word's words as declared types |
| `ShownWords`, `inside`, `StyleRules` | `claudia-docx`, `shown_words.rs`, `inside.rs`, `styles.rs` | What Word makes of them |
| `write_word_file`, `Paragraph::of_words` | `claudia-docx`, `writer.rs` | A new file |
| The Word files of the scenarios | `tests/office/` | Written by a script; its README says what is in each |

## For the mapping

`crates/claudia-docx/tests/reading/mod.rs` is a small mapping that reads any file as if all changes were accepted. In short:

```rust
let file = WordFile::open(bytes, limits)?;           // NotAWordFile, or Unreadable with the reason
let styles = file.styles()?;                         // its own `unread` too
let rules = styles.rules();
for part in file.parts() {
    match part {
        WordPart::Body(part) => {
            let mut body = part.read()?;
            let mut words = body.shown_words();      // one for each text; a text box: words.for_text_within()
            while let Some(block) = body.next_block()? { /* below */ }
            let end = body.finish()?;                // sections, and what is unread around the text
        }
        WordPart::Footnotes(part) | WordPart::Endnotes(part) => { /* next_item, Note::is_written, Note::id */ }
        WordPart::Comments(part) => { /* count them */ }
        WordPart::Header(part) | WordPart::Footer(part) => { /* a loss only if it has words: Word writes empty ones */ }
        WordPart::Macros => { /* a loss */ }
    }
}
let rest = file.unread();                            // last: relationships nobody followed, parts nobody read
```

A paragraph's items are runs, links, fields, content controls and tracked changes. For each item of a run, in order:
`words.of(&item)` gives the words; then the item itself says what else it is, such as `RunItem::FootnoteReference(note)`. Of a
`Block::Table(table)` the rows are `TableItem::Row`, and `row.is_removed()` is a row that a tracked change took out. For
`Unread`: `inside(&unread)?` gives the words in it, in its place, and its name says which loss it is.

- **Feed `ShownWords` every item that is not taken out,** also those without words: they carry the fields. Leave out what is in
  `Deleted` and `MovedFrom`.
- **`joins_the_next`** on a paragraph's properties: the next paragraph goes on in the same line.
- **A drawing:** its frame is `Drawing`, and what it shows is `Unread` in `GraphicData`: `pic`, `wsp`, `chart`. Its size and place
  are `Unread` around it, and harmless. `file.follow_all_in(&unread)` answers for the picture's part, else it is reported once
  more as a relationship.
- **`AlternateContent`:** use `items` and `unread`. `not_taken` is the same once more. `skipped` with a fallback taken may be a loss
  (a chart shown as a picture) or none (an emoji shown as a letter).
- **Notes** come in the order of the file, not of the text: `RunItem::FootnoteReference` has the order. A note whose reference
  was taken out is gone too.
- **The look:** `StyleRules::has_look` and `run_has_look`. The `unread` of `RunProperties` and `ParagraphProperties` is then all look,
  except what the two say nothing about.
- **Hidden words** are given like others. `StyleRules::hides` says which they are.

## Where each scenario's file is

| Scenario | File in `tests/office/docx` |
| --- | --- |
| A report with two footnotes, Ana cancels, the Word file stays as it is, there is a "Report" already | `report` (as `Report.docx`), `report-strict` |
| Nothing is lost | `letter`, `letter-of-libreoffice` |
| What is gone comes before what is changed | `comments-header-table` |
| Many of one kind are one line | `forty-footnotes` |
| Bold words, headings and lists | `look` |
| Something claudia has no name for | `something-unknown` |
| Words inside something claudia doesn't have yet | `words-in-table`, `words-in-form-field`, `words-in-text-box`, `words-in-footnote` |
| The words of a table come row by row | `table-of-bread`, `nested-table` |
| Changes Ben tracked come in as if accepted | `tracked-changes` |
| Comments, headers and footers stay out | `comment-header-footer` |
| A file that can't be imported | `password`, `damaged`, `too-much-text`, `Holiday` |
| The open documents don't notice | `damaged`, `too-much-text` |
| A small file that unpacks to something enormous | `unpacks-to-very-much` |
| A file with macros | `macro` |
| A file that points to the internet | `picture-from-the-internet` |

`endnotes`, `fields`, `content-controls` and `special-characters` are for what #1236 names beyond the scenarios.

## What must hold for six formats

| Point | Proven by |
| --- | --- |
| 1 · No format's words below its library | `claudia-ooxml` has no word of docx, xlsx or pptx; `the_golden_files_of_all_three_formats_are_followed_to_their_main_parts`, `it_is_read_the_same_way_on_a_slide_and_in_a_sheet` |
| 3 · What repeats is read one after the other | `a_very_long_text_is_read_one_paragraph_at_a_time`; a table is held whole |
| 4 · Order counts | `special_characters_are_words_too`, `content_controls_are_seen_through_at_every_level`; `known_things_inside_something_unknown_are_found_whole_and_in_order`; the check of every part finds a changed order |
| 5 · `Unread` sits where it was found | `must_not_break_nothing_is_lost_of_any_part_of_a_word_file`, `must_not_break_every_relationship_and_part_is_followed_or_unread`, `what_is_unknown_in_it_is_kept_in_its_place` |
| 8 · Nothing of claudia's but each other | The two `Cargo.toml`: `claudia-office-package`, and `claudia-ooxml` for `claudia-docx`. The layering check comes with slice B |

Points 2, 6 and 7 are about other crates.

## The check that nothing is lost

It runs over every part that is read (text, notes, comments, headers, footers, styles, relationships, content types) of the 20
golden Word files and the 22 made ones that can be read, `too-much-text` aside. These findings are right, and
`word_files.rs` names each: white space between elements; `1`, `0`, `on` and `off` written as `true` and `false`; the order of
headers and footers in a section, of the properties of a paragraph or a run, and of a row's `tblPrEx` and `trPr`.

## The local corpus

`CLAUDIA_WORD_CORPUS=<folder> cargo test -p claudia-docx --test word_files corpus -- --nocapture` reads the files of a folder that
is not in the repository. With the 303 Word files of LibreOffice and Apache POI, about 10 s in a debug build:

- 283 are read. Their words were compared once with those a separate script took from the XML: the same in all, but for the
  symbols (`w:sym`), which the script did not know.
- 20 are refused, rightly: 13 are broken zips, most of them made by a fuzzer; 3 have broken XML or an entity of their own; 2
  have a password; one is no zip; one nests elements 15,000 deep.
- No crash. Nothing was lost beyond the findings above, but for one file (`tdf108849.docx`) whose body describes its last
  section three times, which the check pairs wrongly.
- Unread most often, with the number of files: relationships to `core-properties`, `settings` (266), `extended-properties` (265),
  `fontTable` (264), `theme` (250), `webSettings` (237), `stylesWithEffects` (66), `numbering` (58), `image` (56), `customXml` (46);
  the attributes `rsidR`, `rsidRDefault` (231), `Ignorable` (172), `rsidP` (138), `rsidRPr` (114), `paraId`, `textId` (42); the elements
  `bookmarkStart`, `bookmarkEnd` (129), a drawing's `extent`, `docPr` (83) and `effectExtent` (82), `tblPr` (58), `tblGrid` (56),
  `proofErr` (39), `pic` (37), `lastRenderedPageBreak` (29), `wsp` (27). In properties: `sz` (73), `szCs` (60), `tcW`, `b` (54),
  `spacing` (49), `ind` (40), `color` (37), `numPr` (26).

## Assumptions

- Spaces at the ends of a `w:t` count only with `xml:space="preserve"`, on it or on the part's root. A line feed in it is a space, and
  so is a tab when spaces do not count. LibreOffice does the same with the corpus' files for it.
- Words that stand right in a field's code are shown, and the result of a field in the code of another is not.
- A drop-down list without a result shows its chosen entry. Some programs write both, which counts once.
- A page or column break ends a line. A symbol of a sign font (U+F000 to U+F0FF) is given as it is.
- Of two readings above and below each other (`w:ruby`), the base is the text. Which one comes in is the mapping's choice.
- A style that is not in the file counts as none. Hiding by a character style and by a paragraph style cancel each other, as
  Word's toggles do.
- An old `.doc` and any package without a main part are "no Word file". A package whose main part is missing is damaged.
- Several bodies in one file are read one after the other; `BodyEnd::bodies` says so.

## Limits

- The words of an `w:altChunk` (a whole document in another part), of charts and of SmartArt lie in other parts and do not
  come in. Each is named.
- A table, a note and a comment are held whole. So is a content control around the whole text.
- 1.5 MiB of stack is enough for anything within the default depth, in a debug build. A caller with less has to lower
  `ReadLimits::depth`.
- `tests/office/docx/password.docx` is a stand-in with the entries of an encrypted file. The corpus has two real ones, which are
  recognised.
- The new file was opened in LibreOffice 26.2, which shows the text as it was written. Nobody has opened it in Word yet.

## For xlsx and pptx

They get from `claudia-ooxml`: opening a file and its main part, following relationships, what is left unread, content types,
alternate content and writing. They add: their own namespaces (`also` the strict one), their types, `AlternateItem` for each of
their lists, and a value that walks their parts. Themes, properties, drawings and charts become modules of `claudia-ooxml` with
the first story that needs them.

## Changed in the package crate

`Unread::attribute`, `Unread::text`, `XmlWriter::unread`, `XmlWriter::unread_child` and `Namespace::has_uri` are public, and
`XmlReader::namespace_of` is new, all for types written by hand such as `AlternateContent`. What is put back in the check now goes
to its place in whatever order it is given. Tests: `tests/hand_written_type.rs`.

## Mutants

`cargo mutants` on the changes found eight without a test, which have one now. One runs into the time limit: a loop that never
ends, but takes no more memory. Runs need a cap all the same, as the note of the package crate says.

## Dependencies

None new. No code comes from the Python core.
