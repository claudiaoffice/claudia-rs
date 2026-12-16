//! An XML part as a tree of what counts in a comparison: names by namespace, attributes without order, text without
//! the whitespace that only lays out elements.

use std::collections::BTreeMap;

use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::name::{QName, ResolveResult};
use quick_xml::{NsReader, XmlVersion};

/// The namespace of `xml:space`, bound to the prefix `xml` in every document.
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// A name by its namespace and local part; the prefix it was written with does not count.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Name {
    pub(crate) namespace: String,
    pub(crate) local: String,
}

/// An attribute's value, with its name as written, to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Attribute {
    pub(crate) shown: String,
    pub(crate) value: String,
}

/// An element: its name, its name as written, its attributes and its children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Element {
    pub(crate) name: Name,
    pub(crate) shown: String,
    pub(crate) attributes: BTreeMap<Name, Attribute>,
    pub(crate) children: Vec<Node>,
}

/// A child of an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Node {
    Element(Element),
    Text(String),
}

/// An element being read: the element so far, and whether whitespace counts in it (`xml:space`).
struct Open {
    element: Element,
    preserves_space: bool,
}

/// The root element of `data`, or what the XML reader said is wrong with it.
pub(crate) fn parse(data: &[u8]) -> Result<Element, String> {
    let mut reader = NsReader::from_reader(data);
    let mut open: Vec<Open> = Vec::new();
    let mut buffer = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buffer).map_err(|e| e.to_string())?;
        let closed = match event {
            Event::Start(start) => {
                open.push(opened(&reader, &start, &open)?);
                None
            }
            Event::Empty(start) => Some(opened(&reader, &start, &open)?),
            Event::End(_) => open.pop(),
            Event::Text(text) => {
                add_text(&mut open, &text.xml10_content())?;
                None
            }
            Event::CData(cdata) => {
                add_text(&mut open, &cdata.xml10_content())?;
                None
            }
            Event::GeneralRef(reference) => {
                add_text(&mut open, &referenced(&reference)?)?;
                None
            }
            Event::Eof => return Err("the part has no root element".into()),
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => None,
        };
        if let Some(element) = closed.map(finished) {
            match open.last_mut() {
                Some(parent) => parent.element.children.push(Node::Element(element)),
                None => return nothing_after_the_root(&mut reader, &mut buffer).map(|()| element),
            }
        }
        buffer.clear();
    }
}

/// Reads the part to its end after the root element, where only whitespace, comments and instructions may stand.
fn nothing_after_the_root(reader: &mut NsReader<&[u8]>, buffer: &mut Vec<u8>) -> Result<(), String> {
    loop {
        buffer.clear();
        match reader.read_event_into(buffer).map_err(|e| e.to_string())? {
            Event::Eof => return Ok(()),
            Event::Text(text) if is_whitespace(&text.xml10_content()) => {}
            Event::Comment(_) | Event::PI(_) => {}
            _ => return Err("there is more than whitespace after the root element".into()),
        }
    }
}

/// The element `start` opens, inside the elements `open`.
fn opened(reader: &NsReader<&[u8]>, start: &BytesStart<'_>, open: &[Open]) -> Result<Open, String> {
    let (namespace, local) = reader.resolver().resolve_element(start.name());
    let mut attributes = BTreeMap::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|e| e.to_string())?;
        if attribute.key.as_namespace_binding().is_some() {
            continue;
        }
        let (namespace, local) = reader.resolver().resolve_attribute(attribute.key);
        let name = Name {
            namespace: namespace_of(namespace, attribute.key)?,
            local: local.as_ref().to_owned(),
        };
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|e| e.to_string())?;
        attributes.insert(
            name,
            Attribute {
                shown: attribute.key.as_ref().to_owned(),
                value: value.into_owned(),
            },
        );
    }
    let space = Name {
        namespace: XML_NAMESPACE.to_owned(),
        local: "space".to_owned(),
    };
    let preserves_space = match attributes.get(&space).map(|a| a.value.as_str()) {
        Some(value) => value == "preserve",
        None => open.last().is_some_and(|parent| parent.preserves_space),
    };
    let element = Element {
        name: Name {
            namespace: namespace_of(namespace, start.name())?,
            local: local.as_ref().to_owned(),
        },
        shown: start.name().as_ref().to_owned(),
        attributes,
        children: Vec::new(),
    };
    Ok(Open {
        element,
        preserves_space,
    })
}

/// The namespace a name was resolved to: none for a name without a prefix outside a default namespace.
fn namespace_of(resolved: ResolveResult<'_>, name: QName<'_>) -> Result<String, String> {
    match resolved {
        ResolveResult::Bound(namespace) => Ok(namespace.0.to_owned()),
        ResolveResult::Unbound => Ok(String::new()),
        ResolveResult::Unknown(prefix) => Err(format!("the prefix of {} is not declared: {prefix}", name.as_ref())),
    }
}

/// The text a character or entity reference stands for.
fn referenced(reference: &BytesRef<'_>) -> Result<String, String> {
    if let Some(character) = reference.resolve_char_ref().map_err(|e| e.to_string())? {
        return Ok(character.to_string());
    }
    quick_xml::escape::resolve_predefined_entity(reference)
        .map(str::to_owned)
        .ok_or_else(|| format!("an entity XML does not define: &{};", &**reference))
}

/// Adds `text` to the element being read, joined to the text before it; before the root only whitespace may stand.
fn add_text(open: &mut [Open], text: &str) -> Result<(), String> {
    let Some(current) = open.last_mut() else {
        return if is_whitespace(text) {
            Ok(())
        } else {
            Err("there is text before the root element".into())
        };
    };
    match current.element.children.last_mut() {
        Some(Node::Text(before)) => before.push_str(text),
        _ => current.element.children.push(Node::Text(text.to_owned())),
    }
    Ok(())
}

/// The element, read to its end, without the line breaks and indentation that only lay out its children.
fn finished(open: Open) -> Element {
    let Open {
        mut element,
        preserves_space,
    } = open;
    let lays_out = element.children.iter().any(|node| matches!(node, Node::Element(_)));
    if lays_out && !preserves_space {
        element
            .children
            .retain(|node| !matches!(node, Node::Text(text) if lays_out_lines(text)));
    }
    element
}

/// Whether `text` only breaks lines and indents: whitespace with a line break in it. A space on one line between two
/// elements is content (a space between two spans of a paragraph), not layout.
fn lays_out_lines(text: &str) -> bool {
    is_whitespace(text) && text.contains('\n')
}

/// Whether `text` is only XML's whitespace.
fn is_whitespace(text: &str) -> bool {
    text.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(xml: &str) -> Element {
        parse(xml.as_bytes()).expect("well-formed XML")
    }

    fn elements(element: &Element) -> Vec<&Element> {
        element
            .children
            .iter()
            .filter_map(|node| match node {
                Node::Element(child) => Some(child),
                Node::Text(_) => None,
            })
            .collect()
    }

    fn texts(element: &Element) -> Vec<&str> {
        element
            .children
            .iter()
            .filter_map(|node| match node {
                Node::Text(text) => Some(text.as_str()),
                Node::Element(_) => None,
            })
            .collect()
    }

    #[test]
    fn a_name_is_its_namespace_and_local_part_whatever_the_prefix() {
        let a = root(r#"<a:doc xmlns:a="urn:x" a:id="1"/>"#);
        let b = root(r#"<b:doc xmlns:b="urn:x" b:id="1"/>"#);
        assert_eq!(
            (a.name.clone(), a.attributes.keys().collect::<Vec<_>>()),
            (b.name, b.attributes.keys().collect())
        );
        assert_eq!(
            a.name,
            Name {
                namespace: "urn:x".into(),
                local: "doc".into()
            }
        );
        assert_eq!(a.shown, "a:doc");
    }

    #[test]
    fn the_default_namespace_names_elements_but_not_attributes() {
        let doc = root(r#"<doc xmlns="urn:x" id="1"/>"#);
        assert_eq!(doc.name.namespace, "urn:x");
        let id = Name {
            namespace: String::new(),
            local: "id".into(),
        };
        assert_eq!(doc.attributes.get(&id).map(|a| a.value.as_str()), Some("1"));
    }

    #[test]
    fn namespace_declarations_are_not_attributes() {
        assert!(root(r#"<doc xmlns="urn:x" xmlns:a="urn:a"/>"#).attributes.is_empty());
    }

    #[test]
    fn whitespace_between_elements_does_not_count() {
        let doc = root("<doc>\n  <p>a b </p>\n  <p/>\n</doc>");
        assert_eq!(texts(&doc), Vec::<&str>::new());
        let p = elements(&doc)[0];
        assert_eq!(texts(p), ["a b "]);
    }

    #[test]
    fn a_space_between_elements_on_one_line_counts() {
        assert_eq!(texts(&root("<p><s>a</s> <s>b</s></p>")), [" "]);
    }

    #[test]
    fn nothing_but_whitespace_may_stand_outside_the_root() {
        assert_eq!(root("\n<doc/>\n").children, Vec::new());
        assert_eq!(root("<doc/>\n<!-- c --><?pi x?>").children, Vec::new());
        assert!(parse(b"<doc/><other/>").is_err(), "a second root element");
        assert!(parse(b"<doc/>junk").is_err(), "text after the root");
        assert!(parse(b"junk<doc/>").is_err(), "text before the root");
        assert!(parse(b"<doc/>&amp;").is_err(), "a reference after the root");
    }

    #[test]
    fn text_beside_elements_counts_with_its_spaces() {
        let p = root("<p>a <span>b</span> c</p>");
        assert_eq!(texts(&p), ["a ", " c"]);
    }

    #[test]
    fn whitespace_counts_where_xml_space_preserves_it_and_in_an_element_of_text_alone() {
        let doc = root("<doc xml:space=\"preserve\">\n<p/>\n<q xml:space=\"default\">\n<r/>\n</q></doc>");
        assert_eq!(texts(&doc), ["\n", "\n"]);
        let q = elements(&doc)[1];
        assert_eq!(texts(q), Vec::<&str>::new());
        assert_eq!(texts(&root("<t> </t>")), [" "]);
    }

    #[test]
    fn references_and_cdata_are_the_text_they_stand_for() {
        assert_eq!(texts(&root("<t>a &amp; b &#x41;<![CDATA[<c>]]></t>")), ["a & b A<c>"]);
        let value = root(r#"<t v="&lt;&#65;"/>"#)
            .attributes
            .into_values()
            .map(|a| a.value)
            .collect::<Vec<_>>();
        assert_eq!(value, ["<A"]);
    }

    #[test]
    fn comments_instructions_and_the_declaration_do_not_count() {
        let plain = root("<doc><p>x</p></doc>");
        assert_eq!(
            root("<?xml version='1.0'?><!-- c --><doc><?pi x?><p>x<!-- c --></p></doc>"),
            plain
        );
    }

    #[test]
    fn a_part_that_is_not_well_formed_is_refused() {
        assert!(parse(b"<doc><p></doc>").is_err());
        assert!(parse(b"<a:doc/>").is_err(), "an unknown prefix");
        assert!(parse(b"").is_err(), "no root element");
        assert!(parse(b"<t>&nope;</t>").is_err(), "an unknown entity");
        assert!(parse(br#"<t v="&nope;"/>"#).is_err(), "an unknown entity in a value");
    }
}
