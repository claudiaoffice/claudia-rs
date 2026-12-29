//! Fields: words that a program works out, and those that somebody fills in.

use claudia_odf::{
    CheckBoxMark, DropDown, Field, FieldDisplay, FieldMark, FieldWords, HiddenParagraph, HiddenText, Script, Span,
};
use claudia_office::{LossKind, ReadError};

use super::blocks::OdtText;
use crate::let_go::{LetGo, let_go};
use crate::open_fields::FieldMeaning;

pub(super) const FORM_FIELD: FieldMeaning = FieldMeaning::Known(LossKind::FormField);

impl OdtText<'_, '_, '_> {
    pub(super) fn field(&mut self, field: Field) -> Result<(), ReadError> {
        // No list reads something unknown as a field.
        let words = field.words().cloned().unwrap_or_default();
        self.tell_field(meaning_of(&field, &words), has_words(words.words.as_ref()));
        let_go(LetGo::ItsWordsAreInTheText, field);
        self.field_beside(words)
    }

    /// Words that a program worked out, with looks of their own.
    pub(super) fn meta_field(&mut self, field: Span) -> Result<(), ReadError> {
        let Span { style, items, unread } = field;
        let_go(LetGo::ReportedWithTheWhole, style);
        self.within_field(|text| {
            text.beside(LetGo::ReportedWithTheWhole, unread)?;
            text.items(items)
        })
    }

    pub(super) fn drop_down(&mut self, list: DropDown) -> Result<(), ReadError> {
        let DropDown {
            name,
            entries,
            words,
            unread,
        } = list;
        let_go(LetGo::ReportedWithTheWhole, (name, entries));
        let_go(LetGo::ItsWordsAreInTheText, words);
        self.tell_field(FORM_FIELD, true);
        self.beside(LetGo::ReportedWithTheWhole, unread)
    }

    /// A field that hides its paragraph under a condition, which was asked for the whole paragraph.
    pub(super) fn hidden_paragraph(&mut self, field: HiddenParagraph) -> Result<(), ReadError> {
        let HiddenParagraph {
            is_hidden,
            condition,
            shown,
            unread,
        } = field;
        let_go(LetGo::NobodySeesIt, (is_hidden, condition));
        let_go(LetGo::ItsWordsAreInTheText, shown);
        self.beside(LetGo::NobodySeesIt, unread)
    }

    /// A small program in the text. It is as gone as any macro.
    pub(super) fn script(&mut self, script: Script) -> Result<(), ReadError> {
        let Script {
            language,
            href,
            code,
            unread,
        } = script;
        self.context.has_macros |= !self.words.is_taken_out();
        let_go(LetGo::ReportedWithTheWhole, (language, href, code));
        self.beside(LetGo::ReportedWithTheWhole, unread)
    }

    /// A field of Word's that begins and ends here. A box to tick has no words.
    pub(super) fn field_mark(&mut self, mark: FieldMark) -> Result<(), ReadError> {
        self.begin_field_of_word(&mark);
        match mark.check_box() {
            Some(CheckBoxMark::Checked) => self.show_other_words("☒"),
            Some(CheckBoxMark::Unchecked) => self.show_other_words("☐"),
            None => {}
        }
        self.field_mark_beside(mark)?;
        self.end_field();
        Ok(())
    }

    /// Words under a condition. Those that were hidden come in, and the report says so.
    pub(super) fn hidden_text(&mut self, field: HiddenText) -> Result<(), ReadError> {
        let HiddenText {
            is_hidden,
            condition,
            value,
            shown,
            unread,
        } = field;
        let_go(LetGo::ReportedWithTheWhole, (is_hidden, condition));
        if has_words(shown.as_ref()) {
            // They change with the condition.
            self.tell_field(FieldMeaning::WorkedOut, true);
        } else if let Some(words) = value {
            self.hidden_if(true, |text| {
                text.show_other_words(&words);
                Ok(())
            })?;
        }
        self.beside(LetGo::ReportedWithTheWhole, unread)
    }

    /// What a field is beside its words: how they are worked out.
    pub(super) fn field_beside(&mut self, field: FieldWords) -> Result<(), ReadError> {
        let FieldWords {
            is_fixed,
            display,
            words,
            unread,
        } = field;
        let_go(LetGo::ReportedWithTheWhole, (is_fixed, display));
        let_go(LetGo::ItsWordsAreInTheText, words);
        self.beside(LetGo::ReportedWithTheWhole, unread)
    }

    /// A field that `LibreOffice` kept as Word has it. Its code says which it is.
    pub(super) fn begin_field_of_word(&mut self, mark: &FieldMark) {
        let here = self.draft.here();
        if self.words.is_taken_out() {
            self.fields.begin_known(FieldMeaning::Harmless, here);
        } else if mark.is_form_field() {
            self.fields.begin_known(FORM_FIELD, here);
        } else if let Some(name) = mark.word_name().filter(|name| *name != "UNHANDLED") {
            self.fields.begin_with_code(name, here);
        } else if let Some(code) = mark.code() {
            self.fields.begin_with_code(code, here);
        } else {
            // The words up to the separator are its code.
            self.fields.begin(here);
        }
    }

    pub(super) fn field_mark_beside(&mut self, mark: FieldMark) -> Result<(), ReadError> {
        let FieldMark {
            name,
            kind,
            parameters,
            unread,
        } = mark;
        let_go(LetGo::ReportedWithTheWhole, (name, kind, parameters));
        self.beside(LetGo::ReportedWithTheWhole, unread)
    }

    /// Reads what a program worked out and what has paragraphs or words of its own. Fields that begin in it end with it, though
    /// the file forgot their ends.
    pub(super) fn within_field(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<(), ReadError>,
    ) -> Result<(), ReadError> {
        let meaning = if self.words.is_taken_out() {
            FieldMeaning::Harmless
        } else {
            FieldMeaning::WorkedOut
        };
        let before = self.fields.count();
        self.fields.begin_known(meaning, self.draft.here());
        let around = std::mem::replace(&mut self.fields_around, before + 1);
        read(self)?;
        self.fields_around = around;
        while self.fields.count() > before {
            self.end_field();
        }
        Ok(())
    }

    /// The mark at the end of a field of Word's. One without a beginning ends nothing.
    pub(super) fn end_field_of_word(&mut self) {
        if self.fields.count() > self.fields_around {
            self.end_field();
        }
    }

    /// Tells of a field that begins and ends here.
    pub(super) fn tell_field(&mut self, meaning: FieldMeaning, shows_words: bool) {
        if self.links == 0
            && let Some((kind, effect)) = self.fields.lost_here(meaning, shows_words)
        {
            self.lose(kind, effect);
        }
    }

    fn end_field(&mut self) {
        if let Some(words) = self.fields.words_in_code() {
            self.show_other_words(&words);
        }
        if let Some((paragraph, kind, effect)) = self.fields.end()
            && self.links == 0
        {
            self.draft.lose_at(paragraph, kind, effect);
        }
    }

    /// Ends the fields that the file forgot to end.
    pub(super) fn end_open_fields(&mut self) {
        while self.fields.is_any_open() {
            self.end_field();
        }
    }
}

fn has_words(words: Option<&String>) -> bool {
    words.is_some_and(|words| !words.trim().is_empty())
}

/// What `field`, which reads `words`, is to a person.
fn meaning_of(field: &Field, words: &FieldWords) -> FieldMeaning {
    let has_words = has_words(words.words.as_ref());
    let is_fixed = words.is_fixed == Some(true);
    let hides = words.display == Some(FieldDisplay::Nothing);
    if field.asks_for_words() {
        FORM_FIELD
    } else if hides || (field.does_something() && !has_words) || (is_fixed && has_words) {
        // A value that nobody sees, or words that change no more and are in the text.
        FieldMeaning::Harmless
    } else {
        FieldMeaning::WorkedOut
    }
}
