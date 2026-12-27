//! A type written by hand, as a file library needs one where a declaration cannot say what to read: here a box that is
//! read by what the prefix in its attribute stands for. It keeps what it does not know as a declared type does.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use claudia_office_package::conservation;
use claudia_office_package::{
    Error, Namespace, OpenElement, ReadLimits, Unread, UnreadKind, XmlChild, XmlReader, XmlType, XmlWriter,
};

const N: Namespace = Namespace::new("n", "urn:notes");
const BOX: (&Namespace, &str) = (&N, "box");

/// What a box is for, with everything in it unread.
#[derive(Debug, PartialEq)]
struct PrefixedBox {
    prefix: Option<String>,
    /// The namespace that the prefix stands for.
    namespace: Option<String>,
    unread: Vec<Unread>,
}

impl XmlType for PrefixedBox {
    fn read(mut element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Self, Error> {
        let mut value = Self {
            prefix: None,
            namespace: None,
            unread: Vec::new(),
        };
        for attribute in std::mem::take(&mut element.attributes) {
            if attribute.name.is(&Namespace::NONE, "for") {
                value.namespace = xml.namespace_of(&attribute.value).map(str::to_owned);
                value.prefix = Some(attribute.value);
            } else {
                value
                    .unread
                    .push(Unread::attribute(UnreadKind::Attribute, attribute, xml));
            }
        }
        while let Some(child) = xml.next_child(&element)? {
            let unread = match child {
                XmlChild::Element(child) => xml.capture(child)?,
                XmlChild::Text(text) => Unread::text(UnreadKind::Text, text, xml),
            };
            value.unread.push(unread);
        }
        Ok(value)
    }

    fn write_content(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
        if let Some(prefix) = &self.prefix {
            xml.attribute(&Namespace::NONE, "for", prefix)?;
        }
        xml.unread(&self.unread)
    }
}

fn read(xml: &str) -> PrefixedBox {
    XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default())
        .read_root(BOX.0, BOX.1)
        .unwrap()
}

#[test]
fn a_prefix_stands_for_the_innermost_namespace_declared_with_it() {
    let namespace = |xml| read(xml).namespace;
    assert_eq!(
        namespace("<n:box xmlns:n='urn:notes' xmlns:a='urn:a' for='a'/>").as_deref(),
        Some("urn:a")
    );
    assert_eq!(namespace("<n:box xmlns:n='urn:notes' for='a'/>"), None);
    assert_eq!(
        namespace("<box xmlns='urn:notes' for=''/>").as_deref(),
        Some("urn:notes")
    );

    let nested = "<r xmlns:n='urn:notes' xmlns:a='urn:outer'><n:box xmlns:a='urn:inner' for='a'/><n:box for='a'/></r>";
    let mut xml = XmlReader::from_bytes(nested.as_bytes(), "a.xml", &ReadLimits::default());
    let root = xml.root().unwrap();
    let mut found = Vec::new();
    while let Some(XmlChild::Element(child)) = xml.next_child(&root).unwrap() {
        found.push(PrefixedBox::read(child, &mut xml).unwrap().namespace.unwrap());
    }
    assert_eq!(found, ["urn:inner", "urn:outer"]);
}

#[test]
fn a_type_written_by_hand_keeps_what_it_does_not_know_in_its_place() {
    let xml = "<n:box xmlns:n='urn:notes' for='n' colour='red'>loose<n:a>one</n:a>words<n:b x='1'/></n:box>";
    let value = read(xml);
    let found: Vec<_> = value
        .unread
        .iter()
        .map(|unread| (unread.kind, unread.name.local.as_str(), unread.raw.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (UnreadKind::Attribute, "colour", "red"),
            (UnreadKind::Text, "box", "loose"),
            (UnreadKind::Element, "a", "<n:a>one</n:a>"),
            (UnreadKind::Text, "box", "words"),
            (UnreadKind::Element, "b", "<n:b x='1'></n:b>"),
        ]
    );
    let lost = conservation::check::<PrefixedBox>(xml.as_bytes(), BOX, &[N]).unwrap();
    assert!(lost.is_empty(), "{lost:?}");
}

/// A box that keeps the children named `a` apart from the others.
#[derive(Debug)]
struct SortedBox {
    others: Vec<Unread>,
    a: Vec<Unread>,
}

impl XmlType for SortedBox {
    fn read(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Self, Error> {
        let all = PrefixedBox::read(element, xml)?.unread;
        let (a, others) = all.into_iter().partition(|unread| unread.name.local == "a");
        Ok(Self { others, a })
    }

    fn write_content(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
        xml.unread(&self.others)?;
        xml.unread(&self.a)
    }
}

#[test]
fn what_is_kept_in_several_lists_goes_back_to_where_it_was_found() {
    let xml = "<n:box xmlns:n='urn:notes'><n:a/>first<n:b/><n:a/>second<n:a/><n:c/>last</n:box>";
    let lost = conservation::check::<SortedBox>(xml.as_bytes(), BOX, &[N]).unwrap();
    assert!(lost.is_empty(), "{lost:?}");
}

#[test]
fn a_real_file_gets_nothing_of_what_a_type_written_by_hand_does_not_know() {
    let value = read("<n:box xmlns:n='urn:notes' for='n' colour='red'>loose<n:a/></n:box>");
    let mut written = Vec::new();
    let mut xml = XmlWriter::new(&mut written, &[N]);
    xml.element(BOX.0, BOX.1, &value).unwrap();
    xml.finish().unwrap();
    assert!(
        String::from_utf8(written)
            .unwrap()
            .ends_with("<n:box xmlns:n=\"urn:notes\" for=\"n\"/>")
    );
}
