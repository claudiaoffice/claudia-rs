//! The words inside something this library does not know.

use claudia_office_package::{
    Error, OpenElement, PathStep, Unread, UnreadKind, XmlChild, XmlChoice, XmlName, XmlReader,
};

use super::block::Block;
use super::formula::formula_line;
use super::paragraph::ParagraphItem;
use crate::namespaces::{
    CONFIG, DC, FORM, LOEXT, MANIFEST, MATH, META, NAMESPACES, NUMBER, OFFICE, SCRIPT, STYLE, SVG, TABLE, TEXT,
};

/// Something with words, found inside something unknown.
#[derive(Debug, Clone, PartialEq)]
pub enum FoundInside {
    /// A paragraph, a table or something around some.
    Block(Block),
    /// Words, or something else that stands in the line of a paragraph.
    ParagraphItem(ParagraphItem),
}

/// Everything with words inside `unread`, in order: the outermost things this library knows, however deep they are, each
/// whole. It is empty when there are no words.
///
/// Characters of something unknown are words when it stands in the line of a paragraph, as `LibreOffice` has it too, or when
/// it is of a namespace that no office program is known to have. A formula is a line of words. What tracked changes took out, names,
/// dates, code, and how an index is made are no words. What was found may again have something `Unread`, whose words are
/// found in the same way.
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
            find(root, stands_in_line(&unread.position.path), &mut xml, &mut found)?;
        }
        UnreadKind::Text => found.push(words(unread.raw.clone())),
        UnreadKind::Part | UnreadKind::Attribute | UnreadKind::Value | UnreadKind::Relationship => {}
    }
    Ok(found)
}

fn words(text: String) -> FoundInside {
    FoundInside::ParagraphItem(ParagraphItem::Text(text))
}

/// Whether the last element of `path` stands in the line of a paragraph, within others that do.
fn stands_in_line(path: &[PathStep]) -> bool {
    let around = path.iter().rev().skip(1).map(|step| &step.name);
    let is_paragraph = |name: &&XmlName| name.is(&TEXT, "p") || name.is(&TEXT, "h");
    let has_a_line = |name: &&XmlName| {
        ["span", "a", "meta", "meta-field", "ruby-base"]
            .iter()
            .any(|local| name.is(&TEXT, local))
            || name.is(&LOEXT, "content-control")
    };
    around.skip_while(has_a_line).take(1).any(|name| is_paragraph(&name))
}

fn find(
    element: OpenElement,
    is_in_line: bool,
    xml: &mut XmlReader<'_>,
    found: &mut Vec<FoundInside>,
) -> Result<(), Error> {
    let name = &element.name;
    if has_no_words(name) {
        return xml.capture(element).map(drop);
    }
    if name.is(&MATH, "math") {
        let line = formula_line(&element, xml)?;
        if !line.is_empty() {
            found.push(words(line));
        }
        return Ok(());
    }
    // Some things, such as drawings, stand in a line as well as between paragraphs.
    let is_item = ParagraphItem::knows(name);
    if is_item && (is_in_line || !Block::knows(name)) {
        found.push(FoundInside::ParagraphItem(ParagraphItem::read(element, xml)?));
        return Ok(());
    }
    if Block::knows(name) {
        found.push(FoundInside::Block(Block::read(element, xml)?));
        return Ok(());
    }
    let has_words = is_in_line || !is_of_an_office_program(name);
    while let Some(child) = xml.next_child(&element)? {
        match child {
            XmlChild::Element(child) => find(child, is_in_line, xml, found)?,
            XmlChild::Text(text) if has_words && !text.trim().is_empty() => found.push(words(text)),
            // A blank counts only between words.
            XmlChild::Text(text) if is_in_line => found.push(words(text)),
            XmlChild::Text(_) => {}
        }
    }
    Ok(())
}

/// Whether nobody sees words in this element: it holds what was taken out, or something about the text.
fn has_no_words(name: &XmlName) -> bool {
    let local = name.local.as_str();
    let is_about_the_file = [&DC, &META, &SCRIPT, &NUMBER, &CONFIG, &STYLE, &FORM, &MANIFEST]
        .iter()
        .any(|namespace| name.is(namespace, local));
    let names: &[(_, &[&str])] = &[
        (
            &TEXT,
            &["tracked-changes", "changed-region", "deletion", "script", "number"],
        ),
        (&TABLE, &["tracked-changes", "content-validations", "title", "desc"]),
        (
            &OFFICE,
            &["binary-data", "change-info", "event-listeners", "forms", "scripts"],
        ),
        (&SVG, &["title", "desc"]),
        (&LOEXT, &["move-id"]),
    ];
    let is_named = names
        .iter()
        .any(|(namespace, locals)| name.is(namespace, local) && locals.contains(&local));
    // How an index is made, with the words of its title once more.
    is_about_the_file || is_named || (local.ends_with("-source") && name.is(&TEXT, local))
}

/// Whether the element is one of `OpenDocument` or one that `LibreOffice` or its forerunners added, whose words stand in
/// paragraphs.
fn is_of_an_office_program(name: &XmlName) -> bool {
    let added = [
        "http://openoffice.org/",
        "urn:openoffice:",
        "urn:org:documentfoundation:",
    ];
    NAMESPACES.iter().any(|namespace| name.is(namespace, &name.local))
        || added.iter().any(|start| name.namespace.starts_with(start))
}
