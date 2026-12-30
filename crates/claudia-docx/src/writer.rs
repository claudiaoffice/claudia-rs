//! Writing a new Word file.

use std::io::{Seek, Write};

use claudia_office_package::{Error, Namespace, Streaming, XmlChoice, XmlWriter};
use claudia_ooxml::namespaces::R;
use claudia_ooxml::{OoxmlWriter, RelationshipType};

use crate::namespaces::W;
use crate::parts::{Body, Document, HeaderOrFooter};
use crate::properties::{HeaderReference, PageMargins, PageSize, RunProperties, SectionProperties};
use crate::run::{Break, FieldCharacter, FieldCharacterKind, Sign, Text};
use crate::{Block, Paragraph, ParagraphItem, Run, RunItem};

const MAIN_PART: &str = "word/document.xml";
const MAIN_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

const FOOTER_PART: &str = "word/footer1.xml";
const FOOTER_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml";

/// How the pages of a new file are. By default the file says nothing of them, and each program takes its own.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NewPages {
    /// How large they are.
    pub size: Option<PageSize>,
    /// Their margins.
    pub margins: Option<PageMargins>,
    /// What stands at the bottom of each; without anything they have no footer.
    pub footer: Vec<Block>,
}

/// Writes a new Word file with `blocks` to `target`, one after the other, on pages that are as `pages` says, and gives the target
/// back. The same blocks give the same bytes every time.
///
/// What a block has `unread` is not written: a new file only says what somebody meant to say. Word wants a paragraph after
/// a table that ends a text or a cell; that is for the caller.
///
/// # Errors
///
/// When the target cannot be written, or a file cannot hold a character of the text, such as a control character.
pub fn write_word_file<W: Write + Seek>(
    target: W,
    blocks: impl IntoIterator<Item = Block>,
    pages: NewPages,
) -> Result<W, Error> {
    let NewPages { size, margins, footer } = pages;
    let mut file = OoxmlWriter::new(target);
    let has_footer = !footer.is_empty();
    let footers = has_footer.then(|| HeaderReference {
        pages: Some("default".to_owned()),
        relationship: Some(file.relate(MAIN_PART, RelationshipType::office("footer"), FOOTER_PART)),
        ..HeaderReference::default()
    });
    let says_something = has_footer || size.is_some() || margins.is_some();
    let section = says_something.then(|| SectionProperties {
        footers: footers.into_iter().collect(),
        page: size,
        margins,
        ..SectionProperties::default()
    });
    write_document(file.start_part(MAIN_PART, MAIN_TYPE)?, blocks, section)?;
    if has_footer {
        write_footer(file.start_part(FOOTER_PART, FOOTER_TYPE)?, footer)?;
    }
    file.relate("", RelationshipType::MAIN_PART, MAIN_PART);
    file.finish()
}

fn write_document(
    target: impl Write,
    blocks: impl IntoIterator<Item = Block>,
    section: Option<SectionProperties>,
) -> Result<(), Error> {
    let names_a_footer = section.as_ref().is_some_and(|section| !section.footers.is_empty());
    let namespaces: &[Namespace] = if names_a_footer { &[W, R] } else { &[W] };
    let mut xml = XmlWriter::new(target, namespaces);
    let document = Streaming::of(Document::default());
    let body = Streaming::of(Body {
        section,
        ..Body::default()
    });
    document.write_start(&W, "document", &mut xml)?;
    body.write_start(&W, "body", &mut xml)?;
    for block in blocks {
        block.write(&mut xml)?;
    }
    body.write_end(&mut xml)?;
    document.write_end(&mut xml)?;
    xml.finish()
}

fn write_footer(target: impl Write, blocks: Vec<Block>) -> Result<(), Error> {
    let mut xml = XmlWriter::new(target, &[W]);
    let footer = Streaming::of(HeaderOrFooter::default());
    footer.write_start(&W, "ftr", &mut xml)?;
    for block in blocks {
        block.write(&mut xml)?;
    }
    footer.write_end(&mut xml)?;
    xml.finish()
}

/// A field with this code, such as `PAGE`, that reads `result` until a program works it out, all of it with the look `look`. It is
/// written in the longer of Word's two ways, as `LibreOffice` forgets the look of the shorter one.
#[must_use]
pub fn complex_field(code: &str, result: &str, look: &RunProperties) -> Vec<ParagraphItem> {
    let mark = |kind| {
        RunItem::FieldCharacter(FieldCharacter {
            kind: Some(kind),
            ..FieldCharacter::default()
        })
    };
    let code = Text::of_words(&format!(" {code} "));
    let items = [
        mark(FieldCharacterKind::Begin),
        RunItem::FieldCode(code),
        mark(FieldCharacterKind::Separate),
        RunItem::Text(Text::of_words(result)),
        mark(FieldCharacterKind::End),
    ];
    let run = |item| {
        ParagraphItem::Run(Run {
            properties: Some(Box::new(look.clone())),
            items: vec![item],
            ..Run::default()
        })
    };
    items.into_iter().map(run).collect()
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
