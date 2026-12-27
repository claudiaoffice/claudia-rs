//! What a reader did not know.

use std::sync::Arc;

use crate::{FilePosition, XmlAttribute, XmlName, XmlReader};

/// Something in a file that its reader did not know, kept whole in the value it was found in.
///
/// It is up to the caller to say what it means: that something is lost, or that it is harmless.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// What it is.
    pub kind: UnreadKind,
    /// Its name; for a value the name of its attribute, for text the name of the element it stands in.
    pub name: XmlName,
    /// All of it: an element as the file has it, with everything inside; of the others the value or the characters,
    /// with references resolved. Empty for a part, whose bytes [`Package::read_part`](crate::Package::read_part) gives.
    pub raw: String,
    /// Where it was found: an element itself, or the element that has it.
    pub position: FilePosition,
    /// How many child elements its parent has before it; `None` for what is no child, such as an attribute.
    pub(crate) elements_before: Option<usize>,
    /// The namespaces in scope, for an element.
    pub(crate) scope: Arc<NamespaceScope>,
}

impl Unread {
    /// The part `name`, which nobody read.
    pub(crate) fn part(name: &str) -> Self {
        let position = FilePosition {
            part: name.into(),
            path: Arc::default(),
        };
        Self::plain(UnreadKind::Part, unqualified(name), String::new(), position)
    }

    /// A relationship nobody followed, for a file library whose format has them: its type as its `name`, and as `raw`
    /// what it leads to.
    #[must_use]
    pub fn relationship(name: &str, target: &str, position: FilePosition) -> Self {
        Self::plain(UnreadKind::Relationship, unqualified(name), target.to_owned(), position)
    }

    /// An attribute, or its value, of the element that `xml` handed out last. Declared types do this themselves; it is for
    /// an [`XmlType`](crate::XmlType) written by hand.
    pub fn attribute(kind: UnreadKind, attribute: XmlAttribute, xml: &mut XmlReader<'_>) -> Self {
        Self::plain(kind, attribute.name, attribute.value, xml.position())
    }

    /// Characters in the element that `xml` handed out last: known ones that do not fit, or such where there are none. As
    /// [`Unread::attribute`], for a type written by hand.
    pub fn text(kind: UnreadKind, text: String, xml: &mut XmlReader<'_>) -> Self {
        let position = xml.position();
        let name = position
            .path
            .last()
            .map_or_else(|| unqualified(""), |step| step.name.clone());
        Self {
            elements_before: Some(xml.child_elements()),
            ..Self::plain(kind, name, text, position)
        }
    }

    fn plain(kind: UnreadKind, name: XmlName, raw: String, position: FilePosition) -> Self {
        Self {
            kind,
            name,
            raw,
            position,
            elements_before: None,
            scope: Arc::default(),
        }
    }
}

fn unqualified(name: &str) -> XmlName {
    XmlName {
        namespace: Arc::default(),
        local: name.to_owned(),
    }
}

/// What an [`Unread`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnreadKind {
    /// A part of the package that nobody read to its end.
    Part,
    /// An element its parent does not know, or knows only once and has twice.
    Element,
    /// An attribute its element does not know.
    Attribute,
    /// The value of an attribute or of an element that is known, but not with this value.
    Value,
    /// Characters where the format has none.
    Text,
    /// A relationship between parts, for formats that have them.
    Relationship,
}

/// The namespaces in scope somewhere, by prefix; the prefix of the default namespace is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NamespaceScope(Vec<(String, String)>);

impl NamespaceScope {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(prefix, uri)| (prefix.as_str(), uri.as_str()))
    }
}

impl<'a> FromIterator<(&'a str, &'a str)> for NamespaceScope {
    fn from_iter<T: IntoIterator<Item = (&'a str, &'a str)>>(bindings: T) -> Self {
        let owned = bindings
            .into_iter()
            .map(|(prefix, uri)| (prefix.to_owned(), uri.to_owned()));
        Self(owned.collect())
    }
}
