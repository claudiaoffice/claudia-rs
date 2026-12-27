//! Types whose reader, writer and [`Unread`] come from one declaration.
//!
//! The macros [`xml_type!`](crate::xml_type), [`xml_choice!`](crate::xml_choice) and
//! [`xml_value!`](crate::xml_value) only list the fields, one step for each; what a step does is in `steps`.

mod macros;
#[doc(hidden)]
pub mod steps;
mod streaming;
mod value;

pub use streaming::Streaming;
pub use value::XmlValue;

use crate::{
    Error, Namespace, OpenElement, Unread, UnreadKind, XmlAttribute, XmlChild, XmlName, XmlReader, XmlWriter,
    xml::is_blank,
};

/// The attributes and children of an element as a value, declared with [`xml_type!`](crate::xml_type). The element's
/// name is not part of it, as elements of different names often hold the same.
pub trait XmlType: Sized {
    /// Reads `element`, just handed out by `xml`, to its end.
    ///
    /// # Errors
    ///
    /// When the XML is damaged or a limit is reached. What the type does not know is no error: the value holds it as
    /// [`Unread`].
    fn read(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Self, Error>;

    /// Writes the attributes and children into the element just started. What the value holds as [`Unread`] is left out.
    ///
    /// # Errors
    ///
    /// When the target cannot be written, or XML cannot hold a character of the value.
    fn write_content(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error>;
}

/// One of the children of different kinds in a list that keeps their order, declared with
/// [`xml_choice!`](crate::xml_choice).
pub trait XmlChoice: Sized {
    /// Whether an element of this name is one of the kinds.
    fn knows(name: &XmlName) -> bool;

    /// Reads `element`, just handed out by `xml`: as the kind its name says, or as [`Unread`].
    ///
    /// # Errors
    ///
    /// When the XML is damaged or a limit is reached.
    fn read(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Self, Error>;

    /// The characters `text` as an item of the list, or `text` again when the list has none.
    ///
    /// # Errors
    ///
    /// `text`, when the list has no characters.
    fn from_text(text: String) -> Result<Self, String>;

    /// What the list does not know, as an item of it.
    fn from_unread(unread: Unread) -> Self;

    /// Writes the item. A streamed one is only begun: its own items come next, then [`XmlChoice::write_end`].
    ///
    /// # Errors
    ///
    /// When the target cannot be written, or XML cannot hold a character of the item.
    fn write(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error>;

    /// Ends a streamed item after its own items. Does nothing for others, which are written whole.
    ///
    /// # Errors
    ///
    /// As [`XmlChoice::write`].
    fn write_end(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error>;

    /// Reads all of the item from `from` and writes it to `to`.
    #[doc(hidden)]
    fn copy(self, from: &mut XmlReader<'_>, to: &mut XmlWriter<'_>) -> Result<(), Error>;
}

/// A type with children that repeat without end, declared with [`xml_type!`](crate::xml_type) and `streams`. It is read
/// with [`Streaming`].
pub trait StreamedXmlType: XmlFields {
    /// What is handed out one after the other.
    type Item: XmlChoice;
}

/// The fields of a declared type, one after the other. Only the macros implement it.
#[doc(hidden)]
pub trait XmlFields: Default {
    /// Whether a type that streams has children that come before its items.
    const HAS_CHILDREN_BEFORE_ITEMS: bool;

    fn take_attribute(&mut self, attribute: XmlAttribute, xml: &mut XmlReader<'_>);
    fn take_element(&mut self, element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Option<OpenElement>, Error>;
    fn take_element_after_items(
        &mut self,
        element: OpenElement,
        xml: &mut XmlReader<'_>,
    ) -> Result<Option<OpenElement>, Error>;
    fn take_text(&mut self, text: String, xml: &mut XmlReader<'_>) -> Option<String>;
    fn unread(&mut self) -> &mut Vec<Unread>;
    fn write_before_items(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error>;
    fn write_after_items(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error>;
}

/// Reads `element` to its end into the fields of a new value.
#[doc(hidden)]
pub fn read_fields<T: XmlFields>(mut element: OpenElement, xml: &mut XmlReader<'_>) -> Result<T, Error> {
    let mut value = T::default();
    for attribute in std::mem::take(&mut element.attributes) {
        value.take_attribute(attribute, xml);
    }
    while let Some(child) = xml.next_child(&element)? {
        match child {
            XmlChild::Element(child) => {
                if let Some(unknown) = value.take_element(child, xml)? {
                    let unread = xml.capture(unknown)?;
                    value.unread().push(unread);
                }
            }
            XmlChild::Text(text) => {
                if let Some(unknown) = value.take_text(text, xml).filter(|text| !is_blank(text)) {
                    value.unread().push(Unread::text(UnreadKind::Text, unknown, xml));
                }
            }
        }
    }
    Ok(value)
}

impl<T: XmlType> XmlType for Box<T> {
    fn read(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Self, Error> {
        T::read(element, xml).map(Self::new)
    }

    fn write_content(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
        T::write_content(self, xml)
    }
}

impl XmlReader<'_> {
    /// Reads the whole part: its root element `local` of `namespace`, and that nothing follows it.
    ///
    /// # Errors
    ///
    /// When the root element is another one, the XML is damaged or a limit is reached.
    pub fn read_root<T: XmlType>(mut self, namespace: &Namespace, local: &str) -> Result<T, Error> {
        let root = self.root_named(namespace, local)?;
        let value = T::read(root, &mut self)?;
        self.finish()?;
        Ok(value)
    }

    /// Begins to read the root element `local` of `namespace`, whose items are then handed out one after the other.
    /// After the last, [`XmlReader::finish`] says whether the part is whole.
    ///
    /// # Errors
    ///
    /// When the root element is another one, the XML is damaged or a limit is reached.
    pub fn stream_root<T: StreamedXmlType>(
        &mut self,
        namespace: &Namespace,
        local: &str,
    ) -> Result<Streaming<T>, Error> {
        let root = self.root_named(namespace, local)?;
        Ok(Streaming::begin(root, self))
    }
}
