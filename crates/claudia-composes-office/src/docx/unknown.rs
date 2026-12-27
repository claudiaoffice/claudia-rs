//! What `claudia-docx` does not know: its words come in, and the table says what it is to a person.

use claudia_docx::{Block, FoundInside, inside};
use claudia_office::{LossEffect, LossKind, ReadError};
use claudia_office_package::Unread;

use super::blocks::WordText;
use super::meanings::{Meaning, meaning_of};
use crate::let_go::let_go;

impl WordText<'_> {
    pub(super) fn all_unread(&mut self, unread: Vec<Unread>) -> Result<(), ReadError> {
        unread.into_iter().try_for_each(|unread| self.unread(unread))
    }

    /// Something unknown between paragraphs, rows or cells. Its words are a paragraph of their own. Without any, such as a
    /// bookmark, it does not part two paragraphs that a tracked change joins.
    pub(super) fn unread_between(&mut self, unread: Unread) -> Result<(), ReadError> {
        if self.unread_with_words(unread)? {
            self.draft.end_open_paragraph()?;
        }
        Ok(())
    }

    /// Something unknown among words, in its place.
    pub(super) fn unread(&mut self, unread: Unread) -> Result<(), ReadError> {
        self.unread_with_words(unread).map(|_| ())
    }

    /// Reads something unknown, and says whether it has words.
    fn unread_with_words(&mut self, unread: Unread) -> Result<bool, ReadError> {
        let paragraph = self.draft.here();
        let mut has_words = false;
        for found in inside(&unread)? {
            has_words = true;
            self.found(found)?;
        }
        match meaning_of(&unread) {
            Some(Meaning::Lost(kind, effect)) => self.draft.lose_at(paragraph, kind, effect),
            Some(Meaning::Harmless(why)) => let_go(why, unread),
            None => {
                let effect = if has_words {
                    LossEffect::Changed
                } else {
                    LossEffect::Gone
                };
                self.draft.lose_at(paragraph, LossKind::SomethingUnknown, effect);
            }
        }
        Ok(has_words)
    }

    /// Words found in something unknown.
    fn found(&mut self, found: FoundInside) -> Result<(), ReadError> {
        match found {
            FoundInside::Block(block) => self.block_inside(block),
            FoundInside::ParagraphItem(item) => self.paragraph_item(item),
            FoundInside::RunItem(item) => self.run_item(item),
            FoundInside::TextBox(blocks) => self.text_box(blocks),
            FoundInside::Words(words) => {
                self.say(&words);
                Ok(())
            }
            FoundInside::EndOfParagraph => self.draft.end_paragraph(),
        }
    }

    /// A paragraph or a table within something unknown, which may stand in the middle of a paragraph.
    pub(super) fn block_inside(&mut self, block: Block) -> Result<(), ReadError> {
        self.draft.end_open_paragraph()?;
        self.block(block)
    }
}
