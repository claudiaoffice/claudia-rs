//! Writing a new text.

use std::io::{Seek, Write};

use claudia_office_package::{Error, XmlChoice, XmlWriter};

use crate::content::{Block, Paragraph, ParagraphItem, Sign, SpaceCount, Spaces};
use crate::file::{CONTENT, OdfWriter, STYLES, VERSION};
use crate::namespaces::{OFFICE, STYLE, TEXT};
use crate::styles::{Style, StyleFamily, Styles};

const MEDIA_TYPE: &str = "application/vnd.oasis.opendocument.text";
/// The style of a paragraph for which nobody chose one, as `LibreOffice` names it.
const PLAIN: &str = "Standard";

/// Writes a new text with `blocks` to `target`, one after the other, and gives the target back. The same blocks give the same
/// bytes every time.
///
/// What a block has `unread` is not written: a new file only says what somebody meant to say. It has no part about itself,
/// so it names nobody and no time. Automatic styles are not written, so a block may name [`Paragraph::of_words`]' style alone.
///
/// # Errors
///
/// When the target cannot be written, or a file cannot hold a character of the text, such as a control character.
pub fn write_text_file<W: Write + Seek>(target: W, blocks: impl IntoIterator<Item = Block>) -> Result<W, Error> {
    let mut file = OdfWriter::new(target, MEDIA_TYPE)?;
    write_content(file.start_part(CONTENT, "text/xml")?, blocks)?;
    write_styles(file.start_part(STYLES, "text/xml")?)?;
    file.finish()
}

fn write_content(target: impl Write, blocks: impl IntoIterator<Item = Block>) -> Result<(), Error> {
    let mut xml = begin(target, "document-content", &[OFFICE, TEXT])?;
    xml.start(&OFFICE, "body")?;
    xml.start(&OFFICE, "text")?;
    for block in blocks {
        block.write(&mut xml)?;
    }
    xml.end()?;
    xml.end()?;
    xml.end()?;
    xml.finish()
}

fn write_styles(target: impl Write) -> Result<(), Error> {
    let plain = Style {
        name: Some(PLAIN.to_owned()),
        family: Some(StyleFamily::Paragraph),
        ..Style::default()
    };
    let styles = Styles {
        styles: vec![plain],
        ..Styles::default()
    };
    let mut xml = begin(target, "document-styles", &[OFFICE, STYLE])?;
    xml.element(&OFFICE, "styles", &styles)?;
    xml.end()?;
    xml.finish()
}

/// Starts a part with the root element `root`, which says the version of the format.
fn begin<'w>(
    target: impl Write + 'w,
    root: &str,
    namespaces: &[claudia_office_package::Namespace],
) -> Result<XmlWriter<'w>, Error> {
    let mut xml = XmlWriter::new(target, namespaces);
    xml.start(&OFFICE, root)?;
    xml.attribute(&OFFICE, "version", VERSION)?;
    Ok(xml)
}

impl Paragraph {
    /// A plain paragraph with these words, all of which count: several spaces side by side, and those at the start and at the
    /// end. A tab and the end of a line are written as `OpenDocument` has them. The other sign for the end of a line, U+000D,
    /// is no character of a text; it is for the caller to say what it means.
    #[must_use]
    pub fn of_words(words: &str) -> Self {
        Self {
            style: Some(PLAIN.to_owned()),
            items: items_of(words),
            ..Self::default()
        }
    }
}

fn items_of(words: &str) -> Vec<ParagraphItem> {
    let mut items = Vec::new();
    let mut plain = String::new();
    let mut rest = words.chars().peekable();
    while let Some(c) = rest.next() {
        let sign = match c {
            '\t' => ParagraphItem::Tab(Sign::default()),
            '\n' => ParagraphItem::LineBreak(Sign::default()),
            // A single space between two words is one. Any other would be dropped by who reads the file.
            ' ' if !plain.is_empty() && rest.peek().is_some_and(|next| !next.is_ascii_whitespace()) => {
                plain.push(c);
                continue;
            }
            ' ' => {
                let mut count = 1;
                while count < SpaceCount::MOST && rest.next_if_eq(&' ').is_some() {
                    count += 1;
                }
                ParagraphItem::Spaces(Spaces::of(count))
            }
            c => {
                plain.push(c);
                continue;
            }
        };
        if !plain.is_empty() {
            items.push(ParagraphItem::Text(std::mem::take(&mut plain)));
        }
        items.push(sign);
    }
    if !plain.is_empty() {
        items.push(ParagraphItem::Text(plain));
    }
    items
}

impl Spaces {
    fn of(count: u16) -> Self {
        Self {
            count: (count > 1).then(|| SpaceCount::of(count)),
            ..Self::default()
        }
    }
}
