//! Paragraphs, lists and sections.

use claudia_odf::{
    Annotation, Block, Blocks, IndexContent, List, ListItem, ListPart, NumberedParagraph, Paragraph, Section,
    SectionSource, Shown, ShownWords, Sign,
};
use claudia_office::{LossEffect, LossKind, ReadError};

use super::parts::FileContext;
use crate::let_go::{LetGo, let_go};
use crate::open_fields::OpenFields;
use crate::text_draft::TextDraft;
use crate::words_look::WordsLook;

/// A text of its own while it is read: that of the file, of a note, of a box or of a header.
///
/// Everything that belongs to the text is gone through in its order, also what a tracked change took out: a deletion that began
/// in it would else never end. Words go into the draft through [`OdtText::show`] alone, and losses through [`OdtText::lose`], which
/// both leave out what was taken out.
pub(super) struct OdtText<'c, 'r, 'b> {
    pub(super) context: &'c mut FileContext<'r, 'b>,
    pub(super) draft: TextDraft,
    pub(super) words: ShownWords,
    pub(super) fields: OpenFields,
    /// How many fields are open around the index or the like at hand, itself among them. No mark in it ends one of these.
    pub(super) fields_around: usize,
    /// How many links are open around the words at hand.
    pub(super) links: usize,
    /// Whether nothing of the running text came yet. Its first paragraph may name the kind of page it stands on anyway.
    pub(super) is_at_start: bool,
    /// Whether it is a note.
    is_note: bool,
    /// The sign that a note has instead of a number, until its first paragraph has it.
    own_sign: Option<String>,
    /// Whether the next words follow the number of the note they are in, which does not come in, nor the blanks after it.
    follows_own_number: bool,
    around: Around,
    /// How the words at hand look.
    pub(super) look: WordsLook,
}

/// What is around the paragraph at hand.
#[derive(Debug, Clone, Copy, Default)]
struct Around {
    is_list: bool,
    /// Whether nobody saw the section, the row or the cell.
    is_hidden: bool,
}

impl<'c, 'r, 'b> OdtText<'c, 'r, 'b> {
    pub(super) fn new(words: ShownWords, context: &'c mut FileContext<'r, 'b>) -> Self {
        Self {
            context,
            draft: TextDraft::default(),
            words,
            fields: OpenFields::default(),
            fields_around: 0,
            links: 0,
            is_at_start: false,
            is_note: false,
            own_sign: None,
            follows_own_number: false,
            around: Around::default(),
            look: WordsLook::default(),
        }
    }

    /// The running text of the file.
    pub(super) fn of_file(words: ShownWords, context: &'c mut FileContext<'r, 'b>) -> Self {
        Self {
            is_at_start: true,
            ..Self::new(words, context)
        }
    }

    /// The text of a footnote or an endnote, with the sign that it has instead of a number.
    pub(super) fn of_note(words: ShownWords, own_sign: Option<String>, context: &'c mut FileContext<'r, 'b>) -> Self {
        Self {
            is_note: true,
            follows_own_number: own_sign.is_none(),
            own_sign,
            ..Self::new(words, context)
        }
    }

    /// What was read, once the text is at its end.
    pub(super) fn into_draft(mut self) -> Result<TextDraft, ReadError> {
        self.end_open_fields();
        self.draft.end_open_paragraph()?;
        Ok(self.draft)
    }

    /// Reads a text of its own that stands within this one.
    pub(super) fn text_within(&mut self, blocks: Vec<Block>) -> Result<TextDraft, ReadError> {
        let is_hidden = self.around.is_hidden || self.look.is_hidden;
        let mut text = OdtText::new(self.words.for_text_within(), self.context);
        text.around.is_hidden = is_hidden;
        text.blocks(blocks)?;
        text.into_draft()
    }

    /// Adds what a person sees of words; the one way for words into the text.
    pub(super) fn show(&mut self, shown: Shown<'_>) {
        match shown {
            Shown::Words(words) => {
                let words = if self.follows_own_number {
                    words.trim_start()
                } else {
                    &words
                };
                self.follows_own_number &= words.is_empty();
                let look = WordsLook {
                    is_hidden: self.around.is_hidden || self.look.is_hidden,
                    ..self.look.clone()
                };
                look.say(words, &mut self.draft, &mut self.fields);
            }
            Shown::TakenOut(words) => let_go(LetGo::TakenOutByAChange, words),
            Shown::FieldCode(code) => self.fields.add_code(&code),
            // A value that a field works with, such as that of a variable.
            Shown::Hidden(words) => let_go(LetGo::NobodySeesIt, words),
            Shown::NoWords => {}
        }
    }

    /// Adds words that are no item of the file, at the place at hand.
    pub(super) fn show_other_words(&mut self, words: &str) {
        let shown = self.words.of_other_words(words);
        self.show(shown);
    }

    /// Adds the sign that somebody gave a note in place of a number. Which font it has is not said here.
    pub(super) fn show_own_sign(&mut self, sign: &str) {
        let look = WordsLook {
            may_have_another_font: true,
            ..WordsLook::default()
        };
        let around = std::mem::replace(&mut self.look, look);
        self.show_other_words(sign);
        self.look = around;
    }

    /// Something was lost in the paragraph at hand, unless a tracked change took it out.
    pub(super) fn lose(&mut self, kind: LossKind, effect: LossEffect) {
        if !self.words.is_taken_out() {
            self.draft.lose(kind, effect);
        }
    }

    /// Reads something that nobody saw if `is_hidden`.
    pub(super) fn hidden_if<T>(
        &mut self,
        is_hidden: bool,
        read: impl FnOnce(&mut Self) -> Result<T, ReadError>,
    ) -> Result<T, ReadError> {
        let around = self.around;
        self.around.is_hidden |= is_hidden;
        let read = read(self);
        self.around = around;
        read
    }

    pub(super) fn blocks(&mut self, blocks: Vec<Block>) -> Result<(), ReadError> {
        blocks.into_iter().try_for_each(|block| self.block(block))
    }

    pub(super) fn block(&mut self, block: Block) -> Result<(), ReadError> {
        match block {
            Block::Paragraph(paragraph) => self.paragraph(paragraph, false),
            Block::Heading(paragraph) => self.paragraph(paragraph, true),
            Block::List(list) => self.list(list),
            Block::NumberedParagraph(NumberedParagraph { number, items, unread }) => {
                let_go(LetGo::AskedForTheLook, number);
                self.all_unread(unread)?;
                self.in_list(items)
            }
            Block::Section(section) | Block::IndexTitle(section) => self.section(section),
            Block::Index(index) => {
                // No list reads something unknown as one of these.
                let IndexContent { style, body, unread } = index.into_content().unwrap_or_default();
                let_go(LetGo::ReportedWithTheWhole, style);
                let body = body.unwrap_or_default();
                self.within_field(|text| {
                    text.beside(LetGo::ReportedWithTheWhole, unread)?;
                    let Blocks { items, unread } = body;
                    text.all_unread(unread)?;
                    text.blocks(items)
                })
            }
            Block::Table(table) => self.table(table),
            Block::Annotation(annotation) => {
                self.comment(*annotation);
                Ok(())
            }
            Block::Shape(shape) => self.shape(shape),
            Block::Forms(forms) => {
                self.context.controls.take_in(forms);
                Ok(())
            }
            Block::TrackedChanges(changes) => self.tracked_changes(changes),
            Block::Change(mark) => {
                self.tell_change(&mark);
                self.mark_beside(mark)
            }
            Block::ChangeStart(mark) => {
                self.tell_change(&mark);
                self.words.begin_change(&mark);
                self.mark_beside(mark)
            }
            Block::ChangeEnd(mark) => {
                self.words.end_change(&mark);
                self.mark_beside(mark)
            }
            Block::SoftPageBreak(sign) => self.sign_beside(LetGo::ForThePrograms, sign),
            Block::Unread(unread) => self.unread_between(unread),
        }
    }

    /// What is unknown of something that is all said with its name.
    pub(super) fn sign_beside(&mut self, why: LetGo, sign: Sign) -> Result<(), ReadError> {
        let Sign { unread } = sign;
        self.beside(why, unread)
    }

    fn paragraph(&mut self, paragraph: Paragraph, is_heading: bool) -> Result<(), ReadError> {
        let is_at_start = std::mem::take(&mut self.is_at_start);
        let rules = &self.context.rules;
        // Programs give each note a style of its own, which nobody chose.
        let has_look = if self.is_note {
            rules.has_look_of_its_own(&paragraph)
        } else {
            rules.has_look(&paragraph)
        };
        let look = WordsLook {
            is_special: has_look || is_heading || self.around.is_list,
            is_hidden: rules.hides(&paragraph) || paragraph.is_hidden_by_a_field(),
            font: rules.font_of(&paragraph).map(str::to_owned),
            may_have_another_font: false,
        };
        let breaks_page = (!is_at_start && rules.begins_page(&paragraph)) || rules.ends_page(&paragraph);
        let page = rules.master_page_of(&paragraph);
        self.context
            .pages
            .begin(page, rules.page_number_of(&paragraph), is_at_start);
        self.words.begin_paragraph(&paragraph);
        if breaks_page {
            self.lose(LossKind::PageLayout, LossEffect::Changed);
        }
        let around = std::mem::replace(&mut self.look, look);
        let start = self.draft.here();
        if let Some(sign) = self.own_sign.take() {
            self.show_own_sign(&sign);
        }
        let Paragraph {
            style,
            outline_level,
            items,
            unread,
        } = paragraph;
        let_go(LetGo::AskedForTheLook, (style, outline_level));
        self.all_unread(unread)?;
        self.items(items)?;
        self.look = around;
        if !self.words.end_paragraph() {
            return Ok(());
        }
        if self.draft.here() == start {
            self.draft.end_paragraph()
        } else {
            // Something in it had paragraphs of its own, so its first words have ended already.
            self.draft.end_open_paragraph()
        }
    }

    fn list(&mut self, list: List) -> Result<(), ReadError> {
        let List { style, items, unread } = list;
        let_go(LetGo::AskedForTheLook, style);
        self.all_unread(unread)?;
        for part in items {
            match part {
                ListPart::Item(item) | ListPart::Header(item) => {
                    let ListItem { number, items, unread } = item;
                    let_go(LetGo::AskedForTheLook, number);
                    self.all_unread(unread)?;
                    self.in_list(items)?;
                }
                ListPart::Unread(unread) => self.unread_between(unread)?,
            }
        }
        Ok(())
    }

    fn in_list(&mut self, blocks: Vec<Block>) -> Result<(), ReadError> {
        let around = self.around;
        self.around.is_list = true;
        let read = self.blocks(blocks);
        self.around = around;
        read
    }

    fn section(&mut self, section: Section) -> Result<(), ReadError> {
        let is_hidden = section.hides();
        if self.context.rules.has_columns(&section) {
            self.lose(LossKind::PageLayout, LossEffect::Changed);
        }
        let Section {
            style,
            name,
            display,
            condition,
            is_hidden: was_hidden,
            source,
            items,
            unread,
        } = section;
        let_go(LetGo::AskedForTheLook, style);
        let_go(LetGo::NobodySeesIt, (name, display, condition, was_hidden));
        self.beside(LetGo::NobodySeesIt, unread)?;
        let read = |text: &mut Self| text.hidden_if(is_hidden, |text| text.blocks(items));
        // Its words are those of another file, as they were when a program last looked.
        if let Some(SectionSource { href, unread }) = source {
            let_go(LetGo::ReportedWithTheWhole, href);
            self.within_field(|text| {
                text.beside(LetGo::ReportedWithTheWhole, unread)?;
                read(text)
            })
        } else {
            read(self)
        }
    }

    /// A comment. It is gone with all that is in it.
    pub(super) fn comment(&mut self, annotation: Annotation) {
        self.lose(LossKind::Comment, LossEffect::Gone);
        let_go(LetGo::ReportedWithTheWhole, annotation);
    }
}
