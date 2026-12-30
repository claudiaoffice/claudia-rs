//! What the values know of Word's rules, on pieces of XML: looks, hidden words, what is inside something unknown, and new
//! files.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use std::io::Cursor;

use claudia_docx::{
    Block, Body, Cell, CheckBox, Document, FoundInside, NAMESPACES, NewPages, OpenError, Paragraph, ParagraphItem, Row,
    Run, RunItem, Shown, ShownWords, StyleRules, Styles, W, WordFile, WordPart, inside, write_word_file,
};
use claudia_office_package::{
    Error, PackageWriter, ReadLimits, Unread, UnreadKind, XmlReader, XmlType, conservation, xml_type,
};

const DECLARED: &str = "xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main' \
     xmlns:mc='http://schemas.openxmlformats.org/markup-compatibility/2006' \
     xmlns:a='http://schemas.openxmlformats.org/drawingml/2006/main' \
     xmlns:m='http://schemas.openxmlformats.org/officeDocument/2006/math' xmlns:v='urn:schemas-microsoft-com:vml' \
     xmlns:wps='http://schemas.microsoft.com/office/word/2010/wordprocessingShape' xmlns:x='urn:x'";

fn read<T: XmlType>(element: &str, inside: &str) -> T {
    let xml = format!("<w:{element} {DECLARED}>{inside}</w:{element}>");
    XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default())
        .read_root(&W, element)
        .unwrap()
}

fn paragraph(properties: &str) -> Paragraph {
    read("p", &format!("<w:pPr>{properties}</w:pPr>"))
}

fn run(properties: &str) -> Run {
    read("r", &format!("<w:rPr>{properties}</w:rPr>"))
}

#[test]
fn a_property_that_says_nothing_is_no_look() {
    let none = StyleRules::default();
    assert!(!none.run_has_look(&read("r", "")) && !none.has_look(&read("p", "")));
    for nothing in [
        "",
        "<w:b w:val='0'/><w:i w:val='false'/><w:strike w:val='off'/>",
        "<w:u w:val='none'/><w:color w:val='auto'/><w:vertAlign w:val='baseline'/>",
        "<w:lang w:val='de-DE' w:eastAsia='ja-JP' w:bidi='ar-SA'/><w:noProof/>",
        "<w:rFonts w:hint='eastAsia'/>",
        "<w:rFonts/>",
        "<w:rStyle w:val='NotInTheFile'/>",
        "<w:vanish/>",
    ] {
        assert!(!none.run_has_look(&run(nothing)), "{nothing}");
    }
    for something in [
        "<w:b/>",
        "<w:b w:val='1'/>",
        "<w:sz w:val='28'/>",
        "<w:rFonts w:ascii='Arial'/>",
        "<w:color w:val='auto' w:themeColor='accent1'/>",
        "<w:color x:val='auto'/>",
        "<w:shd w:val='0'><x:a/></w:shd>",
        "<x:glow/>",
    ] {
        assert!(none.run_has_look(&run(something)), "{something}");
    }
}

#[test]
fn a_paragraph_that_begins_where_lines_begin_has_no_look() {
    let none = StyleRules::default();
    for nothing in [
        "<w:bidi w:val='0'/><w:jc w:val='start'/><w:rPr><w:b/></w:rPr>",
        "<w:jc w:val='left'/>",
        "<w:pStyle w:val='NotInTheFile'/>",
        "<w:sectPr/>",
    ] {
        assert!(!none.has_look(&paragraph(nothing)), "{nothing}");
    }
    for something in [
        "<w:jc w:val='center'/>",
        "<w:jc w:val='odd'/>",
        "<w:bidi/>",
        "<w:bidi/><w:jc w:val='start'/>",
        "<w:numPr><w:numId w:val='1'/></w:numPr>",
        "<w:ind w:left='720'/>",
    ] {
        assert!(none.has_look(&paragraph(something)), "{something}");
    }
}

fn style(kind: &str, id: &str, more: &str, inside: &str) -> String {
    format!("<w:style w:type='{kind}' w:styleId='{id}' {more}>{inside}</w:style>")
}

#[test]
fn a_style_is_a_look_unless_it_is_the_default() {
    let heading = style("paragraph", "H1", "", "<w:name w:val='heading 1'/>");
    let strong = style("character", "Strong", "", "") + &style("character", "Usual", "w:default='1'", "");
    let marked: Styles = read(
        "styles",
        &(style("paragraph", "A", "w:default='1'", "")
            + &style("paragraph", "N", "", "<w:name w:val='Normal'/>")
            + &heading
            + &strong),
    );
    let named: Styles = read(
        "styles",
        &(style("table", "T", "w:default='1'", "")
            + "<w:style w:styleId='N'><w:name w:val='Normal'/></w:style>"
            + &heading),
    );
    let (marked, named) = (marked.rules(), named.rules());
    let of = |styles: &StyleRules, id: &str| styles.has_look(&paragraph(&format!("<w:pStyle w:val='{id}'/>")));
    assert!(of(&marked, "H1") && of(&marked, "N") && !of(&marked, "A"));
    assert!(of(&named, "H1") && !of(&named, "N"), "as LibreOffice writes it");
    assert!(!of(&named, "T"), "a style for tables is none for paragraphs");
    let run_of = |id: &str| marked.run_has_look(&run(&format!("<w:rStyle w:val='{id}'/>")));
    assert!(run_of("Strong") && !run_of("Usual") && !run_of("H1"));
}

#[test]
fn words_are_hidden_by_themselves_or_by_their_styles() {
    let vanish = "<w:rPr><w:vanish/></w:rPr>";
    let styles: Styles = read(
        "styles",
        &[
            style("paragraph", "Plain", "w:default='1'", ""),
            style("paragraph", "Hides", "", vanish),
            style(
                "paragraph",
                "Shows",
                "",
                "<w:basedOn w:val='Hides'/><w:rPr><w:vanish w:val='0'/></w:rPr>",
            ),
            style("paragraph", "Heir", "", "<w:basedOn w:val='Hides'/>"),
            style("paragraph", "Loop", "", "<w:basedOn w:val='Loop'/>"),
            style("character", "Secret", "", vanish),
        ]
        .concat(),
    );
    let hides = |of_paragraph: &str, of_run: &str| {
        let paragraph = paragraph(&format!("<w:pStyle w:val='{of_paragraph}'/>"));
        styles.rules().hides(paragraph.properties.as_deref(), &run(of_run))
    };
    let secret = "<w:rStyle w:val='Secret'/>";
    for (of_paragraph, of_run, expected) in [
        ("Plain", "", false),
        ("Plain", "<w:vanish/>", true),
        ("Plain", secret, true),
        ("Hides", "", true),
        ("Heir", "", true),
        ("Shows", "", false),
        ("Loop", "", false),
        ("Hides", "<w:vanish w:val='0'/>", false),
        ("Hides", secret, false),
    ] {
        assert_eq!(hides(of_paragraph, of_run), expected, "{of_paragraph} {of_run}");
    }
    assert!(!styles.rules().hides(None, &read("r", "")));
    let all: Styles = read("styles", &style("paragraph", "All", "w:default='on'", vanish));
    assert!(all.rules().hides(None, &read("r", "")), "the default style hides");
}

#[test]
fn a_box_is_checked_as_it_says_last() {
    let is_checked = |inside: &str| read::<CheckBox>("checkBox", inside).is_checked();
    assert!(is_checked("<w:checked/>"));
    assert!(is_checked("<w:default w:val='1'/>"));
    assert!(!is_checked("<w:default w:val='1'/><w:checked w:val='0'/>"));
    assert!(!is_checked(""));
}

#[test]
fn a_paragraph_whose_mark_is_gone_joins_the_next() {
    let joins = |mark: &str| {
        paragraph(&format!("<w:rPr>{mark}</w:rPr>"))
            .properties
            .unwrap()
            .joins_the_next()
    };
    assert!(joins("<w:del/>") && joins("<w:moveFrom/>"));
    assert!(!joins("<w:ins/>") && !joins("<w:moveTo/>") && !joins(""));
}

xml_type! {
    /// A type that knows nothing.
    pub struct Nothing {}
}

#[test]
fn a_cell_or_row_that_a_tracked_change_took_out_is_gone() {
    let cell = |change: &str| read::<Cell>("tc", &format!("<w:tcPr>{change}</w:tcPr>")).is_removed();
    assert!(cell("<w:cellDel/>") && !cell("<w:cellIns/>") && !read::<Cell>("tc", "").is_removed());
    let row = |change: &str| read::<Row>("tr", &format!("<w:trPr>{change}</w:trPr>")).is_removed();
    assert!(row("<w:del/>") && !row("<w:ins/>") && !read::<Row>("tr", "").is_removed());
}

/// What is found inside each child of something unknown, shown as words. Marks of tests: `[box]`, `|` for the end of a
/// paragraph.
fn found_in(children: &str) -> Vec<String> {
    let whole: Nothing = read("x", &format!("<x:whole>{children}</x:whole>"));
    let shown = |found: &FoundInside| match found {
        FoundInside::Block(Block::Paragraph(paragraph)) => format!("p:{}", words_of(&paragraph.items)),
        FoundInside::Block(Block::Table(_)) => "table".to_owned(),
        FoundInside::Block(Block::EmbeddedDocument(_)) => "document".to_owned(),
        FoundInside::Block(other) => panic!("{other:?}"),
        FoundInside::ParagraphItem(item) => format!("r:{}", words_of(std::slice::from_ref(item))),
        FoundInside::RunItem(item) => match ShownWords::default().of(item) {
            Shown::Words(words) => words.into_owned(),
            other => format!("{other:?}"),
        },
        FoundInside::TextBox(blocks) => format!("box:{}", blocks.items.len()),
        FoundInside::Words(words) => words.clone(),
        FoundInside::EndOfParagraph => "|".to_owned(),
    };
    inside(&whole.unread[0]).unwrap().iter().map(shown).collect()
}

fn words_of(items: &[ParagraphItem]) -> String {
    let runs = items.iter().flat_map(|item| match item {
        ParagraphItem::Run(run) => run.items.as_slice(),
        ParagraphItem::Link(link) => match link.items.as_slice() {
            [ParagraphItem::Run(run)] => run.items.as_slice(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    });
    let mut words = ShownWords::default();
    runs.filter_map(|item| match words.of(item) {
        Shown::Words(words) => Some(words.into_owned()),
        _ => None,
    })
    .collect()
}

const RUN: &str = "<w:r><w:t>a</w:t></w:r>";

#[test]
fn known_things_inside_something_unknown_are_found_whole_and_in_order() {
    let found = found_in(&format!(
        "<w:p>{RUN}</w:p><x:y>stray<w:tbl/><w:t>b</w:t></x:y>{RUN}<w:hyperlink>{RUN}</w:hyperlink><w:altChunk/>"
    ));
    assert_eq!(found, ["p:a", "table", "b", "r:a", "r:a", "document"]);
}

#[test]
fn what_stands_around_words_is_seen_through() {
    let found = found_in(&format!(
        "<w:sdt><w:sdtContent>{RUN}</w:sdtContent></w:sdt><w:ins>{RUN}</w:ins><w:tr><w:tc><w:p>{RUN}</w:p></w:tc></w:tr>"
    ));
    assert_eq!(found, ["r:a", "r:a", "p:a"]);
}

#[test]
fn what_nobody_sees_is_not_found() {
    let nobody = format!("<w:del>{RUN}</w:del><w:moveFrom>{RUN}</w:moveFrom><w:rPrChange>{RUN}</w:rPrChange>");
    assert_eq!(found_in(&nobody), Vec::<String>::new());
    let others = format!("<x:del>{RUN}</x:del><x:rPrChange>{RUN}</x:rPrChange>");
    assert_eq!(found_in(&others), ["r:a", "r:a"], "of others nobody knows that");
}

#[test]
fn properties_have_no_words() {
    let stops = "<w:tabs><w:tab w:val='left' w:pos='720'/></w:tabs>";
    let properties = format!("{stops}<w:pPr>{stops}</w:pPr><w:rPr>{RUN}</w:rPr><w:tblPr>{RUN}</w:tblPr>");
    assert_eq!(found_in(&properties), Vec::<String>::new());
    assert_eq!(
        found_in(&format!("<x:tabs>{RUN}</x:tabs><x:aPr>{RUN}</x:aPr>")),
        ["r:a", "r:a"]
    );
}

/// An imported file is untrusted: a long chain of styles must not be walked again for every run.
#[test]
fn a_long_chain_of_styles_is_walked_once() {
    const MANY: usize = 20_000;
    let chain: String = (0..MANY)
        .map(|n| {
            style(
                "paragraph",
                &format!("s{n}"),
                "",
                &format!("<w:basedOn w:val='s{}'/>", n + 1),
            )
        })
        .collect();
    let last = style("paragraph", &format!("s{MANY}"), "", "<w:rPr><w:vanish/></w:rPr>");
    let rules = read::<Styles>("styles", &(chain + &last)).rules();
    let first = paragraph("<w:pStyle w:val='s0'/>");
    let run = read("r", "");
    for _ in 0..MANY {
        assert!(rules.hides(first.properties.as_deref(), &run));
    }
}

#[test]
fn words_in_drawings_and_formulas_are_found() {
    let found = found_in(
        "<a:p><a:r><a:t>one</a:t></a:r><a:br/><a:r><a:t>two</a:t></a:r></a:p><m:r><m:t>x</m:t></m:r>\
         <v:shape><v:textbox><w:txbxContent><w:p/><w:p/></w:txbxContent></v:textbox></v:shape>\
         <v:rect><v:textpath string='drawn' on='t'/></v:rect><v:textpath/><x:t>no words</x:t><x:br/><x:p/>",
    );
    assert_eq!(found, ["one", "\n", "two", "|", "x", "box:2", "drawn"]);
}

#[test]
fn of_alternate_content_inside_one_form_is_found() {
    let both = |requires: &str, fallback: &str| {
        found_in(&format!(
            "<mc:AlternateContent>words<mc:Choice Requires='{requires}'><w:t>new</w:t></mc:Choice>\
             <mc:Choice Requires='x'><w:t>newer</w:t></mc:Choice>{fallback}</mc:AlternateContent>"
        ))
    };
    let fallback = "<mc:Fallback><w:t>old</w:t></mc:Fallback>";
    assert_eq!(both("wps", fallback), ["new"]);
    assert_eq!(both("x", fallback), ["old"]);
    assert_eq!(both("x", ""), ["new"], "of two that nobody understands, one");
}

#[test]
fn what_is_no_element_has_no_more_than_its_characters() {
    let found: Paragraph = read("p", "stray<w:r x:a='1'/>");
    let ParagraphItem::Unread(stray) = &found.items[0] else {
        panic!("characters")
    };
    assert_eq!(inside(stray).unwrap(), [FoundInside::Words("stray".to_owned())]);
    let ParagraphItem::Run(run) = &found.items[1] else {
        panic!("a run")
    };
    let attribute: &Unread = &run.unread[0];
    assert_eq!(attribute.kind, UnreadKind::Attribute);
    assert_eq!(inside(attribute).unwrap(), []);
}

/// Must not break: E18.10. The key risk of nested tables and boxes: a small file overflows the stack, which ends the whole
/// program, with everybody's documents. A thread has 2 MiB; a caller needs some of it, and this build is not optimised.
#[test]
fn must_not_break_what_nests_as_deep_as_the_limits_allow_fits_the_stack() {
    let nested = |open: &str, close: &str, levels: usize, inside: &str| {
        let content = format!("{}{inside}{}", open.repeat(levels), close.repeat(levels));
        format!("<w:document {DECLARED}><w:body>{content}</w:body></w:document>")
    };
    let texts = [
        nested("<w:tbl><w:tr><w:tc>", "</w:tc></w:tr></w:tbl>", 41, "<w:p/>"),
        nested("<w:sdt><w:sdtContent>", "</w:sdtContent></w:sdt>", 62, "<w:p/>"),
        nested(
            "<mc:AlternateContent><mc:Choice Requires='wps'>",
            "</mc:Choice></mc:AlternateContent>",
            62,
            "<w:p/>",
        ),
        nested("<x:a>", "</x:a>", 125, "<w:p/>"),
        nested("<w:ins>", "</w:ins>", 125, "<w:p/>"),
        nested("<w:p><w:hyperlink>", "</w:hyperlink></w:p>", 1, &"<w:ins>".repeat(120))
            .replace("</w:hyperlink>", &format!("{}</w:hyperlink>", "</w:ins>".repeat(120))),
        nested(
            "<x:a><mc:AlternateContent><mc:Choice Requires='x'>",
            "</mc:Choice></mc:AlternateContent></x:a>",
            41,
            "",
        ),
    ];
    for text in texts {
        let reader = std::thread::Builder::new().stack_size(3 << 19).spawn(move || {
            let root = (&W, "document");
            conservation::check_streamed::<Document>(text.as_bytes(), root, NAMESPACES).unwrap();
            let body = text
                .split_once("<w:body>")
                .unwrap()
                .1
                .split_once("</w:body>")
                .unwrap()
                .0
                .to_owned();
            let whole: Nothing = read("x", &body);
            inside(&whole.unread[0]).map(|found| found.len())
        });
        reader.unwrap().join().unwrap().unwrap();
    }
}

fn word_file(blocks: Vec<Block>) -> Vec<u8> {
    write_word_file(Cursor::new(Vec::new()), blocks, NewPages::default())
        .unwrap()
        .into_inner()
}

fn paragraphs(lines: &[&str]) -> Vec<Block> {
    lines
        .iter()
        .map(|line| Block::Paragraph(Paragraph::of_words(line)))
        .collect()
}

const LINES: [&str; 6] = [
    "Dear Ben,",
    " spaces at the ends ",
    "",
    "a\ttab, a\nline, a\u{2011}hyphen, a soft\u{AD}one",
    "<&> \"é\" 漢字 😀",
    "\t",
];

fn body_of(file: &WordFile<'_>) -> Vec<Block> {
    let mut blocks = Vec::new();
    for part in file.parts() {
        let WordPart::Body(part) = part else { panic!("{part:?}") };
        assert_eq!(part.name(), "word/document.xml");
        let mut body = part.read().unwrap();
        while let Some(block) = body.next_block().unwrap() {
            blocks.push(block);
        }
        let end = body.finish().unwrap();
        assert_eq!((end.bodies, end.sections.len(), end.unread.len()), (1, 0, 0));
    }
    blocks
}

/// Must not break: E18.10. The key risk of an export: what is written is not what was meant, or Word cannot open it.
#[test]
fn must_not_break_a_new_file_reads_back_as_it_was_written() {
    let bytes = word_file(paragraphs(&LINES));
    assert_eq!(bytes, word_file(paragraphs(&LINES)), "the same bytes every time");
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    let blocks = body_of(&file);
    assert_eq!(blocks, paragraphs(&LINES));
    assert_eq!(file.unread(), []);
    let mut words = ShownWords::default();
    let lines: Vec<String> = blocks
        .iter()
        .map(|block| {
            let Block::Paragraph(paragraph) = block else {
                panic!("a paragraph")
            };
            let runs = paragraph.items.iter().filter_map(|item| match item {
                ParagraphItem::Run(run) => Some(&run.items),
                _ => None,
            });
            let shown = runs.flatten().filter_map(|item| match words.of(item) {
                Shown::Words(words) => Some(words.into_owned()),
                _ => None,
            });
            shown.collect()
        })
        .collect();
    assert_eq!(lines, LINES);
}

#[test]
fn a_new_file_is_no_larger_than_it_has_to_be() {
    let bytes = word_file(paragraphs(&["a", " b"]));
    let package = claudia_office_package::Package::open(&bytes, ReadLimits::default()).unwrap();
    assert_eq!(
        package.part_names().collect::<Vec<_>>(),
        ["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
    );
    let part = |name| String::from_utf8(package.read_part(name).unwrap()).unwrap();
    assert_eq!(
        part("word/document.xml"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>\
         <w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t xml:space=\"preserve\"> b</w:t></w:r></w:p>\
         </w:body></w:document>"
    );
    let types = part("[Content_Types].xml");
    assert!(types.contains(
        "<Override PartName=\"/word/document.xml\" ContentType=\"application/\
         vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>"
    ));
}

#[test]
fn special_characters_are_written_as_word_has_them() {
    let paragraph = Paragraph::of_words("\t\n\u{2011}\u{AD}");
    let [ParagraphItem::Run(run)] = paragraph.items.as_slice() else {
        panic!("one run")
    };
    assert!(matches!(
        run.items.as_slice(),
        [
            RunItem::Tab(_),
            RunItem::Break(_),
            RunItem::NoBreakHyphen(_),
            RunItem::SoftHyphen(_)
        ]
    ));
}

#[test]
fn a_character_that_no_file_can_hold_is_an_error() {
    let written = write_word_file(Cursor::new(Vec::new()), paragraphs(&["a\u{7}"]), NewPages::default());
    assert!(matches!(written, Err(Error::CannotWrite(_))));
}

#[test]
fn whitespace_items_are_read_as_written() {
    let run = Run {
        items: vec![RunItem::Text(claudia_docx::Text::of_words("a "))],
        ..Run::default()
    };
    let RunItem::Text(text) = &run.items[0] else {
        panic!("words")
    };
    assert_eq!(text.space.as_deref(), Some("preserve"));
}

const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn package(parts: &[(&str, String)]) -> Vec<u8> {
    let mut writer = PackageWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        writer.add(name, content.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn to_main() -> (&'static str, String) {
    let relationships = format!(
        "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>\
         <Relationship Id='a' Type='{OFFICE}/officeDocument' Target='a.xml'/></Relationships>"
    );
    ("_rels/.rels", relationships)
}

fn document(attributes: &str, inside: &str) -> (&'static str, String) {
    (
        "a.xml",
        format!("<w:document {DECLARED} {attributes}>{inside}</w:document>"),
    )
}

#[test]
fn a_file_whose_text_is_missing_is_damaged() {
    let damaged = WordFile::open(&package(&[to_main()]), ReadLimits::default()).unwrap_err();
    assert_eq!(damaged.to_string(), "the package is damaged: its main part is missing");
    let other = package(&[("a.txt", "a".to_owned())]);
    assert_eq!(
        WordFile::open(&other, ReadLimits::default()).unwrap_err().to_string(),
        "the file is not a Word file"
    );
    let other = package(&[to_main(), ("a.xml", "<document/>".to_owned())]);
    assert_eq!(
        WordFile::open(&other, ReadLimits::default()).unwrap_err(),
        OpenError::NotAWordFile
    );
}

#[test]
fn the_paragraphs_of_all_texts_in_a_file_are_handed_out() {
    let inside = "<w:background/><w:body><w:p/><w:sectPr/></w:body><x:a/><w:body x:b='1'><w:p/><w:p/></w:body>";
    let bytes = package(&[to_main(), document("x:c='2' xml:space='preserve'", inside)]);
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    let parts = file.parts();
    let [WordPart::Body(part)] = parts.as_slice() else {
        panic!("one text")
    };
    let mut body = part.read().unwrap();
    let mut words = body.shown_words();
    assert_eq!(words.of(&RunItem::Text(claudia_docx::Text::default())), Shown::NoWords);
    let spaces: Run = read("r", "<w:t> a </w:t>");
    assert_eq!(
        words.of(&spaces.items[0]),
        Shown::Words(" a ".into()),
        "as the root says"
    );
    let mut blocks = 0;
    while body.next_block().unwrap().is_some() {
        blocks += 1;
    }
    let end = body.finish().unwrap();
    assert_eq!((blocks, end.bodies, end.sections.len()), (3, 2, 1));
    let unread: Vec<_> = end.unread.iter().map(|unread| unread.name.local.as_str()).collect();
    assert_eq!(unread, ["background", "a", "b", "c"]);
    assert_eq!(file.unread(), []);

    let unfinished = part.read().unwrap();
    assert_eq!(
        unfinished.finish(),
        Err(Error::OutOfOrder("there are more paragraphs")),
        "nothing is passed over"
    );
}

#[test]
fn a_text_can_be_written_as_a_part_of_its_own() {
    // `Body` is declared for reading one paragraph at a time, and is written in the same way.
    let body = claudia_office_package::Streaming::of(Body::default());
    assert_eq!(body.so_far(), &Body::default());
}
