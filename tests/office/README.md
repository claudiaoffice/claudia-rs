# office

Small office files, each with one or two things in it, for the scenarios of import (`doc/specs/e18-10/word-import.feature`,
`opendocument.feature`, `page-in-files.feature`).
The golden files (`../golden/`) have none of these. Unlike a golden file, one here has no export to compare with.

The files are written by a script, not by an office program, so that everything in them is there on purpose. LibreOffice
opens all but those that nobody should be able to open.

| File, in `docx/` | What is in it |
| --- | --- |
| `letter` | Four plain paragraphs, one of them empty; nothing else |
| `letter-of-libreoffice` | Plain paragraphs with the properties LibreOffice gives each, which say nothing |
| `report`, `report-strict` | Three paragraphs and two footnotes; the second in the namespaces of strict OOXML |
| `forty-footnotes`, `endnotes` | 40 footnotes; one endnote |
| `comments-header-table` | 3 comments, a header and a table |
| `comment-header-footer` | The comment "Really?", the header "Draft", the footer "Page 1" |
| `look` | A heading, bold words and a list |
| `something-unknown` | Elements of a namespace nobody knows, with words in them, and a formula |
| `words-in-table`, `-form-field`, `-text-box`, `-footnote` | "Meet me at noon" in each; in the text box twice, as Word does |
| `table-of-bread`, `nested-table` | The rows "Bread, 2" and "Milk, 1"; a table in a cell of another |
| `tracked-changes` | Words, a paragraph mark and a row deleted and added, words moved, a changed look |
| `fields` | A page number, a field in the code of another, one over two paragraphs, a drop-down list without a result, an index entry |
| `content-controls` | Around a paragraph, a run, a cell, a row and in each other; one with a placeholder |
| `special-characters` | Hyphens, tabs, breaks, symbols, spaces that count and do not, a link |
| `letter-paper` | Letter paper, margins of 2 cm at the sides and 3 cm above and below |
| `page-number-at-the-right` | A footer with only the number of the page, at the right edge |
| `footer-with-words` | The footer "Draft, page 3", its number a field |
| `wide-page-between` | A wide table on a landscape page between two upright ones |
| `margins-without-room` | Margins that leave less than 1 cm between them |
| `two-columns`, `page-border`, `room-for-binding` | An A4 page with one of these |
| `macro` | A stand-in for a macro, in its part. It is not one and cannot run |
| `picture-from-the-internet` | A picture at `https://example.invalid/`, an address that never exists |
| `password` | **Not a really encrypted file:** a compound file with the two entries of one, both of zeros |
| `damaged` | The first half of `report` |
| `Holiday` | A picture (PNG) under the name of a Word file |
| `too-much-text` | 150,000 lines: 5.2 million characters in 85 KB, which is beyond what one import takes |
| `unpacks-to-very-much` | 67 KB that unpack to 64 MiB of blanks |

| File, in `odt/` | What is in it |
| --- | --- |
| `letter` | Four plain paragraphs, one of them empty; nothing else |
| `letter-of-libreoffice` | The same with all that LibreOffice puts around it, which says nothing: styles, revision numbers, settings, an empty list of macros |
| `report`, `endnotes` | Three paragraphs and two footnotes; one endnote |
| `comments-header-table` | 3 comments, a header and a table |
| `comment-header-footer` | The comment "Really?" on a word, the header "Draft", the footer "Page 1" |
| `header-with-changes` | A header with a word taken out, a hidden one for the pages on the left, and a footer with a page number |
| `look`, `pages` | A heading, bold words and a list; a page break and two columns |
| `hidden` | Words hidden by their look, by a style, by a section and by a field |
| `ruby`, `link`, `page-number` | Words with others above them; a link; the number of the page |
| `something-unknown` | Elements of a namespace nobody knows: with a paragraph, in a line, with words alone |
| `sections-and-lists` | A section in another, a list in another, a numbered paragraph |
| `words-in-text-box`, `text-box` | "Meet me at noon" in a frame, and words in a shape; only the first |
| `table-of-bread`, `nested-table` | The rows "Bread, 2" and "Milk, 1"; a table in a cell of another |
| `tracked-changes` | Words, a paragraph mark and a row deleted and added, words moved, a changed look; a deletion between two marks |
| `tracked-changes-in-words` | A word deleted and one added, in one line |
| `two-earlier-versions` | The text, and two whole files of what it was before |
| `fields`, `form-fields`, `content-controls` | A page number, dates, a table of contents, a field with a code; fields to fill in, of each family |
| `special-characters` | Hyphens, tabs, breaks, blanks that count and do not |
| `letter-paper`, `page-number-at-the-right`, `footer-with-words`, `wide-page-between`, `margins-without-room`, `two-columns`, `page-border`, `room-for-binding` | As in `docx/` |
| `drawings`, `objects` | A picture in two forms, a group, curved letters; a formula, a chart, a table and an old object of other programs |
| `macro`, `signed` | A stand-in for a macro, and for a signature. They are none |
| `picture-from-the-internet` | A picture at `https://example.invalid/`, an address that never exists |
| `Letterhead.ott` | A template with the paragraph "Dear" |
| `table.ods`, `presentation.odp`, `flat-letter.fodt` | A table, a presentation, and the letter as a single XML file |
| `password`, `password-of-each-part` | Stand-ins with the manifest that LibreOffice writes since 2024, and with the one from before |
| `damaged`, `Holiday` | The first half of `report`; a picture |
| `too-much-text` | 150,000 lines: 5.2 million characters in 86 KB, which is beyond what one import takes |
| `unpacks-to-very-much` | 69 KB that unpack to 64 MiB of blanks |

## Writing them

```sh
python3 tests/office/make.py            # writes the files
python3 tests/office/make.py --check    # says which are not as they would be written
```

It needs Python 3.12 or later and nothing else, and writes the same bytes on every system: `package.py` packs nothing
with `zlib`, whose output differs between versions. Another file is one more entry in `word.py` or `odt.py`. A file made by hand is
not kept: the check names it.
