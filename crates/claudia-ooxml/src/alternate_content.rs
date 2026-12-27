//! Alternate content: the same thing several times, for programs that know more and programs that know less.

use claudia_office_package::{
    Error, Namespace, OpenElement, Unread, UnreadKind, XmlAttribute, XmlChild, XmlChoice, XmlReader, XmlType, XmlWriter,
};

use crate::namespaces::MC;

const CHOICE: &str = "Choice";
const FALLBACK: &str = "Fallback";
const REQUIRES: &str = "Requires";

/// An item of a list in which alternate content can stand.
pub trait AlternateItem: XmlChoice {
    /// The namespaces whose elements the format's library can read, or at least find the words in. An alternative that
    /// needs another one is skipped.
    ///
    /// All lists of a format should name the same. Else a text box could come out of one alternative in one place, and
    /// out of another alternative in another.
    const UNDERSTOOD: &'static [Namespace];
}

/// `mc:AlternateContent`, wherever it stands: the same thing in several forms, of which exactly one counts.
///
/// That is the first choice that needs nothing the library does not understand, or else the fallback. Its items are
/// those of the list around it.
#[derive(Debug, Clone, PartialEq)]
pub struct AlternateContent<T> {
    /// Which one was taken. `None` when there was none to take.
    pub taken: Option<Alternative>,
    /// What stands in the one that was taken.
    pub items: Vec<T>,
    /// The choices before the one that was taken: a newer program shows one of them, and may show more than what was
    /// taken. Whether that is a loss is for the caller to say.
    pub skipped: Vec<Unread>,
    /// What comes after the one that was taken: the same once more, for programs that know less.
    pub not_taken: Vec<Unread>,
    /// What is unknown. When nothing stands in for the choices, as there is no fallback or an empty one, that is the first
    /// of them; the others are then in [`AlternateContent::not_taken`].
    pub unread: Vec<Unread>,
}

/// One of the forms of [`AlternateContent`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alternative {
    /// A choice.
    Choice {
        /// The prefixes of the namespaces it needs, as they are written.
        requires: String,
    },
    /// What is left for programs that understand no choice.
    Fallback,
}

impl<T> Default for AlternateContent<T> {
    fn default() -> Self {
        Self {
            taken: None,
            items: Vec::new(),
            skipped: Vec::new(),
            not_taken: Vec::new(),
            unread: Vec::new(),
        }
    }
}

impl<T: AlternateItem> XmlType for AlternateContent<T> {
    fn read(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Self, Error> {
        read_alternatives(element, xml, T::UNDERSTOOD, |child, xml| match child {
            XmlChild::Element(child) => T::read(child, xml).map(Some),
            XmlChild::Text(text) => Ok(match T::from_text(text) {
                Ok(item) => Some(item),
                Err(blank) if blank.trim().is_empty() => None,
                Err(unknown) => Some(T::from_unread(Unread::text(UnreadKind::Text, unknown, xml))),
            }),
        })
    }

    fn write_content(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
        for unread in [&self.unread, &self.skipped, &self.not_taken] {
            xml.unread(unread)?;
        }
        match &self.taken {
            Some(Alternative::Choice { requires }) => {
                xml.start(&MC, CHOICE)?;
                xml.attribute(&Namespace::NONE, REQUIRES, requires)?;
            }
            Some(Alternative::Fallback) => xml.start(&MC, FALLBACK)?,
            None => return Ok(()),
        }
        self.items.iter().try_for_each(|item| item.write(xml))?;
        xml.end()
    }
}

/// Reads `element`, an `mc:AlternateContent` just handed out by `xml`, and gives the children of the one that counts to
/// `read_child`, which leaves out what it answers with `None`. For lists that are no [`XmlChoice`].
///
/// # Errors
///
/// When the XML is damaged or a limit is reached.
pub fn read_alternatives<T>(
    mut element: OpenElement,
    xml: &mut XmlReader<'_>,
    understood: &[Namespace],
    mut read_child: impl FnMut(XmlChild, &mut XmlReader<'_>) -> Result<Option<T>, Error>,
) -> Result<AlternateContent<T>, Error> {
    let mut content = AlternateContent::default();
    keep_unknown(std::mem::take(&mut element.attributes), &mut content.unread, xml);
    while let Some(child) = xml.next_child(&element)? {
        let mut child = match child {
            XmlChild::Element(child) => child,
            XmlChild::Text(text) if text.trim().is_empty() => continue,
            XmlChild::Text(text) => {
                content.unread.push(Unread::text(UnreadKind::Text, text, xml));
                continue;
            }
        };
        let is_choice = child.name.is(&MC, CHOICE);
        if !is_choice && !child.name.is(&MC, FALLBACK) {
            content.unread.push(xml.capture(child)?);
        } else if content.taken.is_some() {
            content.not_taken.push(xml.capture(child)?);
        } else if let Some(alternative) = as_understood(&child, is_choice, xml, understood) {
            let attributes = std::mem::take(&mut child.attributes);
            let unknown = attributes.into_iter().filter(|attribute| !is_requires(attribute));
            keep_unknown(unknown, &mut content.unread, xml);
            while let Some(inside) = xml.next_child(&child)? {
                content.items.extend(read_child(inside, xml)?);
            }
            content.taken = Some(alternative);
        } else {
            content.skipped.push(xml.capture(child)?);
        }
    }
    if content.items.is_empty() && !matches!(content.taken, Some(Alternative::Choice { .. })) {
        // One of them has the words. A program that knew them all would show the first.
        let others = content.skipped.split_off(content.skipped.len().min(1));
        content.unread.append(&mut content.skipped);
        content.not_taken.extend(others);
    }
    Ok(content)
}

/// The alternative that `element` is, if everything it needs is `understood`.
fn as_understood(
    element: &OpenElement,
    is_choice: bool,
    xml: &XmlReader<'_>,
    understood: &[Namespace],
) -> Option<Alternative> {
    if !is_choice {
        return Some(Alternative::Fallback);
    }
    let requires = &element
        .attributes
        .iter()
        .find(|attribute| is_requires(attribute))?
        .value;
    let is_known = |prefix: &str| {
        let uri = xml.namespace_of(prefix);
        uri.is_some_and(|uri| understood.iter().any(|namespace| namespace.has_uri(uri)))
    };
    let mut needed = requires.split_whitespace().peekable();
    let needs_something = needed.peek().is_some();
    (needs_something && needed.all(is_known)).then(|| Alternative::Choice {
        requires: requires.clone(),
    })
}

fn is_requires(attribute: &XmlAttribute) -> bool {
    attribute.name.is(&Namespace::NONE, REQUIRES)
}

fn keep_unknown(attributes: impl IntoIterator<Item = XmlAttribute>, unread: &mut Vec<Unread>, xml: &mut XmlReader<'_>) {
    let kept = attributes
        .into_iter()
        .map(|attribute| Unread::attribute(UnreadKind::Attribute, attribute, xml));
    unread.extend(kept);
}
