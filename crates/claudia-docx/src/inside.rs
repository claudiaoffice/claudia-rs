//! The words inside something this library does not know.

use claudia_office_package::{
    Error, OpenElement, Unread, UnreadKind, XmlChild, XmlChoice, XmlName, XmlReader, XmlType,
};
use claudia_ooxml::namespaces::{A, M, MC, V};
use claudia_ooxml::read_alternatives;

use crate::formula::find_in_formula;
use crate::namespaces::{UNDERSTOOD, W};
use crate::{Block, Blocks, ParagraphItem, RunItem};

/// Something with words, found inside something unknown.
#[derive(Debug, Clone, PartialEq)]
pub enum FoundInside {
    /// A paragraph, a table or something around some.
    Block(Block),
    /// A run, or something else that stands in the lines of a paragraph.
    ParagraphItem(ParagraphItem),
    /// Something that stands in a run.
    RunItem(RunItem),
    /// The text in a box.
    TextBox(Blocks),
    /// Words that are none of Word's own: in a formula, in a drawing, in letters drawn as a picture.
    Words(String),
    /// The end of a paragraph of such words.
    EndOfParagraph,
}

/// Everything with words inside `unread`, in order: the outermost things this library knows, however deep they are, each
/// whole. It is empty when there are no words.
///
/// A formula is a line of words, with `/`, `^`, `_`, `√` and brackets for what its structure says.
///
/// Of alternate content exactly one form is taken, as everywhere. What a tracked change took out and the code of fields are
/// no words. What was found may again have something `Unread`, whose words are found in the same way.
///
/// # Errors
///
/// When `unread` cannot be read once more, which would be a mistake of this library.
pub fn inside(unread: &Unread) -> Result<Vec<FoundInside>, Error> {
    let mut found = Vec::new();
    match unread.kind {
        UnreadKind::Element => {
            let mut xml = XmlReader::inside(unread)?;
            let root = xml.root()?;
            find(root, &mut xml, &mut found)?;
        }
        UnreadKind::Text => found.push(FoundInside::Words(unread.raw.clone())),
        UnreadKind::Part | UnreadKind::Attribute | UnreadKind::Value | UnreadKind::Relationship => {}
    }
    Ok(found)
}

/// The names of `unread` and of the elements in it, from the outside in, as far as this library does not know them: the
/// words of a text box are for [`inside`]. Of alternate content one form is taken, as there. It says what a drawing shows.
///
/// # Errors
///
/// As [`inside`].
pub fn names_inside(unread: &Unread) -> Result<Vec<XmlName>, Error> {
    let mut names = Vec::new();
    if unread.kind == UnreadKind::Element {
        let mut xml = XmlReader::inside(unread)?;
        let root = xml.root()?;
        collect_names(root, &mut xml, &mut names)?;
    }
    Ok(names)
}

fn collect_names(element: OpenElement, xml: &mut XmlReader<'_>, names: &mut Vec<XmlName>) -> Result<(), Error> {
    if element.name.is(&MC, "AlternateContent") {
        let content = read_alternatives(element, xml, UNDERSTOOD, |child, xml| match child {
            XmlChild::Element(child) => collect_names(child, xml, names).map(Some),
            XmlChild::Text(_) => Ok(None),
        })?;
        for unread in &content.unread {
            names.extend(names_inside(unread)?);
        }
        return Ok(());
    }
    names.push(element.name.clone());
    if element.name.is(&W, &element.name.local) {
        return xml.capture(element).map(drop);
    }
    while let Some(child) = xml.next_child(&element)? {
        if let XmlChild::Element(child) = child {
            collect_names(child, xml, names)?;
        }
    }
    Ok(())
}

pub(crate) fn find(element: OpenElement, xml: &mut XmlReader<'_>, found: &mut Vec<FoundInside>) -> Result<(), Error> {
    let name = &element.name;
    if name.is(&MC, "AlternateContent") {
        return find_in_alternatives(element, xml, found);
    }
    if has_no_shown_words(name) {
        return xml.capture(element).map(drop);
    }
    if name.is(&W, "txbxContent") {
        found.push(FoundInside::TextBox(Blocks::read(element, xml)?));
    } else if ParagraphItem::knows(name) && !Block::knows(name) {
        found.push(FoundInside::ParagraphItem(ParagraphItem::read(element, xml)?));
    } else if RunItem::knows(name) {
        found.push(FoundInside::RunItem(RunItem::read(element, xml)?));
    } else if name.is(&W, "p") || name.is(&W, "tbl") || name.is(&W, "altChunk") {
        found.push(FoundInside::Block(Block::read(element, xml)?));
    } else {
        return find_among_children(element, xml, found);
    }
    Ok(())
}

/// Finds what is among the children of something unknown, which may stand around blocks, runs or anything else.
fn find_among_children(
    element: OpenElement,
    xml: &mut XmlReader<'_>,
    found: &mut Vec<FoundInside>,
) -> Result<(), Error> {
    let Some(element) = &find_in_formula(element, xml, found)? else {
        return Ok(());
    };
    let has_words = element.name.is(&M, "t") || element.name.is(&A, "t");
    if element.name.is(&V, "textpath") {
        // Letters drawn as a picture have their words in an attribute.
        let words = element
            .attributes
            .iter()
            .find(|attribute| attribute.name.local == "string");
        found.extend(words.map(|words| FoundInside::Words(words.value.clone())));
    }
    while let Some(child) = xml.next_child(element)? {
        match child {
            XmlChild::Element(child) => find(child, xml, found)?,
            XmlChild::Text(text) if has_words => found.push(FoundInside::Words(text)),
            XmlChild::Text(_) => {}
        }
    }
    if element.name.is(&A, "br") {
        found.push(FoundInside::Words("\n".to_owned()));
    } else if element.name.is(&A, "p") {
        found.push(FoundInside::EndOfParagraph);
    }
    Ok(())
}

fn find_in_alternatives(
    element: OpenElement,
    xml: &mut XmlReader<'_>,
    found: &mut Vec<FoundInside>,
) -> Result<(), Error> {
    let content = read_alternatives(element, xml, UNDERSTOOD, |child, xml| match child {
        XmlChild::Element(child) => find(child, xml, found).map(Some),
        XmlChild::Text(_) => Ok(None),
    })?;
    // A choice nobody understands and nothing stands in for: its words are still words.
    for unread in content
        .unread
        .iter()
        .filter(|unread| unread.kind == UnreadKind::Element)
    {
        found.extend(inside(unread)?);
    }
    Ok(())
}

/// Whether nobody sees words in this element of Word's: a tracked change took them out, or it holds properties, such as the
/// tab stops of a paragraph, which have the name of a tab.
fn has_no_shown_words(name: &XmlName) -> bool {
    let local = name.local.as_str();
    let holds_properties = local.ends_with("Pr") || local.ends_with("PrChange");
    (holds_properties || matches!(local, "del" | "moveFrom" | "tabs")) && name.is(&W, local)
}
