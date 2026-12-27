//! Writing a new Word file.

use std::io::{Seek, Write};

use claudia_office_package::{Error, Streaming, XmlChoice, XmlWriter};
use claudia_ooxml::{OoxmlWriter, RelationshipType};

use crate::namespaces::W;
use crate::parts::{Body, Document};
use crate::run::{Break, Sign, Text};
use crate::{Block, Paragraph, ParagraphItem, Run, RunItem};

const MAIN_PART: &str = "word/document.xml";
const MAIN_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

/// Writes a new Word file with `blocks` to `target`, one after the other, and gives the target back. The same blocks give
/// the same bytes every time.
///
/// What a block has `unread` is not written: a new file only says what somebody meant to say. Word wants a paragraph after
/// a table that ends a text or a cell; that is for the caller.
///
/// # Errors
///
/// When the target cannot be written, or a file cannot hold a character of the text, such as a control character.
pub fn write_word_file<W: Write + Seek>(target: W, blocks: impl IntoIterator<Item = Block>) -> Result<W, Error> {
    let mut file = OoxmlWriter::new(target);
    write_document(file.start_part(MAIN_PART, MAIN_TYPE)?, blocks)?;
    file.relate("", RelationshipType::MAIN_PART, MAIN_PART);
    file.finish()
}

fn write_document(target: impl Write, blocks: impl IntoIterator<Item = Block>) -> Result<(), Error> {
    let mut xml = XmlWriter::new(target, &[W]);
    let document = Streaming::of(Document::default());
    let body = Streaming::of(Body::default());
    document.write_start(&W, "document", &mut xml)?;
    body.write_start(&W, "body", &mut xml)?;
    for block in blocks {
        block.write(&mut xml)?;
    }
    body.write_end(&mut xml)?;
    document.write_end(&mut xml)?;
    xml.finish()
}

impl Paragraph {
    /// A plain paragraph with these words. A tab, the end of a line and the two special hyphens are written as Word has
    /// them.
    #[must_use]
    pub fn of_words(words: &str) -> Self {
        let run = Run {
            items: items_of(words),
            ..Run::default()
        };
        let items = if run.items.is_empty() {
            Vec::new()
        } else {
            vec![ParagraphItem::Run(run)]
        };
        Self {
            items,
            ..Self::default()
        }
    }
}

fn items_of(words: &str) -> Vec<RunItem> {
    let mut items = Vec::new();
    let mut rest = words;
    while !rest.is_empty() {
        let end = rest.find(|c| sign_of(c).is_some()).unwrap_or(rest.len());
        let (plain, after) = rest.split_at(end);
        if !plain.is_empty() {
            items.push(RunItem::Text(Text::of_words(plain)));
        }
        let mut after = after.chars();
        items.extend(after.next().and_then(sign_of));
        rest = after.as_str();
    }
    items
}

/// The item for a character that is not written as one.
fn sign_of(character: char) -> Option<RunItem> {
    match character {
        '\t' => Some(RunItem::Tab(Sign::default())),
        '\n' => Some(RunItem::Break(Break::default())),
        '\u{2011}' => Some(RunItem::NoBreakHyphen(Sign::default())),
        '\u{AD}' => Some(RunItem::SoftHyphen(Sign::default())),
        _ => None,
    }
}

impl Text {
    /// These words, all of whose spaces count.
    #[must_use]
    pub fn of_words(words: &str) -> Self {
        let has_spaces_at_an_end = words.starts_with(' ') || words.ends_with(' ');
        Self {
            space: has_spaces_at_an_end.then(|| "preserve".to_owned()),
            value: Some(words.to_owned()),
            ..Self::default()
        }
    }
}
