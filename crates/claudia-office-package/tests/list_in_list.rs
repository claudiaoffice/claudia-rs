//! A list of children, one of whose variants stands for all the kinds of another list: fields, say, of which a format has
//! dozens, and which stand in several lists.

use claudia_office_package::conservation;
use claudia_office_package::{Namespace, ReadLimits, XmlReader, XmlWriter, xml_choice, xml_type};

const N: Namespace = Namespace::new("n", "urn:notes");
const LINE: (&Namespace, &str) = (&N, "line");
const BOOK: (&Namespace, &str) = (&N, "book");

xml_type! {
    /// What a field reads.
    pub struct FieldWords {
        /// Its words.
        text words: String,
    }
}
xml_choice! {
    /// A field.
    pub enum Field {
        /// The page.
        element Page(FieldWords) = N "page",
        /// The date.
        element Date(FieldWords) = N "date",
    }
}
xml_choice! {
    /// What a line has.
    pub enum LineItem {
        /// Words.
        text Words(String),
        /// Any field.
        any Field(Field),
    }
}
xml_type! {
    /// A line.
    pub struct Line {
        /// What it has.
        ordered items: LineItem,
    }
}
xml_type! {
    /// A chapter of any length.
    pub struct Chapter {} streams LineItem {}
}
xml_choice! {
    /// The parts of a book that go on without end.
    pub enum LongPart {
        /// A chapter.
        streamed Chapter(Chapter) = N "chapter",
    }
}
xml_choice! {
    /// What a book has.
    pub enum BookItem {
        /// Any long part.
        any Long(LongPart),
    }
}
xml_type! {
    /// A book.
    pub struct Book {} streams BookItem {}
}

const WRITTEN: &str = "<n:line xmlns:n='urn:notes'>On <n:page>7</n:page> of <n:date>May</n:date><n:other/></n:line>";

fn words(text: &str) -> FieldWords {
    FieldWords {
        words: Some(text.to_owned()),
        ..FieldWords::default()
    }
}

#[test]
fn every_kind_of_the_inner_list_is_an_item_in_its_place() {
    let xml = XmlReader::from_bytes(WRITTEN.as_bytes(), "a.xml", &ReadLimits::default());
    let line: Line = xml.read_root(LINE.0, LINE.1).unwrap();
    let [on, page, of, date, other] = line.items.as_slice() else {
        unreachable!("five items: {line:?}")
    };
    assert_eq!(on, &LineItem::Words("On ".to_owned()));
    assert_eq!(page, &LineItem::Field(Field::Page(words("7"))));
    assert_eq!(of, &LineItem::Words(" of ".to_owned()));
    assert_eq!(date, &LineItem::Field(Field::Date(words("May"))));
    // What neither list knows is unknown to the outer one.
    assert!(matches!(other, LineItem::Unread(unread) if unread.name.local == "other"));
}

#[test]
fn nothing_of_an_inner_list_is_lost() {
    let findings = conservation::check::<Line>(WRITTEN.as_bytes(), LINE, &[N]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn a_kind_of_an_inner_list_is_written_under_its_own_name() {
    let line = Line {
        items: vec![LineItem::Field(Field::Date(words("May")))],
        ..Line::default()
    };
    let mut written = Vec::new();
    let mut xml = XmlWriter::new(&mut written, &[N]);
    xml.element(LINE.0, LINE.1, &line).unwrap();
    xml.finish().unwrap();
    let written = String::from_utf8(written).unwrap();
    assert!(written.ends_with("<n:date>May</n:date></n:line>"), "{written}");
}

#[test]
fn an_inner_list_can_have_children_without_end() {
    let book =
        "<n:book xmlns:n='urn:notes'><n:chapter>One <n:page>1</n:page></n:chapter><n:chapter>Two</n:chapter></n:book>";
    let findings = conservation::check_streamed::<Book>(book.as_bytes(), BOOK, &[N]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}
