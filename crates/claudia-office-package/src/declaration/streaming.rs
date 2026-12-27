//! An element whose items are handed out one after the other.

use super::{StreamedXmlType, XmlChoice};
use crate::{Error, Namespace, OpenElement, Unread, UnreadKind, XmlChild, XmlReader, XmlWriter, xml::is_blank};

/// A value of a type that `streams`, while its items are read or written one after the other. Only the item at hand
/// is in memory.
///
/// Reading: ask [`Streaming::next`] until there is none, then take the value with [`Streaming::finish`]. An item that
/// streams itself has to be read to its end first; whoever forgets it gets an error.
///
/// Writing: put the value into an item of [`XmlChoice`] with [`Streaming::of`], or use [`Streaming::write_start`] and
/// [`Streaming::write_end`] for a root element.
#[derive(Debug, Clone, PartialEq)]
pub struct Streaming<T> {
    value: T,
    /// The element while it is read; `None` once it was read to its end, and for a value to be written.
    element: Option<OpenElement>,
    has_items: bool,
}

impl<T: StreamedXmlType> Streaming<T> {
    /// A value to be written.
    pub fn of(value: T) -> Self {
        Self {
            value,
            element: None,
            has_items: false,
        }
    }

    /// Begins to read `element`, just handed out by `xml`.
    pub fn begin(mut element: OpenElement, xml: &mut XmlReader<'_>) -> Self {
        let mut value = T::default();
        for attribute in std::mem::take(&mut element.attributes) {
            value.take_attribute(attribute, xml);
        }
        Self {
            value,
            element: Some(element),
            has_items: false,
        }
    }

    /// The next item, or `None` after the last. An unknown child is an item too, in its place. Only one that comes
    /// before the first item is in the `unread` of the value, if the type declares children that come before the items.
    ///
    /// # Errors
    ///
    /// When the XML is damaged, a limit is reached, or the item before streams itself and was not read to its end.
    pub fn next(&mut self, xml: &mut XmlReader<'_>) -> Result<Option<T::Item>, Error> {
        let Some(element) = &self.element else {
            return Ok(None);
        };
        xml.begin_item();
        while let Some(child) = xml.next_child(element)? {
            let item = match child {
                XmlChild::Element(child) => {
                    // Whoever took an item relies on the value so far, so what comes before the items ends there.
                    let unknown = if self.has_items {
                        Some(child)
                    } else {
                        self.value.take_element(child, xml)?
                    };
                    let Some(unknown) = unknown else { continue };
                    let Some(unknown) = self.value.take_element_after_items(unknown, xml)? else {
                        continue;
                    };
                    if self.may_come_before_items() && !T::Item::knows(&unknown.name) {
                        let unread = xml.capture(unknown)?;
                        self.value.unread().push(unread);
                        continue;
                    }
                    T::Item::read(unknown, xml)?
                }
                XmlChild::Text(text) => match T::Item::from_text(text) {
                    Ok(item) => item,
                    Err(blank) if is_blank(&blank) => continue,
                    Err(unknown) => {
                        let unread = Unread::text(UnreadKind::Text, unknown, xml);
                        if self.may_come_before_items() {
                            self.value.unread().push(unread);
                            continue;
                        }
                        T::Item::from_unread(unread)
                    }
                },
            };
            self.has_items = true;
            return Ok(Some(item));
        }
        self.element = None;
        Ok(None)
    }

    /// Whether something unknown still belongs to what comes before the items, as more that is known may follow it.
    fn may_come_before_items(&self) -> bool {
        T::HAS_CHILDREN_BEFORE_ITEMS && !self.has_items
    }

    /// The value as read so far: its attributes and, once an item was handed out, what stands before the items.
    #[must_use]
    pub fn so_far(&self) -> &T {
        &self.value
    }

    /// The whole value, after the last item.
    ///
    /// # Errors
    ///
    /// When there are items nobody asked for, the XML is damaged or a limit is reached.
    pub fn finish(mut self, xml: &mut XmlReader<'_>) -> Result<T, Error> {
        match self.next(xml)? {
            None => Ok(self.value),
            Some(_) => Err(Error::OutOfOrder("there are more items")),
        }
    }

    /// Starts the element `local` of `namespace` with everything that stands before its items.
    ///
    /// # Errors
    ///
    /// When the target cannot be written, or XML cannot hold a character of the value.
    pub fn write_start(&self, namespace: &Namespace, local: &str, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
        xml.start(namespace, local)?;
        self.value.write_before_items(xml)
    }

    /// Writes what stands after the items, and ends the element.
    ///
    /// # Errors
    ///
    /// When the target cannot be written, or XML cannot hold a character of the value.
    pub fn write_end(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
        self.value.write_after_items(xml)?;
        xml.end()
    }

    /// Reads the whole element from `from` and writes it to `to` as `local` of `namespace`, holding one item at a time.
    #[doc(hidden)]
    pub fn copy(
        mut self,
        namespace: &Namespace,
        local: &str,
        from: &mut XmlReader<'_>,
        to: &mut XmlWriter<'_>,
    ) -> Result<(), Error> {
        let mut item = self.next(from)?;
        self.write_start(namespace, local, to)?;
        while let Some(current) = item {
            current.copy(from, to)?;
            item = self.next(from)?;
        }
        self.write_end(to)
    }
}
