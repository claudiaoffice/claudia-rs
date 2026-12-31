//! The parts of an `OpenDocument` text, put together into one text: what stands in it, and after it the words of its notes.

use std::collections::VecDeque;
use std::sync::Arc;

use claudia_composes::ExchangeText;
use claudia_odf::{BesideTheContent, Blocks, BodyEnd, OdfKind, OpenError, Scripts, ShownWords, StyleRules, TextFile};
use claudia_office::{LossEffect, LossKind, LossReport, OfficeFileKind, ReadError};
use claudia_office_package::{ReadLimits, StopSignal, Unread};

use super::blocks::OdtText;
use super::changes::ChangesToTell;
use super::controls::Controls;
use super::meanings::{Meaning, meaning_of};
use super::pages::{NamedPages, has_special_sections, read_styles};
use crate::let_go::{LetGo, let_go};
use crate::text_draft::TextDraft;

/// A note whose words come after the text.
#[derive(Debug)]
pub(super) struct NoteToPlace {
    pub(super) body: Blocks,
    /// The sign that somebody gave it instead of a number.
    pub(super) own_sign: Option<String>,
    pub(super) words: ShownWords,
}

/// What the texts of a file share while they are read. Each header and footer has its own.
#[derive(Debug)]
pub(super) struct FileContext<'r, 'b> {
    pub(super) file: &'r TextFile<'b>,
    pub(super) rules: Arc<StyleRules>,
    pub(super) stop: StopSignal,
    pub(super) controls: Controls,
    pub(super) changes: ChangesToTell,
    /// The notes that the text refers to, in its order.
    pub(super) notes: VecDeque<NoteToPlace>,
    pub(super) pages: NamedPages,
    /// Whether a small program stands in the text.
    pub(super) has_macros: bool,
}

impl<'r, 'b> FileContext<'r, 'b> {
    pub(super) fn new(file: &'r TextFile<'b>, rules: Arc<StyleRules>, stop: StopSignal) -> Self {
        Self {
            file,
            rules,
            stop,
            controls: Controls::default(),
            changes: ChangesToTell::default(),
            notes: VecDeque::new(),
            pages: NamedPages::default(),
            has_macros: false,
        }
    }
}

/// Reads the file `bytes` into one text.
pub(super) fn read(bytes: &[u8], limits: ReadLimits) -> Result<(ExchangeText, LossReport), ReadError> {
    let stop = limits.stop.clone();
    let file = TextFile::open(bytes, limits).map_err(why_not)?;
    let styles = file.styles()?;
    let mut body = file.read_body_to_keep()?;
    let rules = Arc::new(body.style_rules(&styles.styles));
    let mut context = FileContext::new(&file, rules, stop.clone());
    let mut text = OdtText::of_file(body.shown_words(), &mut context);
    while let Some(block) = body.next_block()? {
        text.block(block)?;
    }
    let mut text = text.into_draft()?;
    // A note may refer to others, which stand in it, so this ends.
    while let Some(note) = context.notes.pop_front() {
        text.append(read_note(note, &mut context)?)?;
    }
    let changes = context.changes.tell_the_rest();
    text.lose_beside(LossKind::TrackedChange, LossEffect::Changed, changes);
    let has_macros = read_end(body.finish()?, &mut text) || context.has_macros;
    let page = read_styles(&file, styles, &context.pages, &stop, &mut text)?;
    read_beside(&file, has_macros, &mut text)?;
    let (text, report) = text.finish()?;
    Ok((text.on_page(page), report))
}

/// What stands around the text in its part. Says whether there are macros.
fn read_end(end: BodyEnd, text: &mut TextDraft) -> bool {
    let BodyEnd {
        version,
        scripts,
        fonts,
        automatic_styles,
        unread,
    } = end;
    let_go(LetGo::ForThePrograms, version);
    if automatic_styles.as_ref().is_some_and(has_special_sections) {
        text.lose_beside(LossKind::PageLayout, LossEffect::Changed, 1);
    }
    let_go(LetGo::AskedForTheLook, (fonts, automatic_styles));
    all_beside(&unread, text);
    let Scripts { scripts, unread } = scripts.unwrap_or_default();
    // What runs a macro when something happens to the file.
    let_go(LetGo::ReportedWithTheWhole, unread);
    !scripts.is_empty()
}

/// What stands beside the text in parts of its own.
fn read_beside(file: &TextFile<'_>, has_macros: bool, text: &mut TextDraft) -> Result<(), ReadError> {
    let BesideTheContent {
        macros,
        signatures,
        earlier_versions,
    } = file.beside_the_text()?;
    if has_macros || macros > 0 {
        text.lose_beside(LossKind::Macro, LossEffect::Gone, 1);
    }
    if signatures > 0 {
        text.lose_beside(LossKind::DigitalSignature, LossEffect::Gone, 1);
    }
    let earlier_versions = u32::try_from(earlier_versions).unwrap_or(u32::MAX);
    text.lose_beside(LossKind::EarlierVersion, LossEffect::Gone, earlier_versions);
    all_beside(&file.unread(), text);
    Ok(())
}

/// The words of `note` as plain paragraphs.
fn read_note(note: NoteToPlace, context: &mut FileContext<'_, '_>) -> Result<TextDraft, ReadError> {
    let NoteToPlace { body, own_sign, words } = note;
    let Blocks { items, unread } = body;
    let mut text = OdtText::of_note(words, own_sign, context);
    text.all_unread(unread)?;
    text.blocks(items)?;
    text.into_draft()
}

/// Reports what is unread around the text, which stands in no paragraph.
pub(super) fn all_beside(unread: &[Unread], text: &mut TextDraft) {
    for unread in unread {
        match meaning_of(unread) {
            Some(Meaning::Lost(kind, effect)) => text.lose_beside(kind, effect, 1),
            Some(Meaning::Harmless(why)) => let_go(why, unread),
            None => text.lose_beside(LossKind::SomethingUnknown, LossEffect::Gone, 1),
        }
    }
}

fn why_not(error: OpenError) -> ReadError {
    match error {
        OpenError::NotAnOdfFile => ReadError::NotThisFormat,
        OpenError::OtherKind(kind) => ReadError::OtherKind(kind_of(kind)),
        OpenError::Flat(kind) => ReadError::SingleXmlFile(kind_of(kind)),
        OpenError::Unreadable(error) => error.into(),
        // A reason that a later version of the library may add.
        _ => ReadError::Damaged,
    }
}

fn kind_of(kind: OdfKind) -> OfficeFileKind {
    match kind {
        OdfKind::Text => OfficeFileKind::Text,
        OdfKind::Spreadsheet => OfficeFileKind::Spreadsheet,
        OdfKind::Presentation => OfficeFileKind::Presentation,
        OdfKind::Drawing | OdfKind::Chart | OdfKind::Formula | OdfKind::Image | OdfKind::Database => {
            OfficeFileKind::Other
        }
    }
}
