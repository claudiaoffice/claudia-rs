//! The declarations tried on small made-up types of four formats. The crate itself names none of them.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use std::io::{BufReader, Read, Write};
use std::rc::Rc;

use claudia_office_package::conservation::{self, Finding};
use claudia_office_package::{
    Error, Namespace, ReadLimits, Streaming, Unread, UnreadKind, XmlChoice, XmlReader, XmlType, XmlWriter, xml_choice,
    xml_type, xml_value,
};

/// `T` read from the element `root` that is the whole of `xml`.
fn read<T: XmlType>(xml: &str, root: (&Namespace, &str)) -> T {
    let reader = XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default());
    reader.read_root(root.0, root.1).unwrap()
}

fn write<T: XmlType>(value: &T, root: (&Namespace, &str)) -> String {
    let mut written = Vec::new();
    let mut xml = XmlWriter::new(&mut written, &[*root.0]);
    xml.element(root.0, root.1, value).unwrap();
    xml.finish().unwrap();
    String::from_utf8(written).unwrap()
}

/// What `T` loses of `xml`.
fn findings<T: XmlType>(xml: &str, root: (&Namespace, &str)) -> Vec<String> {
    let found = conservation::check::<T>(xml.as_bytes(), root, &[*root.0]).unwrap();
    found.iter().map(ToString::to_string).collect()
}

fn found(unread: &[Unread]) -> Vec<(UnreadKind, &str, &str)> {
    let all = unread.iter();
    all.map(|unread| (unread.kind, unread.name.local.as_str(), unread.raw.as_str()))
        .collect()
}

/// A Word paragraph: its properties, then runs, links and tracked changes in order.
mod word {
    use super::*;

    const W: Namespace = Namespace::new("w", "urn:word").also(&["urn:word:strict"]);
    const PARAGRAPH: (&Namespace, &str) = (&W, "p");

    xml_value! {
        /// How words are underlined.
        pub enum Underline { Single = "single", Double = "double" }
    }
    xml_type! {
        /// An underline.
        pub struct UnderlineValue {
            /// Which one.
            attribute value: Underline = W "val",
        }
    }
    xml_type! {
        /// How a run looks. Bold and italic share a type.
        pub struct RunProperties {
            /// Bold.
            child bold: Toggle = W "b",
            /// Italic.
            child italic: Toggle = W "i",
            /// Underlined.
            child underline: UnderlineValue = W "u",
        }
    }
    xml_type! {
        /// On unless it says otherwise.
        pub struct Toggle {
            /// On or off.
            attribute on: bool = W "val",
        }
    }
    xml_type! {
        /// Words.
        pub struct Text {
            /// Whether the spaces at the ends count.
            attribute space: String = XML "space",
            /// The words.
            text value: String,
        }
    }
    const XML: Namespace = Namespace::XML;
    xml_type! {
        /// A run.
        pub struct Run {
            /// How it looks.
            child properties: RunProperties = W "rPr",
            /// Its words.
            children texts: Text = W "t",
        }
    }
    xml_type! {
        /// A link.
        pub struct Link {
            /// Where to.
            attribute anchor: String = W "anchor",
            /// What it holds.
            ordered items: ParagraphItem,
        }
    }
    xml_type! {
        /// A tracked change.
        pub struct Change {
            /// Who made it.
            attribute author: String = W "author",
            /// What it holds.
            ordered items: ParagraphItem,
        }
    }
    xml_choice! {
        /// What a paragraph holds.
        pub enum ParagraphItem {
            /// A run.
            element Run(Run) = W "r",
            /// A link.
            element Link(Link) = W "hyperlink",
            /// Put in.
            element Inserted(Change) = W "ins",
            /// Taken out.
            element Deleted(Change) = W "del",
        }
    }
    xml_type! {
        /// The properties of a paragraph.
        pub struct ParagraphProperties {
            /// Its style.
            child style: StyleName = W "pStyle",
        }
    }
    xml_type! {
        /// The name of a style.
        pub struct StyleName {
            /// The name.
            attribute value: String = W "val",
        }
    }
    xml_type! {
        /// A paragraph.
        pub struct Paragraph {
            /// Word's own id.
            attribute revision: String = W "rsidR",
            /// Its properties.
            child properties: ParagraphProperties = W "pPr",
            /// What it holds.
            ordered items: ParagraphItem,
        }
    }

    const IN_ORDER: &str = r#"<w:p xmlns:w="urn:word" w:rsidR="00A1"><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>One</w:t></w:r><w:hyperlink w:anchor="a"><w:r><w:t>two</w:t></w:r></w:hyperlink><w:ins w:author="Ana"><w:r><w:t>three</w:t></w:r></w:ins><w:del w:author="Ben"><w:r/></w:del><w:r><w:rPr><w:b/><w:u w:val="double"/></w:rPr><w:t xml:space="preserve"> four &amp; five </w:t></w:r></w:p>"#;

    #[test]
    fn runs_links_and_tracked_changes_keep_their_order() {
        let paragraph: Paragraph = read(IN_ORDER, PARAGRAPH);
        let kinds: Vec<_> = paragraph
            .items
            .iter()
            .map(|item| match item {
                ParagraphItem::Run(_) => "run",
                ParagraphItem::Link(_) => "link",
                ParagraphItem::Inserted(change) => change.author.as_deref().unwrap(),
                ParagraphItem::Deleted(_) => "deleted",
                ParagraphItem::Unread(_) => "unread",
            })
            .collect();
        assert_eq!(kinds, ["run", "link", "Ana", "deleted", "run"]);
        let ParagraphItem::Run(last) = &paragraph.items[4] else {
            panic!("a run")
        };
        assert_eq!(last.texts[0].value.as_deref(), Some(" four & five "));
        let looks = last.properties.as_ref().unwrap();
        assert_eq!(looks.bold, Some(Toggle::default()));
        assert_eq!(looks.italic, None);
        assert_eq!(looks.underline.as_ref().unwrap().value, Some(Underline::Double));
    }

    #[test]
    fn what_was_read_is_written_again() {
        let written = write(&read::<Paragraph>(IN_ORDER, PARAGRAPH), PARAGRAPH);
        assert_eq!(
            written,
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{IN_ORDER}")
        );
        assert_eq!(findings::<Paragraph>(IN_ORDER, PARAGRAPH), Vec::<String>::new());
    }

    #[test]
    fn a_second_version_of_the_format_reads_the_same() {
        let strict = IN_ORDER.replace("urn:word", "urn:word:strict");
        assert_eq!(read::<Paragraph>(&strict, PARAGRAPH), read(IN_ORDER, PARAGRAPH));
        assert_eq!(findings::<Paragraph>(&strict, PARAGRAPH), Vec::<String>::new());
    }

    /// Everything a paragraph can hold that its type does not know.
    const UNKNOWN: &str = r#"<w:p xmlns:w="urn:word" xmlns:x="urn:new" x:id="7"><w:pPr new="1"/><w:r><w:rPr><x:glow/><w:u w:val="wavy"/><w:u w:val="single"/></w:rPr><w:t>a</w:t>stray<w:t>b</w:t></w:r><w:pPr/><x:tag x:n="1"><w:r><w:t>words &amp; more</w:t></w:r></x:tag>loose<w:r/></w:p>"#;

    /// Must not break: E18.10. The key risk of importing an office file: something a reader does not know is dropped
    /// and nobody is told.
    #[test]
    fn must_not_break_everything_unknown_is_kept_where_it_was_found() {
        let paragraph: Paragraph = read(UNKNOWN, PARAGRAPH);
        assert_eq!(found(&paragraph.unread), [(UnreadKind::Attribute, "id", "7")]);
        let properties = paragraph.properties.as_ref().unwrap();
        assert_eq!(found(&properties.unread), [(UnreadKind::Attribute, "new", "1")]);
        let ParagraphItem::Run(run) = &paragraph.items[0] else {
            panic!("a run")
        };
        assert_eq!(found(&run.unread), [(UnreadKind::Text, "r", "stray")]);
        let looks = run.properties.as_ref().unwrap();
        assert_eq!(
            found(&looks.unread),
            [
                (UnreadKind::Element, "glow", "<x:glow></x:glow>"),
                (UnreadKind::Element, "u", r#"<w:u w:val="single"></w:u>"#)
            ]
        );
        let underline = looks.underline.as_ref().unwrap();
        assert_eq!(underline.value, None);
        assert_eq!(found(&underline.unread), [(UnreadKind::Value, "val", "wavy")]);
        assert_eq!(underline.unread[0].position.to_string(), "a.xml/p[1]/r[2]/rPr[1]/u[2]");

        let among_the_items: Vec<_> = paragraph
            .items
            .iter()
            .filter_map(|item| match item {
                ParagraphItem::Unread(unread) => Some(unread.clone()),
                _ => None,
            })
            .collect();
        let tag = r#"<x:tag x:n="1"><w:r><w:t>words &amp; more</w:t></w:r></x:tag>"#;
        assert_eq!(
            found(&among_the_items),
            [
                (UnreadKind::Element, "pPr", "<w:pPr></w:pPr>"),
                (UnreadKind::Element, "tag", tag),
                (UnreadKind::Text, "p", "loose")
            ]
        );
        assert_eq!(findings::<Paragraph>(UNKNOWN, PARAGRAPH), Vec::<String>::new());
    }

    #[test]
    fn what_is_unread_is_not_written() {
        let written = write(&read::<Paragraph>(UNKNOWN, PARAGRAPH), PARAGRAPH);
        assert!(written.ends_with(
            r#"<w:p xmlns:w="urn:word"><w:pPr/><w:r><w:rPr><w:u/></w:rPr><w:t>a</w:t><w:t>b</w:t></w:r><w:r/></w:p>"#
        ));
    }

    #[test]
    fn the_words_inside_something_unknown_are_read_with_the_formats_own_types() {
        let paragraph: Paragraph = read(UNKNOWN, PARAGRAPH);
        let Some(ParagraphItem::Unread(tag)) = paragraph.items.get(2) else {
            panic!("the unknown element")
        };
        let mut xml = XmlReader::inside(tag).unwrap();
        let root = xml.root().unwrap();
        let mut words = Vec::new();
        while let Some(child) = xml.next_child(&root).unwrap() {
            let claudia_office_package::XmlChild::Element(child) = child else {
                panic!("an element")
            };
            assert_eq!(xml.position().to_string(), "a.xml/p[1]/tag[4]/r[1]");
            let ParagraphItem::Run(run) = ParagraphItem::read(child, &mut xml).unwrap() else {
                panic!("a run")
            };
            words.extend(run.texts.into_iter().filter_map(|text| text.value));
        }
        assert_eq!(words, ["words & more"]);
    }

    #[test]
    fn white_space_that_lays_out_a_paragraph_is_no_item_and_the_check_says_so() {
        let xml = "<w:p xmlns:w='urn:word'>\n  <w:r>\n    <w:t>a</w:t>\n  </w:r>\n</w:p>";
        let paragraph: Paragraph = read(xml, PARAGRAPH);
        assert!(matches!(paragraph.items.as_slice(), [ParagraphItem::Run(run)] if run.unread.is_empty()));
        assert_eq!(
            findings::<Paragraph>(xml, PARAGRAPH),
            [
                "white space dropped in {urn:word}p",
                "white space dropped in {urn:word}r"
            ]
        );
    }

    #[test]
    fn a_child_that_repeats_takes_only_its_own_name() {
        let run: Run = read(
            "<w:r xmlns:w='urn:word'><w:t>a</w:t><w:tab/><w:t>b</w:t></w:r>",
            (&W, "r"),
        );
        assert_eq!(run.texts.len(), 2);
        assert_eq!(found(&run.unread), [(UnreadKind::Element, "tab", "<w:tab></w:tab>")]);
    }

    #[test]
    fn children_out_of_the_declared_order_are_found() {
        let xml = r#"<w:p xmlns:w="urn:word"><w:r/><w:pPr/></w:p>"#;
        assert_eq!(
            findings::<Paragraph>(xml, PARAGRAPH),
            ["reordered in {urn:word}p: {urn:word}pPr now stands before {urn:word}r"]
        );
    }
}

/// A row of a sheet, whose cells are handed out one after the other.
mod sheet {
    use super::*;

    const S: Namespace = Namespace::new("", "urn:sheet");

    xml_value! {
        /// What a cell's value is.
        pub enum CellKind { Number = "n", Shared = "s" }
    }
    xml_type! {
        /// The value of a cell.
        pub struct CellValue {
            /// The number.
            text number: f64,
        }
    }
    xml_type! {
        /// A cell.
        pub struct Cell {
            /// Its name.
            attribute reference: String = "r",
            /// What its value is.
            attribute kind: CellKind = "t",
            /// Its value.
            child value: CellValue = S "v",
        }
    }
    xml_choice! {
        /// What a row holds.
        pub enum RowItem {
            /// A cell.
            element Cell(Cell) = S "c",
        }
    }
    xml_type! {
        /// A row.
        pub struct Row {
            /// Its number.
            attribute number: u32 = "r",
        } streams RowItem {
            /// What comes after the cells.
            child extension: Extension = S "ext",
        }
    }
    xml_type! {
        /// An extension.
        pub struct Extension {}
    }

    /// The XML of a row with `cells` cells, made up as it is read. Notes how many were made.
    struct LongRow {
        cells: u32,
        made: Rc<Counter>,
        next: u32,
    }
    type Counter = std::cell::Cell<u32>;

    impl Read for LongRow {
        fn read(&mut self, mut target: &mut [u8]) -> std::io::Result<usize> {
            let size = target.len();
            // As many whole pieces as fit: none is longer than 64 bytes.
            while target.len() >= 64 && self.next <= self.cells + 1 {
                let n = self.next;
                if n == 0 {
                    target.write_all(br#"<row xmlns="urn:sheet" r="1">"#)?;
                } else if n <= self.cells {
                    write!(target, r#"<c r="A{n}"><v>{n}</v></c>"#)?;
                    self.made.set(n);
                } else {
                    target.write_all(b"<ext/></row>")?;
                }
                self.next += 1;
            }
            Ok(size - target.len())
        }
    }

    #[test]
    fn a_row_of_a_million_cells_is_read_one_cell_at_a_time() {
        const CELLS: u32 = 1_000_000;
        let made = Rc::new(Counter::new(0));
        let source = LongRow {
            cells: CELLS,
            made: Rc::clone(&made),
            next: 0,
        };
        let mut xml = XmlReader::from_source(BufReader::with_capacity(4096, source), "s.xml", &ReadLimits::default());
        let mut row: Streaming<Row> = xml.stream_root(&S, "row").unwrap();
        let (mut cells, mut sum, mut most_ahead) = (0_u32, 0.0, 0);
        while let Some(item) = row.next(&mut xml).unwrap() {
            let RowItem::Cell(cell) = item else { panic!("a cell") };
            assert_eq!(row.so_far().number, Some(1));
            cells += 1;
            sum += cell.value.unwrap().number.unwrap();
            most_ahead = most_ahead.max(made.get() - cells);
        }
        let row = row.finish(&mut xml).unwrap();
        xml.finish().unwrap();
        assert_eq!((cells, sum), (CELLS, 500_000_500_000.0));
        assert!(row.extension.is_some());
        // No more of the file is taken than fits the buffer: a cell has at least 22 bytes.
        assert!(most_ahead < 4096 / 22, "{most_ahead} cells were read ahead");
    }

    const ROW: &str = r#"<row xmlns="urn:sheet" r="1" spans="1:2"><c r="A1" t="s"><v>1</v></c><new/><c r="B1" t="e"><v>#REF!</v></c><ext/></row>"#;

    #[test]
    fn an_unknown_cell_or_child_is_handed_out_in_its_place() {
        let mut xml = XmlReader::from_bytes(ROW.as_bytes(), "s.xml", &ReadLimits::default());
        let mut row: Streaming<Row> = xml.stream_root(&S, "row").unwrap();
        let mut seen = Vec::new();
        while let Some(item) = row.next(&mut xml).unwrap() {
            seen.push(match item {
                RowItem::Cell(cell) => {
                    let unread = cell.value.map_or_default(|value| value.unread);
                    format!("{:?} {:?} {:?}", cell.kind, found(&cell.unread), found(&unread))
                }
                RowItem::Unread(unread) => unread.raw,
            });
        }
        assert_eq!(
            seen,
            [
                "Some(Shared) [] []",
                "<new></new>",
                r##"None [(Value, "t", "e")] [(Value, "v", "#REF!")]"##
            ]
        );
        assert_eq!(
            found(&row.finish(&mut xml).unwrap().unread),
            [(UnreadKind::Attribute, "spans", "1:2")]
        );
        let lost = conservation::check_streamed::<Row>(ROW.as_bytes(), (&S, "row"), &[S]).unwrap();
        assert_eq!(lost.into_iter().collect::<Vec<_>>(), Vec::<Finding>::new());
    }

    #[test]
    fn whoever_stops_before_the_last_cell_is_told() {
        let mut xml = XmlReader::from_bytes(ROW.as_bytes(), "s.xml", &ReadLimits::default());
        let mut row: Streaming<Row> = xml.stream_root(&S, "row").unwrap();
        row.next(&mut xml).unwrap();
        assert!(matches!(row.finish(&mut xml), Err(Error::OutOfOrder(_))));
    }
}

/// The shapes of a slide, of different kinds in one stack, and groups of them.
mod slide {
    use super::*;

    const P: Namespace = Namespace::new("p", "urn:slide");
    const A: Namespace = Namespace::new("a", "urn:drawing");
    const TREE: (&Namespace, &str) = (&P, "spTree");

    xml_type! {
        /// A point.
        pub struct Point {
            /// From the left.
            attribute x: i64 = "x",
            /// From the top.
            attribute y: i64 = "y",
        }
    }
    xml_type! {
        /// A shape or a picture.
        pub struct Shape {
            /// Where it is.
            child offset: Point = A "off",
        }
    }
    xml_type! {
        /// A group of shapes, as the whole slide is one.
        pub struct ShapeTree {
            /// Where it is.
            child offset: Box<Point> = A "off",
            /// What is in it, the lowest first.
            ordered shapes: ShapeItem,
        }
    }
    xml_choice! {
        /// What a slide shows.
        pub enum ShapeItem {
            /// A shape.
            element Shape(Shape) = P "sp",
            /// A picture.
            element Picture(Shape) = P "pic",
            /// A group.
            element Group(ShapeTree) = P "grpSp",
        }
    }

    const SLIDE: &str = r#"<p:spTree xmlns:p="urn:slide" xmlns:a="urn:drawing"><a:off x="0" y="-5"/><p:sp/><p:pic/><p:grpSp><p:pic/><p:sp/></p:grpSp><p:cxnSp/><p:sp/></p:spTree>"#;

    fn stack(tree: &ShapeTree) -> Vec<String> {
        let shapes = tree.shapes.iter();
        shapes
            .map(|shape| match shape {
                ShapeItem::Shape(_) => "shape".to_owned(),
                ShapeItem::Picture(_) => "picture".to_owned(),
                ShapeItem::Group(group) => format!("{:?}", stack(group)),
                ShapeItem::Unread(unread) => unread.name.local.clone(),
            })
            .collect()
    }

    #[test]
    fn shapes_pictures_and_groups_keep_their_stack() {
        let tree: ShapeTree = read(SLIDE, TREE);
        assert_eq!(
            stack(&tree),
            ["shape", "picture", r#"["picture", "shape"]"#, "cxnSp", "shape"]
        );
        assert_eq!(tree.offset.as_ref().unwrap().y, Some(-5));
        assert_eq!(findings::<ShapeTree>(SLIDE, TREE), Vec::<String>::new());
    }

    #[test]
    fn groups_within_groups_up_to_the_limit_fit_the_stack_of_a_thread() {
        let depth = ReadLimits::default().depth;
        let nested = |depth: usize| {
            let inner = depth - 1;
            format!(
                r#"<p:spTree xmlns:p="urn:slide">{}{}</p:spTree>"#,
                "<p:grpSp>".repeat(inner),
                "</p:grpSp>".repeat(inner)
            )
        };
        let read = |xml: String| {
            let reader = XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default());
            reader.read_root::<ShapeTree>(&P, "spTree").map(|_| ())
        };
        assert_eq!(read(nested(depth)), Ok(()));
        assert!(matches!(read(nested(depth + 1)), Err(Error::TooLarge(_))));
    }
}

/// A paragraph of `OpenDocument`: characters and spans within each other. And its tables, all in one part.
mod open_document {
    use super::*;

    const T: Namespace = Namespace::new("text", "urn:text");
    const B: Namespace = Namespace::new("table", "urn:table");
    const PARAGRAPH: (&Namespace, &str) = (&T, "p");

    xml_type! {
        /// Several spaces, as one counts only once.
        pub struct Spaces {
            /// How many.
            attribute count: u32 = T "c",
        }
    }
    xml_type! {
        /// A paragraph or a span: words and spans within each other.
        pub struct Words {
            /// Its style.
            attribute style: String = T "style-name",
            /// What it holds.
            ordered items: WordsItem,
        }
    }
    xml_choice! {
        /// What a paragraph or a span holds.
        pub enum WordsItem {
            /// Characters.
            text Text(String),
            /// A span.
            element Span(Words) = T "span",
            /// Spaces.
            element Spaces(Spaces) = T "s",
        }
    }

    const NESTED: &str = r#"<text:p xmlns:text="urn:text">One <text:span text:style-name="bold">two <text:span>three</text:span></text:span> <text:span>four</text:span><text:s text:c="2"/><text:note>five</text:note>
</text:p>"#;

    fn outline(words: &Words) -> String {
        let items = words.items.iter();
        items
            .map(|item| match item {
                WordsItem::Text(text) => text.clone(),
                WordsItem::Span(span) => format!("({})", outline(span)),
                WordsItem::Spaces(spaces) => format!("<{}>", spaces.count.unwrap_or(1)),
                WordsItem::Unread(unread) => format!("?{}", unread.name.local),
            })
            .collect()
    }

    #[test]
    fn characters_and_nested_spans_keep_their_order_and_every_space() {
        let paragraph: Words = read(NESTED, PARAGRAPH);
        assert_eq!(outline(&paragraph), "One (two (three)) (four)<2>?note\n");
        assert_eq!(findings::<Words>(NESTED, PARAGRAPH), Vec::<String>::new());
    }

    xml_choice! {
        /// What a sheet holds.
        pub enum TableItem {
            /// A row.
            element Row(Words) = B "table-row",
        }
    }
    xml_type! {
        /// A sheet.
        pub struct Table {
            /// Its name.
            attribute name: String = B "name",
        } streams TableItem {}
    }
    xml_choice! {
        /// What a workbook holds.
        pub enum WorkbookItem {
            /// A sheet.
            streamed Table(Table) = B "table",
        }
    }
    xml_type! {
        /// A workbook, all of whose sheets are in one part.
        pub struct Workbook {
            /// What counts for all sheets.
            child settings: Spaces = B "settings",
        } streams WorkbookItem {
            /// What comes last.
            child names: Spaces = B "names",
        }
    }

    const WORKBOOK: &str = r#"<table:book xmlns:table="urn:table"><table:settings/><table:table table:name="a"><table:table-row/><table:table-row/></table:table><table:settings/><table:table table:name="b"><table:new/><table:table-row/></table:table><table:names/></table:book>"#;

    #[test]
    fn many_tables_of_many_rows_are_handed_out_row_by_row() {
        let mut xml = XmlReader::from_bytes(WORKBOOK.as_bytes(), "c.xml", &ReadLimits::default());
        let mut book: Streaming<Workbook> = xml.stream_root(&B, "book").unwrap();
        let mut seen = Vec::new();
        while let Some(item) = book.next(&mut xml).unwrap() {
            assert!(book.so_far().settings.is_some());
            let WorkbookItem::Table(mut table) = item else {
                // Too late for the settings: the first table was already handed out.
                seen.push("unread".to_owned());
                continue;
            };
            while let Some(row) = table.next(&mut xml).unwrap() {
                let kind = if matches!(row, TableItem::Row(_)) {
                    "row"
                } else {
                    "unread"
                };
                seen.push(format!("{} {kind}", table.so_far().name.as_deref().unwrap()));
            }
        }
        assert_eq!(seen, ["a row", "a row", "unread", "b unread", "b row"]);
        assert!(book.finish(&mut xml).unwrap().names.is_some());
        xml.finish().unwrap();
        let lost = conservation::check_streamed::<Workbook>(WORKBOOK.as_bytes(), (&B, "book"), &[B]).unwrap();
        assert_eq!(lost.into_iter().collect::<Vec<_>>(), Vec::<Finding>::new());
    }

    #[test]
    fn something_unknown_before_the_first_table_hides_nothing_that_is_known() {
        let xml = r#"<table:book xmlns:table="urn:table"><table:new/>loose<table:settings/><table:other/><table:table/><table:new/></table:book>"#;
        let mut reader = XmlReader::from_bytes(xml.as_bytes(), "c.xml", &ReadLimits::default());
        let mut book: Streaming<Workbook> = reader.stream_root(&B, "book").unwrap();
        let Some(WorkbookItem::Table(mut table)) = book.next(&mut reader).unwrap() else {
            panic!("the first table")
        };
        assert!(book.so_far().settings.is_some());
        let names: Vec<_> = book
            .so_far()
            .unread
            .iter()
            .map(|unread| unread.name.local.as_str())
            .collect();
        assert_eq!(names, ["new", "book", "other"]);
        assert!(table.next(&mut reader).unwrap().is_none());
        assert!(matches!(book.next(&mut reader), Ok(Some(WorkbookItem::Unread(_)))));
        let lost = conservation::check_streamed::<Workbook>(xml.as_bytes(), (&B, "book"), &[B]).unwrap();
        assert_eq!(lost.into_iter().collect::<Vec<_>>(), Vec::<Finding>::new());
    }

    #[test]
    fn a_table_that_was_not_read_to_its_end_stops_the_next() {
        let mut xml = XmlReader::from_bytes(WORKBOOK.as_bytes(), "c.xml", &ReadLimits::default());
        let mut book: Streaming<Workbook> = xml.stream_root(&B, "book").unwrap();
        let table = book.next(&mut xml).unwrap();
        assert!(matches!(table, Some(WorkbookItem::Table(_))));
        assert!(matches!(book.next(&mut xml), Err(Error::OutOfOrder(_))));
    }

    #[test]
    fn a_workbook_is_written_row_by_row() {
        let mut written = Vec::new();
        let mut xml = XmlWriter::new(&mut written, &[B]);
        let book = Streaming::of(Workbook {
            names: Some(Spaces::default()),
            ..Workbook::default()
        });
        book.write_start(&B, "book", &mut xml).unwrap();
        for name in ["a", "b"] {
            let table = WorkbookItem::Table(Streaming::of(Table {
                name: Some(name.to_owned()),
                ..Table::default()
            }));
            table.write(&mut xml).unwrap();
            let row = TableItem::Row(Words::default());
            row.write(&mut xml).unwrap();
            row.write_end(&mut xml).unwrap();
            table.write_end(&mut xml).unwrap();
        }
        book.write_end(&mut xml).unwrap();
        xml.finish().unwrap();
        assert!(String::from_utf8(written).unwrap().ends_with(
            r#"<table:book xmlns:table="urn:table"><table:table table:name="a"><table:table-row/></table:table><table:table table:name="b"><table:table-row/></table:table><table:names/></table:book>"#
        ));
    }
}

/// The macros where names of the standard library mean something else.
mod names_of_its_own {
    use claudia_office_package::{Namespace, xml_choice, xml_type, xml_value};

    type Result<T> = std::result::Result<T, ()>;
    type Option = Result<()>;
    type Vec = Option;
    type String = Vec;

    const N: Namespace = Namespace::NONE;

    xml_value! {
        /// A word.
        pub enum Word { None = "none", Some = "some" }
    }
    use Word::*;
    xml_type! {
        /// A type.
        pub struct Thing {
            /// A word.
            attribute word: Word = "word",
            /// Things.
            ordered items: ThingItem,
        }
    }
    xml_choice! {
        /// A choice.
        pub enum ThingItem {
            /// Characters.
            text Text(std::string::String),
            /// A thing.
            element Thing(Thing) = N "thing",
        }
    }

    #[test]
    fn the_macros_work_beside_other_things_of_the_same_names() {
        let thing: Thing = super::read("<thing word='none'>a<thing word='some'/></thing>", (&N, "thing"));
        assert!(matches!(thing.word, std::option::Option::Some(None)));
        let ThingItem::Thing(inner) = &thing.items[1] else {
            panic!("a thing")
        };
        assert!(matches!(inner.word, std::option::Option::Some(Some)));
        let nothing: String = Ok(());
        assert!(nothing.is_ok());
    }
}
