//! The first place where two XML trees differ.

use std::collections::BTreeSet;

use crate::xml::{Attribute, Element, Name, Node};

/// Where two trees differ, and what each has there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mismatch {
    pub(crate) at: String,
    pub(crate) expected: String,
    pub(crate) found: String,
}

impl Mismatch {
    fn new(at: String, expected: String, found: String) -> Self {
        Self { at, expected, found }
    }
}

/// The first difference between `expected` and `found`, in document order.
pub(crate) fn first_difference(expected: &Element, found: &Element) -> Option<Mismatch> {
    elements(expected, found, &format!("/{}", expected.shown))
}

/// The first difference of two elements at `at`: their names, then their attributes, then their children.
fn elements(expected: &Element, found: &Element, at: &str) -> Option<Mismatch> {
    if expected.name.local != found.name.local {
        return Some(Mismatch::new(at.to_owned(), tag(expected), tag(found)));
    }
    if expected.name.namespace != found.name.namespace {
        return Some(Mismatch::new(
            at.to_owned(),
            tag_in_namespace(expected),
            tag_in_namespace(found),
        ));
    }
    attributes(expected, found, at).or_else(|| children(expected, found, at))
}

/// An element as a difference shows it: its name as written.
fn tag(element: &Element) -> String {
    format!("<{}>", element.shown)
}

/// An element with its namespace, for elements that differ in nothing else.
fn tag_in_namespace(element: &Element) -> String {
    match element.name.namespace.as_str() {
        "" => format!("<{}> in no namespace", element.shown),
        namespace => format!("<{}> in {namespace}", element.shown),
    }
}

fn attributes(expected: &Element, found: &Element, at: &str) -> Option<Mismatch> {
    let names: BTreeSet<_> = expected.attributes.keys().chain(found.attributes.keys()).collect();
    names.into_iter().find_map(|name| {
        let (before, after) = (expected.attributes.get(name), found.attributes.get(name));
        if before.map(|a| &a.value) == after.map(|a| &a.value) {
            return None;
        }
        let shown = before.or(after).map_or("", |a| a.shown.as_str());
        Some(Mismatch::new(format!("{at}/@{shown}"), valued(before), valued(after)))
    })
}

fn valued(attribute: Option<&Attribute>) -> String {
    attribute.map_or_else(|| "nothing".to_owned(), |a| format!("{:?}", a.value))
}

fn children(expected: &Element, found: &Element, at: &str) -> Option<Mismatch> {
    let count = expected.children.len().max(found.children.len());
    (0..count).find_map(|index| {
        let (before, after) = (expected.children.get(index), found.children.get(index));
        let side = if before.is_some() { expected } else { found };
        let step = format!("{at}/{}", step(&side.children, index));
        match (before, after) {
            (Some(Node::Element(a)), Some(Node::Element(b))) => elements(a, b, &step),
            (Some(Node::Text(a)), Some(Node::Text(b))) if a == b => None,
            _ => Some(Mismatch::new(step, shown(before), shown(after))),
        }
    })
}

/// The path step to the child at `index`: its name, or `text()`, with its place among the siblings of that name.
fn step(siblings: &[Node], index: usize) -> String {
    let name = name_of(&siblings[index]);
    let place = siblings[..index]
        .iter()
        .filter(|sibling| name_of(sibling) == name)
        .count()
        + 1;
    match &siblings[index] {
        Node::Element(element) => format!("{}[{place}]", element.shown),
        Node::Text(_) => format!("text()[{place}]"),
    }
}

/// An element's name; text has none.
fn name_of(node: &Node) -> Option<&Name> {
    match node {
        Node::Element(element) => Some(&element.name),
        Node::Text(_) => None,
    }
}

fn shown(node: Option<&Node>) -> String {
    match node {
        Some(Node::Element(element)) => tag(element),
        Some(Node::Text(text)) => format!("text {text:?}"),
        None => "nothing".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::parse;

    fn difference(expected: &str, found: &str) -> Option<(String, String, String)> {
        let tree = |xml: &str| parse(xml.as_bytes()).expect("well-formed XML");
        first_difference(&tree(expected), &tree(found)).map(|m| (m.at, m.expected, m.found))
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "it stands for what `difference` returns, to compare with it"
    )]
    fn at(at: &str, expected: &str, found: &str) -> Option<(String, String, String)> {
        Some((at.into(), expected.into(), found.into()))
    }

    #[test]
    fn trees_that_differ_only_in_what_does_not_count_are_the_same() {
        let expected = "<a:doc xmlns:a=\"urn:x\" a:one=\"1\" two=\"2\">\n  <a:p>x</a:p>\n</a:doc>";
        assert_eq!(
            difference(
                expected,
                r#"<doc xmlns="urn:x" xmlns:b="urn:x" two="2" b:one="1"><p>x</p></doc>"#
            ),
            None
        );
    }

    #[test]
    fn a_changed_text_is_found_with_its_place() {
        let found = difference("<doc><p>a</p><p>Milk</p></doc>", "<doc><p>a</p><p>Oat milk</p></doc>");
        assert_eq!(found, at("/doc/p[2]/text()[1]", r#"text "Milk""#, r#"text "Oat milk""#));
    }

    #[test]
    fn a_changed_missing_or_extra_attribute_is_found() {
        assert_eq!(
            difference(r#"<d a="1"/>"#, r#"<d a="2"/>"#),
            at("/d/@a", r#""1""#, r#""2""#)
        );
        assert_eq!(difference(r#"<d a="1"/>"#, "<d/>"), at("/d/@a", r#""1""#, "nothing"));
        assert_eq!(difference("<d/>", r#"<d b="1"/>"#), at("/d/@b", "nothing", r#""1""#));
    }

    #[test]
    fn a_missing_or_extra_child_is_found() {
        assert_eq!(
            difference("<d><p/><p/></d>", "<d><p/></d>"),
            at("/d/p[2]", "<p>", "nothing")
        );
        assert_eq!(
            difference("<d><p/></d>", "<d><p/><q>x</q></d>"),
            at("/d/q[1]", "nothing", "<q>")
        );
        assert_eq!(
            difference("<d><p/></d>", "<d>x</d>"),
            at("/d/p[1]", "<p>", r#"text "x""#)
        );
    }

    #[test]
    fn another_element_or_namespace_is_found() {
        assert_eq!(difference("<d><p/></d>", "<d><q/></d>"), at("/d/p[1]", "<p>", "<q>"));
        let other = difference(r#"<a:d xmlns:a="urn:a"/>"#, r#"<a:d xmlns:a="urn:b"/>"#);
        assert_eq!(other, at("/a:d", "<a:d> in urn:a", "<a:d> in urn:b"));
        assert_eq!(
            difference("<d/>", r#"<d xmlns="urn:x"/>"#),
            at("/d", "<d> in no namespace", "<d> in urn:x")
        );
    }

    #[test]
    fn the_first_difference_in_document_order_is_reported() {
        let found = difference(r#"<d><p a="1">x</p><p>y</p></d>"#, r#"<d><p a="2">z</p><q/></d>"#);
        assert_eq!(found, at("/d/p[1]/@a", r#""1""#, r#""2""#));
    }
}
