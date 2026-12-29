//! What `claudia-odf` does not know: its words come in, and the table says what it is to a person.

use claudia_odf::{Block, FoundInside, ParagraphItem, inside};
use claudia_office::{LossEffect, LossKind, ReadError};
use claudia_office_package::{Unread, UnreadKind};

use super::blocks::OdtText;
use super::meanings::{Meaning, meaning_of};
use crate::let_go::{LetGo, let_go};

impl OdtText<'_, '_, '_> {
    pub(super) fn all_unread(&mut self, unread: Vec<Unread>) -> Result<(), ReadError> {
        unread.into_iter().try_for_each(|unread| self.unread(unread))
    }

    /// What is unknown of something that is told of as a whole, or has nothing to tell: what it says about itself is let go for
    /// the reason `why`. What stands in it may have words.
    pub(super) fn beside(&mut self, why: LetGo, unread: Vec<Unread>) -> Result<(), ReadError> {
        for unread in unread {
            match unread.kind {
                UnreadKind::Attribute | UnreadKind::Value => let_go(why, unread),
                UnreadKind::Element | UnreadKind::Text | UnreadKind::Part | UnreadKind::Relationship => {
                    self.unread(unread)?;
                }
            }
        }
        Ok(())
    }

    /// Something unknown between paragraphs, rows or cells. Its words are a paragraph of their own. Without any it does not part
    /// two paragraphs that a tracked change joins.
    pub(super) fn unread_between(&mut self, unread: Unread) -> Result<(), ReadError> {
        if self.unread_with_words(unread)? && self.words.end_paragraph() {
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
        let is_out = self.words.is_taken_out();
        let paragraph = self.draft.here();
        let mut has_words = false;
        for found in inside(&unread)? {
            match found {
                FoundInside::Block(block) => {
                    has_words = true;
                    self.block_inside(block)?;
                }
                FoundInside::ParagraphItem(item) => {
                    has_words |= !is_blank(&item);
                    self.item(item)?;
                }
            }
        }
        match meaning_of(&unread) {
            Some(Meaning::Harmless(why)) => let_go(why, unread),
            _ if is_out => let_go(LetGo::TakenOutByAChange, unread),
            Some(Meaning::Lost(kind, effect)) => self.draft.lose_at(paragraph, kind, effect),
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

    /// A paragraph or a table within something unknown, which may stand in the middle of a paragraph.
    fn block_inside(&mut self, block: Block) -> Result<(), ReadError> {
        if !self.words.is_taken_out() {
            self.draft.end_open_paragraph()?;
        }
        self.block(block)
    }
}

fn is_blank(item: &ParagraphItem) -> bool {
    if let ParagraphItem::Text(text) = item {
        text.trim().is_empty()
    } else {
        false
    }
}
