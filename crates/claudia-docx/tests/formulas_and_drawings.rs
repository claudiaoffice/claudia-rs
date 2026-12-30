//! What is found inside formulas and drawings, and the pages of a section, on pieces of XML.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use claudia_docx::{FoundInside, PageLength, Paragraph, ParagraphItem, SectionProperties, W, inside, names_inside};
use claudia_office_package::{ReadLimits, Unread, UnreadKind, XmlReader, XmlType};

const DECLARED: &str = "xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main' \
     xmlns:mc='http://schemas.openxmlformats.org/markup-compatibility/2006' \
     xmlns:m='http://schemas.openxmlformats.org/officeDocument/2006/math' xmlns:v='urn:schemas-microsoft-com:vml' \
     xmlns:wps='http://schemas.microsoft.com/office/word/2010/wordprocessingShape' xmlns:x='urn:x'";

fn read<T: XmlType>(element: &str, inside: &str) -> T {
    let xml = format!("<w:{element} {DECLARED}>{inside}</w:{element}>");
    XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default())
        .read_root(&W, element)
        .unwrap()
}

/// `element` as it is unread in a paragraph.
fn unknown(element: &str) -> Unread {
    let paragraph: Paragraph = read("p", element);
    match paragraph.items.into_iter().next() {
        Some(ParagraphItem::Unread(unread)) => unread,
        other => panic!("{other:?} is known"),
    }
}

/// The words of a formula; `x` stands for a run with the character x.
fn formula(content: &str) -> String {
    let found = inside(&unknown(&format!("<m:oMath>{content}</m:oMath>"))).unwrap();
    let words = found.into_iter().map(|found| match found {
        FoundInside::Words(words) => words,
        other => panic!("{other:?} is no words"),
    });
    words.collect()
}

fn run(words: &str) -> String {
    format!("<m:r><m:t>{words}</m:t></m:r>")
}

#[test]
fn a_formula_keeps_what_its_structure_says() {
    let (one, two, sum) = (run("1"), run("2"), run("a+b"));
    let fraction = |over: &str, under: &str| format!("<m:f><m:fPr/><m:num>{over}</m:num><m:den>{under}</m:den></m:f>");
    let said = [
        (fraction(&one, &two), "1/2"),
        (fraction(&run("12"), &run("345")), "12/345"),
        (fraction(&sum, &two), "(a+b)/2"),
        (format!("<m:sSup><m:e>{one}</m:e><m:sup>{two}</m:sup></m:sSup>"), "1^2"),
        (
            format!("<m:sSub><m:e>{one}</m:e><m:sub>{sum}</m:sub></m:sSub>"),
            "1_(a+b)",
        ),
        (format!("<m:rad><m:radPr/><m:deg/><m:e>{two}</m:e></m:rad>"), "√2"),
        (
            format!("<m:rad><m:deg>{one}</m:deg><m:e>{sum}</m:e></m:rad>"),
            "1√(a+b)",
        ),
        (
            format!("<m:rad><m:deg>{sum}</m:deg><m:e>{two}</m:e></m:rad>"),
            "(a+b)√2",
        ),
        (format!("<m:rad><x:y>{one}</x:y><m:e>{two}</m:e></m:rad>"), "1√2"),
        (format!("<m:d><m:e>{sum}</m:e></m:d>"), "(a+b)"),
        (format!("<m:d><m:e>{one}</m:e><m:e>{two}</m:e></m:d>"), "(1|2)"),
        (
            format!(
                "<m:d><m:dPr><m:begChr m:val='['/><m:sepChr m:val=';'/><m:endChr m:val=''/></m:dPr><m:e>{one}</m:e>\
                 <m:e>{two}</m:e></m:d>"
            ),
            "[1;2",
        ),
        (
            format!(
                "<m:nary><m:naryPr><m:limLoc m:val='undOvr'/><m:chr m:val='∑'/></m:naryPr><m:sub>{one}</m:sub>\
                 <m:sup>{two}</m:sup><m:e>{sum}</m:e></m:nary>"
            ),
            "∑_1^2a+b",
        ),
        (
            format!("<m:nary><m:naryPr/><m:sub/><m:sup/><m:e>{one}</m:e></m:nary>"),
            "∫1",
        ),
        // Only the words of math's own namespace have such places.
        (format!("<x:den>{one}</x:den>"), "1"),
    ];
    for (content, words) in said {
        assert_eq!(formula(&content), words, "{content}");
    }
}

#[test]
fn a_word_run_in_a_fraction_is_put_in_brackets_and_found_whole() {
    let found = inside(&unknown(
        "<m:oMath><m:f><m:num><w:r><w:t>a</w:t></w:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f></m:oMath>",
    ))
    .unwrap();
    assert!(
        matches!(&found[..], [FoundInside::Words(a), FoundInside::ParagraphItem(_), FoundInside::Words(b), ..] if a == "(" && b == ")"),
        "{found:?}"
    );
}

fn names(unread: &Unread) -> Vec<String> {
    let names = names_inside(unread).unwrap();
    names.into_iter().map(|name| name.local).collect()
}

#[test]
fn the_names_inside_say_what_a_drawing_is_made_of() {
    let box_with_shape = "<w:txbxContent><w:p><w:r><w:pict><v:oval/></w:pict></w:r></w:p></w:txbxContent>";
    let drawing = unknown(&format!(
        "<x:group>text<v:shape><v:imagedata/></v:shape><v:rect><v:textbox>{box_with_shape}</v:textbox></v:rect></x:group>"
    ));
    assert_eq!(
        names(&drawing),
        ["group", "shape", "imagedata", "rect", "textbox", "txbxContent"],
        "not those of the text in the box"
    );
}

#[test]
fn the_names_inside_are_those_of_one_form_of_alternate_content() {
    let content = |choice: &str, fallback: &str| {
        let content = format!("<mc:AlternateContent><mc:Choice Requires='{choice}'><x:a>w</x:a></mc:Choice>{fallback}");
        names(&unknown(&format!("<x:group>{content}</mc:AlternateContent></x:group>")))
    };
    let fallback = "<mc:Fallback>w<x:b/></mc:Fallback>";
    assert_eq!(content("wps", fallback), ["group", "a"]);
    assert_eq!(content("x", fallback), ["group", "b"]);
    assert_eq!(content("x", ""), ["group", "Choice", "a"], "nothing stands in for it");
}

#[test]
fn what_is_no_element_has_no_names_inside() {
    let paragraph: Paragraph = read("p", "words");
    let [ParagraphItem::Unread(unread)] = &paragraph.items[..] else {
        panic!("{paragraph:?}")
    };
    assert_eq!(unread.kind, UnreadKind::Text);
    assert_eq!(names(unread), Vec::<String>::new());
}

#[test]
fn a_section_says_how_large_its_pages_are_and_how_many_columns_they_have() {
    let section: SectionProperties = read(
        "sectPr",
        "<w:pgSz w:w='16838' w:h='11906' w:orient='landscape'/><w:cols w:num='2' w:space='708'/><w:docGrid/>",
    );
    let page = section.page.unwrap();
    assert_eq!(
        (page.width, page.height),
        (
            Some(PageLength::of_twentieths(16838)),
            Some(PageLength::of_twentieths(11906))
        )
    );
    assert_eq!(page.unread, []);
    assert_eq!(section.columns.unwrap().count, Some(2));
    assert_eq!(section.unread.len(), 1, "what lines the text sits on");
}
