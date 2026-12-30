//! Fields: words that a program works out, such as a date, a table of contents or a link. A field of Word's has a code that
//! says which it is. `LibreOffice` keeps these as they are in its own files, beside the fields of `OpenDocument`, whose names
//! say it.

use claudia_office::{LossEffect, LossKind};

use crate::number_line::{NumberField, NumberLine};

/// The fields that are open at a place of a text, each inside the one before.
#[derive(Debug, Default)]
pub(crate) struct OpenFields(Vec<OpenField>);

#[derive(Debug)]
struct OpenField {
    /// What it is, if that was known when it began; otherwise its code says it.
    known: Option<FieldMeaning>,
    code: String,
    /// Whether `code` is all of it, whatever else stands where a code does.
    has_whole_code: bool,
    /// The index of the paragraph it begins in.
    paragraph: usize,
    shows_words: bool,
}

/// What a field loses, and the index of the paragraph it began in.
pub(crate) type LostField = (usize, LossKind, LossEffect);

impl OpenFields {
    /// A field of Word's begins, whose code comes next.
    pub(crate) fn begin(&mut self, paragraph: usize) {
        self.push(None, None, paragraph);
    }

    /// A field begins that is known for what it is.
    pub(crate) fn begin_known(&mut self, meaning: FieldMeaning, paragraph: usize) {
        self.push(Some(meaning), None, paragraph);
    }

    /// A field of Word's begins, all of whose code is known.
    pub(crate) fn begin_with_code(&mut self, code: &str, paragraph: usize) {
        self.push(None, Some(code), paragraph);
    }

    fn push(&mut self, known: Option<FieldMeaning>, code: Option<&str>, paragraph: usize) {
        self.0.push(OpenField {
            known,
            code: code.unwrap_or_default().to_owned(),
            has_whole_code: code.is_some(),
            paragraph,
            shows_words: false,
        });
    }

    /// Adds a piece of code to the innermost field.
    pub(crate) fn add_code(&mut self, code: &str) {
        if let Some(field) = self.0.last_mut().filter(|field| !field.has_whole_code) {
            field.code.push_str(code);
        }
    }

    /// Words came into the text here.
    pub(crate) fn show_words(&mut self) {
        self.0.iter_mut().for_each(|field| field.shows_words = true);
    }

    /// How many are open.
    pub(crate) fn count(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn is_any_open(&self) -> bool {
        !self.0.is_empty()
    }

    /// The words that the innermost field shows and has in its code: `MACROBUTTON NoMacro [Your name]` is a place to click and
    /// write in, as letter templates have them.
    pub(crate) fn words_in_code(&self) -> Option<String> {
        let code = self.0.last()?.code.trim();
        let (name, after) = code.split_once(char::is_whitespace)?;
        let is_button = ["MACROBUTTON", "GOTOBUTTON"].contains(&name.to_uppercase().as_str());
        let (_, words) = after.trim_start().split_once(char::is_whitespace)?;
        is_button.then(|| words.trim_start().to_owned())
    }

    /// Tells `line` of the innermost field, which ends now, if it stands in no other.
    pub(crate) fn tell_number(&self, line: &mut NumberLine) {
        let [field] = &self.0[..] else { return };
        let meaning = field.known.unwrap_or_else(|| meaning_of(&field.code));
        if meaning == FieldMeaning::Harmless {
            return;
        }
        match number_in(&field.code).filter(|_| field.known.is_none()) {
            Some((number, is_plain)) => line.number(number, is_plain),
            None => line.other_field(),
        }
    }

    /// Ends the innermost field. A field inside another belongs to it, as the page numbers belong to a table of contents, and
    /// is not told of.
    pub(crate) fn end(&mut self) -> Option<LostField> {
        let field = self.0.pop()?;
        let meaning = field.known.unwrap_or_else(|| meaning_of(&field.code));
        self.lost_here(meaning, field.shows_words)
            .map(|(kind, effect)| (field.paragraph, kind, effect))
    }

    /// What a field loses that begins and ends at this place; `None` if it stands in another.
    pub(crate) fn lost_here(&self, meaning: FieldMeaning, shows_words: bool) -> Option<(LossKind, LossEffect)> {
        if self.is_any_open() {
            return None;
        }
        match meaning {
            FieldMeaning::Harmless => None,
            FieldMeaning::WorkedOut if !shows_words => Some((LossKind::UpdatingField, LossEffect::Gone)),
            FieldMeaning::WorkedOut => Some((LossKind::UpdatingField, LossEffect::Changed)),
            FieldMeaning::Known(kind) => Some((kind, LossEffect::Changed)),
        }
    }
}

/// What a field is to a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldMeaning {
    /// Nobody sees it, or what it shows is reported for what it is.
    Harmless,
    /// A program works out its words.
    WorkedOut,
    /// It is something a person has another name for.
    Known(LossKind),
}

/// Which number of a page the field with `code` shows, and whether it does so in ordinary digits.
fn number_in(code: &str) -> Option<(NumberField, bool)> {
    let mut words = code.split_whitespace().map(str::to_uppercase);
    let field = match words.next()?.as_str() {
        "PAGE" => NumberField::Page,
        "NUMPAGES" => NumberField::Pages,
        _ => return None,
    };
    // How it is formatted: as before, or in Arabic digits.
    Some((
        field,
        words.all(|word| ["\\*", "MERGEFORMAT", "ARABIC"].contains(&word.as_str())),
    ))
}

/// What the field with `code` is to a person, by the first word of the code.
fn meaning_of(code: &str) -> FieldMeaning {
    let name = code.split_whitespace().next().unwrap_or_default().to_uppercase();
    match name.as_str() {
        "HYPERLINK" | "GOTOBUTTON" => FieldMeaning::Known(LossKind::Link),
        "FORMTEXT" | "FORMCHECKBOX" | "FORMDROPDOWN" | "MACROBUTTON" => FieldMeaning::Known(LossKind::FormField),
        "EQ" => FieldMeaning::Known(LossKind::Formula),
        "SYMBOL" => FieldMeaning::Known(LossKind::Symbol),
        // Entries for an index or a list, which show nothing where they stand; a variable that is set.
        "XE" | "TC" | "TA" | "RD" | "SET" | "PRIVATE"
        // Around a picture, a drawing or a file, which is reported.
        | "EMBED" | "SHAPE" | "INCLUDEPICTURE"
        // A field without a code works nothing out.
        | "" => FieldMeaning::Harmless,
        _ => FieldMeaning::WorkedOut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lost(code: &str, shows_words: bool) -> Option<LostField> {
        let mut fields = OpenFields::default();
        fields.begin(4);
        fields.add_code(code);
        if shows_words {
            fields.show_words();
        }
        fields.end()
    }

    #[test]
    fn a_field_is_what_its_code_says() {
        let changed = |kind| Some((4, kind, LossEffect::Changed));
        for code in [" PAGE ", "DATE \\@ \"d.M.\"", "TOC \\o", "= 1 + 2", "SomethingNew"] {
            assert_eq!(lost(code, true), changed(LossKind::UpdatingField), "{code}");
            let gone = Some((4, LossKind::UpdatingField, LossEffect::Gone));
            assert_eq!(lost(code, false), gone, "{code} without words");
        }
        let known = [
            ("hyperlink \"https://example.invalid\"", LossKind::Link),
            ("FORMTEXT", LossKind::FormField),
            ("FORMCHECKBOX", LossKind::FormField),
            ("FORMDROPDOWN", LossKind::FormField),
            ("EQ \\f(1;2)", LossKind::Formula),
            ("SYMBOL 74", LossKind::Symbol),
        ];
        for (code, kind) in known {
            assert_eq!(
                (lost(code, true), lost(code, false)),
                (changed(kind), changed(kind)),
                "{code}"
            );
        }
        for code in [
            "XE \"Bread\"",
            "TC",
            "TA",
            "RD",
            "SET a",
            "PRIVATE",
            "EMBED x",
            "SHAPE",
            "INCLUDEPICTURE",
            " ",
        ] {
            assert_eq!(lost(code, true), None, "{code}");
        }
    }

    #[test]
    fn the_code_says_whether_a_field_is_the_number_of_a_page() {
        let page = |is_plain| Some((NumberField::Page, is_plain));
        for (code, number) in [
            (" PAGE ", page(true)),
            ("page \\* MERGEFORMAT", page(true)),
            ("PAGE \\* Arabic \\* MERGEFORMAT", page(true)),
            ("PAGE \\* roman", page(false)),
            ("PAGE \\# 00", page(false)),
            ("NUMPAGES", Some((NumberField::Pages, true))),
            ("SECTIONPAGES", None),
            ("PAGEREF here", None),
            ("", None),
        ] {
            assert_eq!(number_in(code), number, "{code}");
        }
    }

    #[test]
    fn a_field_inside_another_belongs_to_it() {
        let mut fields = OpenFields::default();
        assert!(!fields.is_any_open());
        fields.begin(1);
        fields.add_code("TO");
        fields.begin(2);
        fields.add_code("PAGEREF");
        fields.show_words();
        assert_eq!(fields.end(), None);
        assert!(fields.is_any_open());
        fields.add_code("C");
        assert_eq!(fields.end(), Some((1, LossKind::UpdatingField, LossEffect::Changed)));
        assert_eq!(fields.end(), None, "an end without a beginning");
    }
}
