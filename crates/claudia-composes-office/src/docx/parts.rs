//! The parts of a Word file, put together into one text: what stands in it, and after it the words of its notes.

use std::collections::{BTreeMap, VecDeque};

use claudia_composes::ExchangeText;
use claudia_docx::{
    BodyEnd, BodyPart, Comments, CommentsItem, HeaderOrFooter, Note, Notes, NotesItem, OpenError, PartToRead, Settings,
    ShownWords, StyleRules, WordFile, WordPart,
};
use claudia_office::{LossEffect, LossKind, LossReport, ReadError};
use claudia_office_package::{ReadLimits, Unread};

use super::blocks::WordText;
use super::meanings::{Meaning, meaning_of};
use super::pages::{self, SectionPages};
use crate::last_change::LastChange;
use crate::let_go::{LetGo, let_go};
use crate::pages_of_text::InMargin;
use crate::text_draft::TextDraft;

/// By what the text refers to a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum NoteKey {
    Footnote(i64),
    Endnote(i64),
}

/// A note, and what finds the words in it.
type NoteToPlace = (Note, ShownWords);

/// What all texts of a file share while they are read.
#[derive(Debug, Default)]
pub(super) struct FileContext {
    pub(super) rules: StyleRules,
    /// The notes that somebody wrote and that no place of the text referred to so far.
    pub(super) notes: BTreeMap<NoteKey, NoteToPlace>,
    /// Those that the text refers to, in its order.
    pub(super) referred_to: VecDeque<NoteToPlace>,
    pub(super) last_change: LastChange,
    pub(super) pages: SectionPages,
}

/// Reads the file `bytes` into one text.
pub(super) fn read(bytes: &[u8], limits: ReadLimits) -> Result<(ExchangeText, LossReport), ReadError> {
    let file = WordFile::open(bytes, limits).map_err(why_not)?;
    let styles = file.styles()?;
    let settings = read_settings(&file)?;
    let mut context = FileContext {
        rules: styles.rules(),
        pages: SectionPages::new(&settings),
        ..FileContext::default()
    };
    // Whether a paragraph or a word has one of them is asked there.
    let_go(LetGo::AskedForTheLook, styles);
    let mut text = TextDraft::default();
    let mut bodies = Vec::new();
    let mut in_margins = BTreeMap::new();
    for part in file.parts() {
        match part {
            WordPart::Body(body) => bodies.push(body),
            WordPart::Footnotes(part) | WordPart::Endnotes(part) => read_notes(&part, &mut context, &mut text)?,
            WordPart::Comments(part) => {
                let count = count_comments(&part, &mut text)?;
                text.lose_beside(LossKind::Comment, LossEffect::Gone, count);
            }
            WordPart::Header(part) | WordPart::Footer(part) => {
                let shown = in_margin(&part, &context.rules)?;
                if shown == InMargin::Something {
                    text.lose_beside(LossKind::HeaderOrFooter, LossEffect::Gone, 1);
                }
                in_margins.insert(part.name().to_owned(), shown);
            }
            WordPart::Macros => text.lose_beside(LossKind::Macro, LossEffect::Gone, 1),
        }
    }
    // The text comes last, as it has to know which notes there are.
    let text_part = bodies.first().map_or_default(BodyPart::name);
    for body in &bodies {
        text.append(read_body(body, &mut context)?)?;
    }
    // A note may refer to others. Each is referred to once only, so this ends.
    while let Some((note, words)) = context.referred_to.pop_front() {
        text.append(read_note(note, words, &mut context)?)?;
    }
    // Those nothing refers to any more: a tracked change took the place out, or nobody could find them in Word either.
    let_go(LetGo::NobodySeesIt, context.notes);
    let page = context.pages.finish(&file, text_part, settings, &in_margins, &mut text);
    all_beside(&file.unread(), &mut text);
    let (text, report) = text.finish()?;
    Ok((text.on_page(page), report))
}

/// The settings of the file. Broken ones say nothing of the pages: the text can be read without them.
fn read_settings(file: &WordFile<'_>) -> Result<Settings, ReadError> {
    match file.settings().map_err(ReadError::from) {
        Err(ReadError::Damaged) => Ok(Settings::default()),
        settings => settings,
    }
}

/// Reports what is unread around the parts of the file, which stands in no paragraph.
fn lose_beside(unread: &Unread, text: &mut TextDraft) {
    match meaning_of(unread) {
        Some(Meaning::Lost(kind, effect)) => text.lose_beside(kind, effect, 1),
        Some(Meaning::Harmless(why)) => let_go(why, unread),
        None => text.lose_beside(LossKind::SomethingUnknown, LossEffect::Gone, 1),
    }
}

fn all_beside(unread: &[Unread], text: &mut TextDraft) {
    for unread in unread {
        lose_beside(unread, text);
    }
}

fn read_body(part: &BodyPart<'_>, context: &mut FileContext) -> Result<TextDraft, ReadError> {
    let mut body = part.read()?;
    let mut text = WordText::of_file(body.shown_words(), context);
    while let Some(block) = body.next_block()? {
        text.block(block)?;
    }
    text.end_open_fields();
    let BodyEnd {
        bodies,
        sections,
        unread,
    } = body.finish()?;
    // Of several, the paragraphs of all have come in.
    let_go(LetGo::ItsWordsAreInTheText, bodies);
    for section in sections {
        text.section(section)?;
    }
    text.all_unread(unread)?;
    text.into_draft()
}

/// Keeps the notes that somebody wrote until the text refers to them.
fn read_notes(part: &PartToRead<'_, Notes>, context: &mut FileContext, text: &mut TextDraft) -> Result<(), ReadError> {
    let mut notes = part.read_to_keep()?;
    while let Some(item) = notes.next_item()? {
        let words = notes.shown_words();
        let (key, note) = match item {
            NotesItem::Footnote(note) => (note.id.map(NoteKey::Footnote), note),
            NotesItem::Endnote(note) => (note.id.map(NoteKey::Endnote), note),
            NotesItem::Unread(unread) => {
                lose_beside(&unread, text);
                continue;
            }
        };
        match key {
            Some(key) if note.is_written() => {
                context.notes.entry(key).or_insert((note, words));
            }
            // The line above the notes, or a note no place can refer to.
            key => let_go(LetGo::NobodySeesIt, (key, note)),
        }
    }
    let Notes { space, unread } = notes.finish()?;
    let_go(LetGo::ItsWordsAreInTheText, space);
    all_beside(&unread, text);
    Ok(())
}

/// The words of `note` as plain paragraphs.
fn read_note(note: Note, words: ShownWords, context: &mut FileContext) -> Result<TextDraft, ReadError> {
    let Note {
        id,
        kind,
        items,
        unread,
    } = note;
    let_go(LetGo::ReportedWithTheWhole, (id, kind));
    let mut text = WordText::of_note(words, context);
    text.blocks(items)?;
    text.all_unread(unread)?;
    text.into_draft()
}

fn count_comments(part: &PartToRead<'_, Comments>, text: &mut TextDraft) -> Result<u32, ReadError> {
    let mut count = 0_u32;
    let mut comments = part.read()?;
    while let Some(item) = comments.next_item()? {
        match item {
            CommentsItem::Comment(comment) => {
                count = count.saturating_add(1);
                let_go(LetGo::ReportedWithTheWhole, comment);
            }
            CommentsItem::Unread(unread) => lose_beside(&unread, text),
        }
    }
    let Comments { space, unread } = comments.finish()?;
    let_go(LetGo::ReportedWithTheWhole, space);
    all_beside(&unread, text);
    Ok(count)
}

/// What a person sees in a header or footer, in a file whose styles say `rules`. Word writes empty ones too, which are no loss.
fn in_margin(part: &PartToRead<'_, HeaderOrFooter>, rules: &StyleRules) -> Result<InMargin, ReadError> {
    let mut margin = part.read()?;
    // Which words look special does not matter, so it needs no styles.
    let mut context = FileContext::default();
    let mut text = WordText::new(margin.shown_words(), &mut context);
    let mut looks_as_claudias = true;
    while let Some(block) = margin.next_item()? {
        // claudia's has one paragraph, so with a second this is false for good.
        looks_as_claudias &= text.draft.here() == 0 && pages::looks_as_claudias(&block, rules);
        text.block(block)?;
    }
    let draft = text.into_draft()?;
    // What is unknown in it is gone with it.
    let_go(LetGo::ReportedWithTheWhole, margin.finish()?);
    Ok(draft.in_margin(looks_as_claudias))
}

fn why_not(error: OpenError) -> ReadError {
    match error {
        OpenError::NotAWordFile => ReadError::NotThisFormat,
        OpenError::Unreadable(error) => error.into(),
        // A reason that a later version of the library may add.
        _ => ReadError::Damaged,
    }
}
