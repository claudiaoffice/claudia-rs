use super::*;
use crate::{Error, OpenElement, XmlValue, xml_choice, xml_type};
use std::borrow::Cow;

const N: Namespace = Namespace::new("n", "urn:n");

fn between(original: &str, rebuilt: &str) -> Vec<String> {
    let findings = compare(original.as_bytes(), rebuilt.as_bytes(), &[N]).unwrap();
    findings.iter().map(ToString::to_string).collect()
}

#[test]
fn prefixes_comments_and_the_order_of_attributes_do_not_count() {
    let original =
        "<?xml version='1.0'?><n:a xmlns:n='urn:n' b='1' c='&lt;'>x &amp; <![CDATA[y]]>&#33;<!-- z --></n:a>";
    assert_eq!(
        between(original, "<a xmlns='urn:n' c='&lt;' b='1'>x &amp; y!</a>"),
        Vec::<String>::new()
    );
}

#[test]
fn everything_missing_or_invented_is_found_where_it_is() {
    let original = "<a i='1'><b/><b><c/></b>words<d/></a>";
    let rebuilt = "<a j='1'><b/><b><c k='2'/><c/></b><e/></a>";
    assert_eq!(
        between(original, rebuilt),
        [
            "missing at a: i=\"1\"",
            "missing at a: the text \"words\"",
            "missing at a/d[3]: the element",
            "invented at a: j=\"1\"",
            "invented at a/b[2]/c[1]: k=\"2\"",
            "invented at a/b[2]/c[2]: the element",
            "invented at a/e[3]: the element",
        ]
    );
    assert_eq!(between(rebuilt, original).len(), 7);
}

#[test]
fn another_spelling_is_found_once_with_both() {
    assert_eq!(
        between(
            "<a><b v='1'>x</b><b v='1'>x</b></a>",
            "<a><b v='true'>y</b><b v='true'>y</b></a>"
        ),
        [r#"respelled b: "x" as "y""#, r#"respelled v: "1" as "true""#]
    );
}

#[test]
fn children_that_changed_places_are_found() {
    assert_eq!(
        between("<a><b/>x<c/><d/></a>", "<a><c/><b/>x<d/></a>"),
        [
            "reordered in a: c now stands before #text",
            "reordered in a: c now stands before b"
        ]
    );
    assert_eq!(
        between("<a><b/><c/><b/><d/></a>", "<a><b/><b/><d/><c/></a>"),
        ["reordered in a: b now stands before c"]
    );
}

#[test]
fn what_is_missing_does_not_make_the_others_change_places() {
    let rest = "<c/><d/><c/></a>";
    let without = format!("<a>{rest}");
    assert_eq!(
        between(&format!("<a><b/>{rest}"), &without),
        ["missing at a/b[1]: the element"]
    );
    assert_eq!(
        between(&format!("<a>x{rest}"), &without),
        ["missing at a: the text \"x\""]
    );
}

#[test]
fn white_space_counts() {
    let dropped = ["white space dropped in a"];
    assert_eq!(between("<a>\n<b/> <b/></a>", "<a><b/><b/></a>"), dropped);
    assert_eq!(between("<a> <b/> <b/></a>", "<a><b/> <b/></a>"), dropped);
    assert_eq!(between("<a><b/></a>", "<a> <b/></a>"), ["invented at a: white space"]);
    assert_eq!(
        between("<a> <b/></a>", "<a>  <b/></a>"),
        [r#"respelled a: " " as "  ""#]
    );
    assert_eq!(
        between("<a><b/> <c/></a>", "<a> <b/><c/></a>"),
        ["reordered in a: #text now stands before b"]
    );
}

#[test]
fn a_part_without_a_root_is_refused() {
    assert!(matches!(compare(b"", b"<a/>", &[]), Err(Error::Damaged { .. })));
}

/// A number that loses what follows the point, as a careless value would.
#[derive(Debug, Clone, PartialEq)]
struct Careless(u32);

impl XmlValue for Careless {
    fn from_xml(written: &str) -> Option<Self> {
        written.split('.').next()?.parse().ok().map(Self)
    }

    fn to_xml(&self) -> Cow<'_, str> {
        self.0.to_string().into()
    }
}

xml_type! {
    /// A type with a careless value.
    struct Careful {
        /// The value.
        attribute size: Careless = "size",
        /// The same type again.
        child inner: Box<Careful> = N "inner",
    }
}

#[test]
fn a_value_that_loses_something_is_found() {
    let found = |xml: &str| check::<Careful>(xml.as_bytes(), (&N, "a"), &[N]).unwrap();
    assert_eq!(
        found("<a xmlns='urn:n' size='1' more='1'><inner size='2'/></a>"),
        BTreeSet::new()
    );
    let lost: Vec<_> = found("<a xmlns='urn:n' size='1.5'/>")
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(lost, [r#"respelled size: "1.5" as "1""#]);
}

/// A type written by hand that forgets what it holds.
#[derive(Debug)]
struct Forgetful;

impl XmlType for Forgetful {
    fn read(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Self, Error> {
        xml.capture(element).map(|_| Self)
    }

    fn write_content(&self, _: &mut XmlWriter<'_>) -> Result<(), Error> {
        Ok(())
    }
}

#[test]
fn a_reader_that_forgets_is_found() {
    let xml = b"<n:a xmlns:n='urn:n' i='1'><n:b/></n:a>";
    let lost = check::<Forgetful>(xml, (&N, "a"), &[N]).unwrap();
    assert_eq!(lost.len(), 2, "{lost:?}");
}

xml_choice! {
    /// Children of a type that streams.
    enum Item {
        /// A known one.
        element Careful(Careful) = N "item",
    }
}

xml_type! {
    /// A type that streams.
    struct Stream {} streams Item {
        /// What comes last.
        child last: Careful = N "last",
    }
}

#[test]
fn a_type_that_streams_is_checked_to_its_end() {
    let found = |xml: &str| check_streamed::<Stream>(xml.as_bytes(), (&N, "a"), &[N]);
    let everything = "<a xmlns='urn:n' i='1'><item/>loose<new/><item size='1'/><last/></a>";
    assert_eq!(found(everything), Ok(BTreeSet::new()));
    let last_first: Vec<_> = found("<a xmlns='urn:n'> <last/><item size='1.5'/></a>")
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        last_first,
        [
            r#"respelled size: "1.5" as "1""#,
            "reordered in {urn:n}a: {urn:n}item now stands before {urn:n}last",
            "white space dropped in {urn:n}a",
        ]
    );
    assert!(found("<a xmlns='urn:n'/><b/>").is_err());
}
