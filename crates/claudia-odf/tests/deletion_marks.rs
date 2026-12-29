//! The two marks of a deletion around words that stand in the text: they count only when the second is reached in the same text
//! as the first. Else all that follows would be taken for deleted.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod reading;

use std::io::Cursor;

use claudia_office_package::PackageWriter;
use reading::Read;

const DECLARED: &str = "xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
    xmlns:text='urn:oasis:names:tc:opendocument:xmlns:text:1.0' \
    xmlns:table='urn:oasis:names:tc:opendocument:xmlns:table:1.0' \
    xmlns:draw='urn:oasis:names:tc:opendocument:xmlns:drawing:1.0' \
    xmlns:style='urn:oasis:names:tc:opendocument:xmlns:style:1.0' xmlns:x='urn:example'";
const DELETION: &str = "<text:tracked-changes><text:changed-region text:id='d'><text:deletion/></text:changed-region>\
    </text:tracked-changes>";
const START: &str = "<text:change-start text:change-id='d'/>";
const END: &str = "<text:change-end text:change-id='d'/>";

fn read_file(text: &str, pages: &str) -> Read {
    let content = format!(
        "<office:document-content {DECLARED}><office:body><office:text>{text}</office:text></office:body></office:document-content>"
    );
    let styles = format!(
        "<office:document-styles {DECLARED}><office:master-styles>{pages}</office:master-styles></office:document-styles>"
    );
    let mut package = PackageWriter::new(Cursor::new(Vec::new()));
    package.add("content.xml", content.as_bytes()).unwrap();
    package.add("styles.xml", styles.as_bytes()).unwrap();
    let bytes = package.finish().unwrap().into_inner();
    reading::read(&bytes).unwrap_or_else(|error| panic!("{text}: {error}"))
}

/// A text with a deletion `d`, and `inside` after it.
fn read(inside: &str) -> Read {
    read_file(&format!("{DELETION}{inside}"), "")
}

/// Something with the end of a deletion in it, which whoever reads the text around it does not go through as a part of that text.
fn texts_of_their_own() -> [(&'static str, String); 7] {
    let paragraph = format!("<text:p>x{END}y</text:p>");
    [
        (
            "a note",
            format!("<text:note><text:note-body>{paragraph}</text:note-body></text:note>"),
        ),
        (
            "a comment",
            format!("<office:annotation>{paragraph}</office:annotation>"),
        ),
        (
            "a box",
            format!("<draw:frame><draw:text-box>{paragraph}</draw:text-box></draw:frame>"),
        ),
        ("a shape", format!("<draw:rect>{paragraph}</draw:rect>")),
        (
            "a group",
            format!("<draw:g><draw:rect>{paragraph}</draw:rect></draw:g>"),
        ),
        ("a field", format!("<text:date>1 May{END}</text:date>")),
        ("a drop-down list", format!("<text:drop-down>S{END}</text:drop-down>")),
    ]
}

#[test]
fn must_not_break_a_deletion_that_ends_in_another_text_swallows_nothing() {
    for (what, inner) in texts_of_their_own() {
        let read = read(&format!("<text:p>a{START}b{inner}c</text:p><text:p>last</text:p>"));
        let lines = read.lines.concat();
        assert!(
            lines.starts_with("ab") && lines.ends_with("clast"),
            "{what}: {:?}",
            read.lines
        );
        assert_eq!(read.taken_out, Vec::<String>::new(), "{what}");
    }
}

#[test]
fn a_deletion_that_begins_in_another_text_takes_nothing_out_there_or_here() {
    let note = format!("<text:note><text:note-body><text:p>n{START}m</text:p></text:note-body></text:note>");
    let read = read(&format!("<text:p>a{note}b{END}c</text:p><text:p>last</text:p>"));
    assert_eq!(read.lines, ["abc", "last"]);
    assert_eq!(read.notes, [["nm"]]);
}

#[test]
fn a_deletion_whose_end_lies_under_a_larger_cell_swallows_nothing() {
    let rows = format!(
        "<table:table><table:table-row><table:table-cell><text:p>a{START}b</text:p></table:table-cell>\
         <table:covered-table-cell><text:p>{END}</text:p></table:covered-table-cell></table:table-row></table:table>"
    );
    assert_eq!(read(&format!("{rows}<text:p>last</text:p>")).lines, ["ab", "last"]);
}

/// The first of them is whole, and its words stay out.
#[test]
fn must_not_break_a_deletion_that_begins_once_more_without_an_end_swallows_nothing() {
    let read = read(&format!(
        "<text:p>a{START}gone{END}b{START}c</text:p><text:p>last</text:p>"
    ));
    assert_eq!(read.lines, ["abc", "last"]);
    assert_eq!(read.taken_out, ["gone"]);
}

#[test]
fn a_deletion_with_several_whole_ranges_takes_all_of_them_out() {
    let note = format!("<text:note><text:note-body><text:p>n{START}gone{END}m</text:p></text:note-body></text:note>");
    let read = read(&format!(
        "<text:p>a{START}gone{note}{END}b{START}gone{END}c{note}</text:p><text:p>last</text:p>"
    ));
    assert_eq!(read.lines, ["abc", "last"]);
    // The first note went with the words around it.
    assert_eq!(read.notes, [["nm"]]);
    // The second beginning is within the range that the first began.
    let twice = self::read(&format!("<text:p>a{START}gone{START}gone{END}b</text:p>"));
    assert_eq!(twice.lines, ["ab"]);
}

/// The same name in the text and, without an end, in a note: each counts for itself.
#[test]
fn a_range_in_one_text_does_not_make_one_of_a_mark_in_another() {
    let note =
        format!("<text:note><text:note-body><text:p>n{START}m</text:p><text:p>o</text:p></text:note-body></text:note>");
    let read = read(&format!("<text:p>a{START}gone{END}b{note}</text:p>"));
    assert_eq!(
        (read.lines, read.notes),
        (vec!["ab".to_owned()], vec![vec!["nm".to_owned(), "o".to_owned()]])
    );
}

#[test]
fn must_not_break_a_deletion_that_ends_in_another_header_swallows_nothing() {
    let pages = format!(
        "<style:master-page><style:header>{DELETION}<text:p>a{START}b</text:p><text:p>c</text:p></style:header>\
         <style:footer><text:p>d{END}e</text:p></style:footer></style:master-page>\
         <style:master-page><style:header><text:p>f{START}gone{END}g</text:p></style:header></style:master-page>"
    );
    let read = read_file("<text:p/>", &pages);
    assert_eq!(read.margins, [vec!["ab", "c"], vec!["de"], vec!["fg"]]);
}

#[test]
fn a_range_goes_through_everything_that_belongs_to_the_text() {
    let list = |inside: &str| {
        format!(
            "<text:list><text:list-header><text:p>gone</text:p></text:list-header><text:list-item>{inside}</text:list-item></text:list>"
        )
    };
    let table = |inside: &str| {
        format!(
            "<table:table><table:table-header-rows><table:table-row/></table:table-header-rows><table:table-row-group>\
             <table:table-rows><table:table-row><table:table-cell>{inside}</table:table-cell></table:table-row></table:table-rows>\
             </table:table-row-group></table:table>"
        )
    };
    let index = |inside: &str| {
        format!(
            "<text:table-of-content><text:index-body><text:index-title>{inside}</text:index-title></text:index-body></text:table-of-content>"
        )
    };
    let section = |inside: &str| format!("<text:section>{inside}</text:section>");
    let paragraph = |inside: &str| format!("<text:p>{inside}</text:p>");
    let begins = paragraph(&format!("a<text:span>{START}</text:span>gone"));
    for (name, ends) in [
        ("list", list(&paragraph(&format!("gone{END}b")))),
        ("table", table(&paragraph(&format!("gone{END}b")))),
        ("index", index(&paragraph(&format!("gone{END}b")))),
        (
            "section",
            section(&paragraph(&format!(
                "<text:a><text:span>gone{END}</text:span></text:a>b"
            ))),
        ),
        (
            "heading",
            format!("<text:h><text:ruby><text:ruby-base>gone{END}</text:ruby-base></text:ruby>b</text:h>"),
        ),
        (
            "numbered",
            format!(
                "<text:numbered-paragraph>{}</text:numbered-paragraph>",
                paragraph(&format!("<text:meta>gone{END}</text:meta>b"))
            ),
        ),
        ("between", format!("{END}{}", paragraph("b"))),
    ] {
        assert_eq!(
            read(&format!("{begins}{ends}<text:p>last</text:p>")).lines,
            ["ab", "last"],
            "{name}"
        );
    }
}

/// Something unknown is gone through for its words, which may have marks of their own.
#[test]
fn a_range_within_something_unknown_is_out_and_one_across_its_edge_is_none() {
    let within = format!("<text:p>a<x:thing>b{START}gone{END}c</x:thing>d</text:p>");
    assert_eq!(read(&within).lines, ["abcd"]);
    let across = format!("<text:p>a{START}b<x:thing>c{END}d</x:thing>e</text:p><text:p>last</text:p>");
    assert_eq!(read(&across).lines, ["abcde", "last"]);
}
