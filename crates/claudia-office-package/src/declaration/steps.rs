//! What each kind of field does with an attribute, a child or characters: takes it, or passes it on to the next field.
//! Called by the macros only.

use super::{XmlChoice, XmlType, XmlValue};
use crate::{Error, Namespace, OpenElement, Unread, UnreadKind, XmlAttribute, XmlReader, XmlWriter};

/// The attribute `local` of `namespace`. A value it does not know, and the attribute a second time, become `Unread`.
pub fn take_attribute<T: XmlValue>(
    field: &mut Option<T>,
    (namespace, local): (&Namespace, &str),
    attribute: Option<XmlAttribute>,
    unread: &mut Vec<Unread>,
    xml: &mut XmlReader<'_>,
) -> Option<XmlAttribute> {
    let attribute = attribute?;
    if field.is_some() || !attribute.name.is(namespace, local) {
        return Some(attribute);
    }
    *field = T::from_xml(&attribute.value);
    if field.is_none() {
        unread.push(Unread::attribute(UnreadKind::Value, attribute, xml));
    }
    None
}

/// An attribute no field took.
pub fn take_unknown_attribute(attribute: Option<XmlAttribute>, unread: &mut Vec<Unread>, xml: &mut XmlReader<'_>) {
    unread.extend(attribute.map(|attribute| Unread::attribute(UnreadKind::Attribute, attribute, xml)));
}

/// The one child `local` of `namespace`. A second one is passed on.
pub fn take_child<T: XmlType>(
    field: &mut Option<T>,
    (namespace, local): (&Namespace, &str),
    element: Option<OpenElement>,
    xml: &mut XmlReader<'_>,
) -> Result<Option<OpenElement>, Error> {
    match element {
        Some(element) if field.is_none() && element.name.is(namespace, local) => {
            *field = Some(T::read(element, xml)?);
            Ok(None)
        }
        other => Ok(other),
    }
}

/// Every child `local` of `namespace`.
pub fn take_children<T: XmlType>(
    field: &mut Vec<T>,
    (namespace, local): (&Namespace, &str),
    element: Option<OpenElement>,
    xml: &mut XmlReader<'_>,
) -> Result<Option<OpenElement>, Error> {
    match element {
        Some(element) if element.name.is(namespace, local) => {
            field.push(T::read(element, xml)?);
            Ok(None)
        }
        other => Ok(other),
    }
}

/// Every child that no other field took, unknown ones too.
pub fn take_ordered<T: XmlChoice>(
    field: &mut Vec<T>,
    element: Option<OpenElement>,
    xml: &mut XmlReader<'_>,
) -> Result<Option<OpenElement>, Error> {
    if let Some(element) = element {
        field.push(T::read(element, xml)?);
    }
    Ok(None)
}

/// Characters among the items of a list. White space is passed on when the list has no characters; anything else is an
/// item, unknown if need be.
pub fn take_ordered_text<T: XmlChoice>(
    field: &mut Vec<T>,
    text: Option<String>,
    xml: &mut XmlReader<'_>,
) -> Option<String> {
    match T::from_text(text?) {
        Ok(item) => field.push(item),
        Err(blank) if crate::xml::is_blank(&blank) => return Some(blank),
        Err(unknown) => field.push(T::from_unread(Unread::text(UnreadKind::Text, unknown, xml))),
    }
    None
}

/// The characters of an element that has no others. What follows a first child is passed on.
pub fn take_text<T: XmlValue>(
    field: &mut Option<T>,
    text: Option<String>,
    unread: &mut Vec<Unread>,
    xml: &mut XmlReader<'_>,
) -> Option<String> {
    let text = text?;
    if field.is_some() {
        return Some(text);
    }
    *field = T::from_xml(&text);
    if field.is_none() {
        unread.push(Unread::text(UnreadKind::Value, text, xml));
    }
    None
}

/// The item of a list for an element that is none of its kinds.
pub fn read_unknown<T: XmlChoice>(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<T, Error> {
    xml.capture(element).map(T::from_unread)
}

pub fn write_attribute<T: XmlValue>(
    field: Option<&T>,
    (namespace, local): (&Namespace, &str),
    xml: &mut XmlWriter<'_>,
) -> Result<(), Error> {
    field.map_or(Ok(()), |value| xml.attribute(namespace, local, &value.to_xml()))
}

pub fn write_elements<'v, T: XmlType + 'v>(
    values: impl IntoIterator<Item = &'v T>,
    (namespace, local): (&Namespace, &str),
    xml: &mut XmlWriter<'_>,
) -> Result<(), Error> {
    values
        .into_iter()
        .try_for_each(|value| xml.element(namespace, local, value))
}

pub fn write_ordered<T: XmlChoice>(items: &[T], xml: &mut XmlWriter<'_>) -> Result<(), Error> {
    items.iter().try_for_each(|item| item.write(xml))
}

pub fn write_text<T: XmlValue>(field: Option<&T>, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
    field.map_or(Ok(()), |value| xml.text(&value.to_xml()))
}

/// What a value did not know, for a writer that puts it back.
pub fn write_unread(unread: &[Unread], xml: &mut XmlWriter<'_>) -> Result<(), Error> {
    xml.unread(unread)
}

/// As [`write_unread`], for an item of a list.
pub fn write_unread_item(unread: &Unread, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
    xml.unread_child(unread)
}
