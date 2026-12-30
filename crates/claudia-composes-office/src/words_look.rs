//! What words say beside themselves: that they look special, that nobody saw them in the file, that they are signs of a font.

use claudia_office::{LossEffect, LossKind};

use crate::open_fields::OpenFields;
use crate::signs::{UNREADABLE, is_sign_font, is_sign_number, shown_in};
use crate::text_draft::TextDraft;

/// How words look in the file, as far as it matters for what is lost of them.
#[derive(Debug, Clone, Default)]
pub(crate) struct WordsLook {
    /// Whether they look other than plain ones.
    pub(crate) is_special: bool,
    pub(crate) is_hidden: bool,
    /// The font that they name themselves.
    pub(crate) font: Option<String>,
    /// Whether they may have a font that nobody knows here, as a style gives it to them.
    pub(crate) may_have_another_font: bool,
}

impl WordsLook {
    /// Adds `words` to the text, and tells what they lose: their look, that they were hidden, signs of their font.
    pub(crate) fn say(&self, words: &str, draft: &mut TextDraft, fields: &mut OpenFields) {
        let font = self.font.as_deref();
        let has_sign_font = font.is_some_and(is_sign_font);
        // Without a font of its own, such a number is a sign only where a style may give it one. In a plain text it is a
        // character that somebody has typed.
        let has_unknown_font = font.is_none() && self.may_have_another_font;
        let is_sign = |character| has_sign_font || (has_unknown_font && is_sign_number(character));
        let words: String = words
            .chars()
            .map(|character| {
                if is_sign(character) {
                    read_sign(font, character, draft)
                } else {
                    character
                }
            })
            .collect();
        self.say_as_read(&words, draft, fields);
    }

    /// As [`WordsLook::say`], for words that are none of a font of signs.
    pub(crate) fn say_as_read(&self, words: &str, draft: &mut TextDraft, fields: &mut OpenFields) {
        if words.is_empty() {
            return;
        }
        draft.say(words);
        if !fields.is_any_open() {
            draft.number_line.say(words);
        }
        if words.trim().is_empty() {
            return;
        }
        fields.show_words();
        if self.is_special {
            draft.lose(LossKind::TextLook, LossEffect::Changed);
        }
        draft.tell_hidden(self.is_hidden);
    }
}

/// What `character` of the font `font` reads as. A loss if nobody knows.
pub(crate) fn read_sign(font: Option<&str>, character: char, draft: &mut TextDraft) -> char {
    let shown = shown_in(font, character).filter(|shown| *shown != UNREADABLE);
    if shown.is_none() {
        match font {
            Some(font) => draft.lose_named(LossKind::Symbol, LossEffect::Changed, font),
            None => draft.lose(LossKind::Symbol, LossEffect::Changed),
        }
    }
    shown.unwrap_or(UNREADABLE)
}
