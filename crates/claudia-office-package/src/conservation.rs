//! The check that nothing was lost in reading: what a declared type read and what it kept as
//! [`Unread`](crate::Unread) is together everything the XML holds.
//!
//! A part is read, written again with everything unread put back where it was found, and compared with the original.
//! Both are taken apart by a small reader of this module's own, so that a mistake of [`XmlReader`] shows too.
//!
//! What is not the same is a [`Finding`]. A test over whole files expects none, or names the ones that are right: a `1`
//! that is written as `true`, say. Comments, processing instructions, prefixes and the order of attributes do not count.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::{NsReader, XmlVersion};

use crate::xml::is_blank;
use crate::{Error, Namespace, ReadLimits, StreamedXmlType, XmlName, XmlReader, XmlType, XmlWriter};

/// The name that errors have for a part that is checked.
const ORIGINAL: &str = "the original";
const REBUILT: &str = "the rebuilt part";

/// Something that is not the same after reading and writing again.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Finding {
    /// The original has it, and it was neither read nor kept as unread.
    Missing {
        /// The element it is in, or that is missing.
        at: String,
        /// What it is.
        what: String,
    },
    /// The original does not have it.
    Invented {
        /// The element it is in, or that was added.
        at: String,
        /// What it is.
        what: String,
    },
    /// The value of an attribute, or the characters of an element, are written in another way.
    Respelled {
        /// The attribute, or the element.
        name: XmlName,
        /// As the original has it.
        from: String,
        /// As it is written.
        to: String,
    },
    /// Two children changed places: their order was lost, or the file does not have the order of the declaration.
    Reordered {
        /// Their parent.
        parent: XmlName,
        /// What came first in the original, by its name; `#text` for characters.
        first: String,
        /// What comes before it now.
        now_before: String,
    },
    /// White space between the children of this element was dropped, as its type declares no characters.
    BlankDropped {
        /// The element.
        parent: XmlName,
    },
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { at, what } => write!(f, "missing at {at}: {what}"),
            Self::Invented { at, what } => write!(f, "invented at {at}: {what}"),
            Self::Respelled { name, from, to } => write!(f, "respelled {name}: {from:?} as {to:?}"),
            Self::Reordered {
                parent,
                first,
                now_before,
            } => write!(f, "reordered in {parent}: {now_before} now stands before {first}"),
            Self::BlankDropped { parent } => write!(f, "white space dropped in {parent}"),
        }
    }
}

/// Checks `T` with the part `original`, whose root element is `root`.
///
/// `namespaces` are those of the format: a namespace with several URIs counts as one.
///
/// # Errors
///
/// When the part cannot be read, or what was read cannot be written.
pub fn check<T: XmlType>(
    original: &[u8],
    root: (&Namespace, &str),
    namespaces: &[Namespace],
) -> Result<BTreeSet<Finding>, Error> {
    let xml = XmlReader::from_bytes(original, ORIGINAL, &ReadLimits::default());
    let value: T = xml.read_root(root.0, root.1)?;
    let mut rebuilt = Vec::new();
    let mut writer = XmlWriter::putting_back_unread(&mut rebuilt, namespaces);
    writer.element(root.0, root.1, &value)?;
    writer.finish()?;
    compare(original, &rebuilt, namespaces)
}

/// Checks a type that streams, as [`check`] does. Its items are read and written one after the other.
///
/// # Errors
///
/// When the part cannot be read, or what was read cannot be written.
pub fn check_streamed<T: StreamedXmlType>(
    original: &[u8],
    root: (&Namespace, &str),
    namespaces: &[Namespace],
) -> Result<BTreeSet<Finding>, Error> {
    let mut xml = XmlReader::from_bytes(original, ORIGINAL, &ReadLimits::default());
    let streaming = xml.stream_root::<T>(root.0, root.1)?;
    let mut rebuilt = Vec::new();
    let mut writer = XmlWriter::putting_back_unread(&mut rebuilt, namespaces);
    streaming.copy(root.0, root.1, &mut xml, &mut writer)?;
    xml.finish()?;
    writer.finish()?;
    compare(original, &rebuilt, namespaces)
}

/// The findings between two parts, both well-formed.
fn compare(original: &[u8], rebuilt: &[u8], namespaces: &[Namespace]) -> Result<BTreeSet<Finding>, Error> {
    let mut findings = BTreeSet::new();
    let original = Tree::parse(original, namespaces, ORIGINAL)?;
    let rebuilt = Tree::parse(rebuilt, namespaces, REBUILT)?;
    compare_elements(&original, &rebuilt, &original.name.local, &mut findings);
    Ok(findings)
}

/// An element with everything in it.
struct Tree {
    name: XmlName,
    attributes: BTreeMap<XmlName, String>,
    children: Vec<Node>,
}

enum Node {
    Element(Tree),
    Text(String),
}

impl Node {
    /// What this node is among its siblings: its name.
    fn key(&self) -> String {
        match self {
            Self::Element(element) => element.name.to_string(),
            Self::Text(_) => "#text".to_owned(),
        }
    }
}

impl Tree {
    /// The root element of `bytes`.
    fn parse(bytes: &[u8], namespaces: &[Namespace], part: &str) -> Result<Self, Error> {
        let damaged = |error: quick_xml::Error| Error::damaged(part, error);
        let mut reader = NsReader::from_reader(bytes);
        reader.config_mut().expand_empty_elements = true;
        let mut buffer = Vec::new();
        // The outermost stands for the document, and has the root element as its child.
        let mut open = vec![Self::named(name("", ""))];
        loop {
            buffer.clear();
            let text = match reader.read_event_into(&mut buffer).map_err(damaged)? {
                Event::Start(start) => {
                    open.push(Self::start(&reader, &start, namespaces).map_err(damaged)?);
                    continue;
                }
                Event::End(_) => {
                    let done = open.pop();
                    if let (Some(parent), Some(done)) = (open.last_mut(), done) {
                        parent.children.push(Node::Element(done));
                    }
                    continue;
                }
                Event::Text(text) => text.xml10_content().into_owned(),
                Event::CData(text) => text.xml10_content().into_owned(),
                Event::GeneralRef(reference) => match reference.resolve_char_ref().map_err(damaged)? {
                    Some(character) => character.to_string(),
                    None => quick_xml::escape::resolve_predefined_entity(&reference)
                        .unwrap_or_default()
                        .to_owned(),
                },
                Event::Eof => break,
                _ => continue,
            };
            if let Some(parent) = open.last_mut() {
                match parent.children.last_mut() {
                    Some(Node::Text(before)) => before.push_str(&text),
                    _ => parent.children.push(Node::Text(text)),
                }
            }
        }
        let document = open.pop().map_or_default(|document| document.children);
        let root = document.into_iter().find_map(|node| match node {
            Node::Element(root) => Some(root),
            Node::Text(_) => None,
        });
        root.ok_or_else(|| Error::damaged(part, "there is no root element"))
    }

    fn named(name: XmlName) -> Self {
        Self {
            name,
            attributes: BTreeMap::new(),
            children: Vec::new(),
        }
    }

    fn start(
        reader: &NsReader<&[u8]>,
        start: &BytesStart<'_>,
        namespaces: &[Namespace],
    ) -> Result<Self, quick_xml::Error> {
        let known = |uri: ResolveResult<'_>, local: &str| {
            let uri = match uri {
                ResolveResult::Bound(uri) => uri.0.to_owned(),
                _ => String::new(),
            };
            let written = name(&uri, local);
            let namespace = namespaces.iter().find(|namespace| written.is(namespace, local));
            namespace.map_or(written, |namespace| name(namespace.uri, local))
        };
        let (uri, local) = reader.resolver().resolve_element(start.name());
        let mut tree = Self::named(known(uri, local.as_ref()));
        for attribute in start.attributes() {
            let attribute = attribute?;
            if attribute.key.as_namespace_binding().is_none() {
                let (uri, local) = reader.resolver().resolve_attribute(attribute.key);
                let value = attribute.normalized_value(XmlVersion::Implicit1_0)?.into_owned();
                tree.attributes.insert(known(uri, local.as_ref()), value);
            }
        }
        Ok(tree)
    }

    fn texts(&self, blank: bool) -> Vec<&str> {
        let texts = self.children.iter().filter_map(|node| match node {
            Node::Text(text) => Some(text.as_str()),
            Node::Element(_) => None,
        });
        texts.filter(|text| is_blank(text) == blank).collect()
    }

    /// Its child elements by name, each with its number among all of them.
    fn elements(&self) -> BTreeMap<&XmlName, Vec<(usize, &Self)>> {
        let mut elements: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let children = self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        });
        for (index, element) in children.enumerate() {
            elements.entry(&element.name).or_default().push((index + 1, element));
        }
        elements
    }
}

fn name(uri: &str, local: &str) -> XmlName {
    XmlName {
        namespace: uri.into(),
        local: local.to_owned(),
    }
}

fn compare_elements(original: &Tree, rebuilt: &Tree, at: &str, findings: &mut BTreeSet<Finding>) {
    compare_attributes(original, rebuilt, at, findings);
    let same_children = compare_children(original, rebuilt, at, findings);
    let same_texts = compare_texts(original, rebuilt, at, findings);
    if same_children && same_texts {
        compare_order(original, rebuilt, findings);
    }
}

fn compare_attributes(original: &Tree, rebuilt: &Tree, at: &str, findings: &mut BTreeSet<Finding>) {
    for (name, value) in &original.attributes {
        match rebuilt.attributes.get(name) {
            None => {
                findings.insert(missing(at, format!("{name}={value:?}")));
            }
            Some(other) => compare_values(name, value, other, findings),
        }
    }
    for (name, value) in &rebuilt.attributes {
        if !original.attributes.contains_key(name) {
            findings.insert(invented(at, format!("{name}={value:?}")));
        }
    }
}

fn compare_values(name: &XmlName, from: &str, to: &str, findings: &mut BTreeSet<Finding>) {
    if from != to {
        findings.insert(Finding::Respelled {
            name: name.clone(),
            from: from.to_owned(),
            to: to.to_owned(),
        });
    }
}

/// Compares the first `a` with the first `a`, the second with the second, and so on. Whether both have as many.
fn compare_children(original: &Tree, rebuilt: &Tree, at: &str, findings: &mut BTreeSet<Finding>) -> bool {
    let (original, rebuilt) = (original.elements(), rebuilt.elements());
    let names: BTreeSet<_> = original.keys().chain(rebuilt.keys()).collect();
    let mut are_the_same = true;
    for name in names {
        let of = |elements: &BTreeMap<&XmlName, Vec<_>>| elements.get(*name).cloned().unwrap_or_default();
        let (here, there) = (of(&original), of(&rebuilt));
        for ((number, child), (_, other)) in here.iter().zip(&there) {
            compare_elements(child, other, &format!("{at}/{}[{number}]", child.name.local), findings);
        }
        for (number, _) in here.iter().skip(there.len()) {
            findings.insert(missing(
                &format!("{at}/{}[{number}]", name.local),
                "the element".to_owned(),
            ));
        }
        for (number, _) in there.iter().skip(here.len()) {
            findings.insert(invented(
                &format!("{at}/{}[{number}]", name.local),
                "the element".to_owned(),
            ));
        }
        are_the_same &= here.len() == there.len();
    }
    are_the_same
}

/// Compares the characters between the children. Whether both have as many stretches of them, not counting blank ones.
fn compare_texts(original: &Tree, rebuilt: &Tree, at: &str, findings: &mut BTreeSet<Finding>) -> bool {
    let (here, there) = (original.texts(false), rebuilt.texts(false));
    for (from, to) in here.iter().zip(&there) {
        compare_values(&original.name, from, to, findings);
    }
    for text in here.iter().skip(there.len()) {
        findings.insert(missing(at, format!("the text {text:?}")));
    }
    for text in there.iter().skip(here.len()) {
        findings.insert(invented(at, format!("the text {text:?}")));
    }
    let (blanks, other_blanks) = (original.texts(true), rebuilt.texts(true));
    match blanks.len().cmp(&other_blanks.len()) {
        Ordering::Equal => {
            for (from, to) in blanks.iter().zip(&other_blanks) {
                compare_values(&original.name, from, to, findings);
            }
        }
        Ordering::Greater => {
            findings.insert(Finding::BlankDropped {
                parent: original.name.clone(),
            });
        }
        Ordering::Less => {
            findings.insert(invented(at, "white space".to_owned()));
        }
    }
    here.len() == there.len()
}

/// Finds children that changed places. Both have the same children by number and name.
fn compare_order(original: &Tree, rebuilt: &Tree, findings: &mut BTreeSet<Finding>) {
    let has_as_many_blanks = original.texts(true).len() == rebuilt.texts(true).len();
    let keys = |tree: &Tree| -> Vec<String> {
        let counted = tree.children.iter().filter(|node| match node {
            Node::Text(text) => has_as_many_blanks || !is_blank(text),
            Node::Element(_) => true,
        });
        counted.map(Node::key).collect()
    };
    let mut now = keys(rebuilt);
    for (index, first) in keys(original).into_iter().enumerate() {
        let Some(found) = now[index..].iter().position(|key| *key == first) else {
            continue;
        };
        if found > 0 {
            findings.insert(Finding::Reordered {
                parent: original.name.clone(),
                first: first.clone(),
                now_before: now[index].clone(),
            });
            now[index..=index + found].rotate_right(1);
        }
    }
}

fn missing(at: &str, what: String) -> Finding {
    Finding::Missing {
        at: at.to_owned(),
        what,
    }
}

fn invented(at: &str, what: String) -> Finding {
    Finding::Invented {
        at: at.to_owned(),
        what,
    }
}

#[cfg(test)]
mod tests;
