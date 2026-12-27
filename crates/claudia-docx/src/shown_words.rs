//! What a person sees of the items of a run.

use std::borrow::Cow;

use crate::run::{FieldCharacterKind, RunItem, Text};

/// Finds the words that a person sees among the items of runs. It takes every item of a text in order, across runs and
/// paragraphs, since a field can begin in one and end in another.
///
/// Leave out what a tracked change took out, to read a text as if all changes were accepted. A text box is a text of its
/// own, wherever it stands.
#[derive(Debug, Clone, Default)]
pub struct ShownWords {
    keeps_spaces: bool,
    open_fields: Vec<OpenField>,
    /// How many of the open fields are still in their code.
    in_code: usize,
}

/// What a person sees of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown<'i> {
    /// These words, with `\t` for a tab and `\n` for the end of a line. The end of a page or a column ends a line too.
    Words(Cow<'i, str>),
    /// Nothing, as these words are the result of a field that stands in the code of another. The other one uses them.
    UsedByField(Cow<'i, str>),
    /// Nothing: the item is no words, though it may be something else, such as a picture or a reference to a note.
    NoWords,
}

#[derive(Debug, Clone)]
struct OpenField {
    is_in_result: bool,
    has_shown_words: bool,
    /// The chosen entry of a list, which some programs do not write as the result.
    chosen: Option<String>,
}

impl ShownWords {
    /// For a text whose spaces all count if `keeps_spaces`, as the root of its part says; else each piece of words says it
    /// for itself. [`PartReader::shown_words`](crate::PartReader::shown_words) knows.
    #[must_use]
    pub fn new(keeps_spaces: bool) -> Self {
        Self {
            keeps_spaces,
            ..Self::default()
        }
    }

    /// For a text of its own that stands within this one, such as a text box.
    #[must_use]
    pub fn for_text_within(&self) -> Self {
        Self::new(self.keeps_spaces)
    }

    /// What a person sees of `item`, the next one of the text.
    pub fn of<'i>(&mut self, item: &'i RunItem) -> Shown<'i> {
        match item {
            RunItem::Text(text) => self.show(self.words(text)),
            RunItem::Tab(_) | RunItem::PositionedTab(_) => self.show("\t".into()),
            RunItem::CarriageReturn(_) | RunItem::Break(_) => self.show("\n".into()),
            RunItem::NoBreakHyphen(_) => self.show("\u{2011}".into()),
            RunItem::SoftHyphen(_) => self.show("\u{AD}".into()),
            RunItem::Symbol(symbol) => match symbol.character() {
                Some(character) => self.show(character.to_string().into()),
                None => Shown::NoWords,
            },
            RunItem::FieldCharacter(character) => {
                let form = character.form_field.as_ref();
                let chosen = form.and_then(|form| form.drop_down.as_ref()?.chosen_words());
                self.divide_field(character.kind, chosen)
            }
            RunItem::DeletedText(_)
            | RunItem::FieldCode(_)
            | RunItem::DeletedFieldCode(_)
            | RunItem::FootnoteReference(_)
            | RunItem::EndnoteReference(_)
            | RunItem::CommentReference(_)
            | RunItem::OwnFootnoteNumber(_)
            | RunItem::OwnEndnoteNumber(_)
            | RunItem::Ruby(_)
            | RunItem::Drawing(_)
            | RunItem::VmlDrawing(_)
            | RunItem::EmbeddedObject(_)
            | RunItem::Alternate(_)
            | RunItem::Unread(_) => Shown::NoWords,
        }
    }

    /// How many fields have begun and not ended. More than none at the end of a text is a mistake in the file.
    #[must_use]
    pub fn open_fields(&self) -> usize {
        self.open_fields.len()
    }

    fn divide_field<'i>(&mut self, kind: Option<FieldCharacterKind>, chosen: Option<&str>) -> Shown<'i> {
        match kind {
            Some(FieldCharacterKind::Begin) => {
                self.in_code += 1;
                self.open_fields.push(OpenField {
                    is_in_result: false,
                    has_shown_words: false,
                    chosen: chosen.map(str::to_owned),
                });
            }
            Some(FieldCharacterKind::Separate) => {
                if let Some(field) = self.open_fields.last_mut().filter(|field| !field.is_in_result) {
                    field.is_in_result = true;
                    self.in_code -= 1;
                }
            }
            Some(FieldCharacterKind::End) => return self.end_field(),
            None => {}
        }
        Shown::NoWords
    }

    fn end_field<'i>(&mut self) -> Shown<'i> {
        let Some(ended) = self.open_fields.pop() else {
            return Shown::NoWords;
        };
        self.in_code -= usize::from(!ended.is_in_result);
        if ended.has_shown_words {
            // They are words of the field around it too.
            self.note_words();
            return Shown::NoWords;
        }
        match ended.chosen {
            Some(chosen) => self.show_in(chosen.into(), self.in_code > 0),
            None => Shown::NoWords,
        }
    }

    fn show<'i>(&mut self, words: Cow<'i, str>) -> Shown<'i> {
        // Words that stand right in a field's code have no business there, so they are shown: a field without its end would
        // else swallow the rest of the text.
        let is_right_in_code = self.open_fields.last().is_some_and(|field| !field.is_in_result);
        let is_used = self.in_code > usize::from(is_right_in_code);
        self.show_in(words, is_used)
    }

    fn show_in<'i>(&mut self, words: Cow<'i, str>, is_used: bool) -> Shown<'i> {
        if words.is_empty() {
            return Shown::NoWords;
        }
        self.note_words();
        if is_used {
            Shown::UsedByField(words)
        } else {
            Shown::Words(words)
        }
    }

    fn note_words(&mut self) {
        if let Some(field) = self.open_fields.last_mut() {
            field.has_shown_words = true;
        }
    }

    /// The words of `text` with the spaces that count. Lines and tabs in the file are no more than spaces, unless all count.
    fn words<'i>(&self, text: &'i Text) -> Cow<'i, str> {
        let written = text.value.as_deref().unwrap_or_default();
        let keeps_spaces = match text.space.as_deref() {
            Some("preserve") => true,
            Some(_) => false,
            None => self.keeps_spaces,
        };
        let is_space = |c| matches!(c, ' ' | '\t' | '\r' | '\n');
        let words = if keeps_spaces {
            written
        } else {
            written.trim_matches(is_space)
        };
        let is_layout = |c| matches!(c, '\r' | '\n') || (c == '\t' && !keeps_spaces);
        if words.contains(is_layout) {
            words.replace(is_layout, " ").into()
        } else {
            words.into()
        }
    }
}

#[cfg(test)]
mod tests;
