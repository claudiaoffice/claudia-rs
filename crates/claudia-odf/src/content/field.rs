//! Fields: words that a program works out, and those that somebody fills in.

use claudia_office_package::{xml_choice, xml_type, xml_value};

use crate::namespaces::{FIELD, TEXT};

xml_value! {
    /// Which side of a field is shown.
    pub enum FieldDisplay {
        /// Nothing.
        Nothing = "none",
        /// Its value.
        Value = "value",
        /// How it is worked out.
        Formula = "formula",
    }
}
xml_type! {
    /// What a field reads now. How it is worked out is `unread`.
    pub struct FieldWords {
        /// Whether it stays as it is and is worked out no more.
        attribute is_fixed: bool = TEXT "fixed",
        /// Which side of it is shown. Fields that say something else here, such as how much of a file's name, have it
        /// `unread`.
        attribute display: FieldDisplay = TEXT "display",
        /// The words. [`ShownWords`](crate::ShownWords) says whether a person sees them.
        text words: String,
    }
}
xml_choice! {
    /// Words that a program works out.
    pub enum Field {
        /// A date.
        element Date(FieldWords) = TEXT "date",
        /// A time.
        element Time(FieldWords) = TEXT "time",
        /// The number of a page.
        element PageNumber(FieldWords) = TEXT "page-number",
        /// Words that are shown when there is a next or a last page.
        element PageContinuation(FieldWords) = TEXT "page-continuation",
        /// Of whoever uses the program: the first name.
        element SenderFirstName(FieldWords) = TEXT "sender-firstname",
        /// The last name.
        element SenderLastName(FieldWords) = TEXT "sender-lastname",
        /// The initials.
        element SenderInitials(FieldWords) = TEXT "sender-initials",
        /// The title.
        element SenderTitle(FieldWords) = TEXT "sender-title",
        /// The position.
        element SenderPosition(FieldWords) = TEXT "sender-position",
        /// The e-mail address.
        element SenderEmail(FieldWords) = TEXT "sender-email",
        /// The telephone number at home.
        element SenderPhonePrivate(FieldWords) = TEXT "sender-phone-private",
        /// The fax number.
        element SenderFax(FieldWords) = TEXT "sender-fax",
        /// The company.
        element SenderCompany(FieldWords) = TEXT "sender-company",
        /// The telephone number at work.
        element SenderPhoneWork(FieldWords) = TEXT "sender-phone-work",
        /// The street.
        element SenderStreet(FieldWords) = TEXT "sender-street",
        /// The town.
        element SenderCity(FieldWords) = TEXT "sender-city",
        /// The postal code.
        element SenderPostalCode(FieldWords) = TEXT "sender-postal-code",
        /// The country.
        element SenderCountry(FieldWords) = TEXT "sender-country",
        /// The state.
        element SenderState(FieldWords) = TEXT "sender-state-or-province",
        /// Who writes.
        element AuthorName(FieldWords) = TEXT "author-name",
        /// The initials of who writes.
        element AuthorInitials(FieldWords) = TEXT "author-initials",
        /// The chapter it stands in.
        element Chapter(FieldWords) = TEXT "chapter",
        /// The name of the file.
        element FileName(FieldWords) = TEXT "file-name",
        /// The name of the template.
        element TemplateName(FieldWords) = TEXT "template-name",
        /// The name of the sheet.
        element SheetName(FieldWords) = TEXT "sheet-name",
        /// Gives a variable its value, and may show it.
        element VariableSet(FieldWords) = TEXT "variable-set",
        /// The value of a variable.
        element VariableGet(FieldWords) = TEXT "variable-get",
        /// Asks for the value of a variable.
        element VariableInput(FieldWords) = TEXT "variable-input",
        /// The value of a variable that is the same everywhere in the text.
        element UserFieldGet(FieldWords) = TEXT "user-field-get",
        /// Asks for the value of such a variable.
        element UserFieldInput(FieldWords) = TEXT "user-field-input",
        /// The number of a picture, a table or the like.
        element Sequence(FieldWords) = TEXT "sequence",
        /// What a formula comes to.
        element Expression(FieldWords) = TEXT "expression",
        /// Who began the file.
        element InitialCreator(FieldWords) = TEXT "initial-creator",
        /// The day when it was begun.
        element CreationDate(FieldWords) = TEXT "creation-date",
        /// The time when it was begun.
        element CreationTime(FieldWords) = TEXT "creation-time",
        /// What the file says about itself.
        element Description(FieldWords) = TEXT "description",
        /// Something else that it says about itself.
        element UserDefined(FieldWords) = TEXT "user-defined",
        /// The time when it was last printed.
        element PrintTime(FieldWords) = TEXT "print-time",
        /// The day when it was last printed.
        element PrintDate(FieldWords) = TEXT "print-date",
        /// Who printed it last.
        element PrintedBy(FieldWords) = TEXT "printed-by",
        /// Its title.
        element Title(FieldWords) = TEXT "title",
        /// Its subject.
        element Subject(FieldWords) = TEXT "subject",
        /// Its keywords.
        element Keywords(FieldWords) = TEXT "keywords",
        /// How often it was saved.
        element EditingCycles(FieldWords) = TEXT "editing-cycles",
        /// How long somebody worked on it.
        element EditingDuration(FieldWords) = TEXT "editing-duration",
        /// The time when it was last changed.
        element ModificationTime(FieldWords) = TEXT "modification-time",
        /// The day when it was last changed.
        element ModificationDate(FieldWords) = TEXT "modification-date",
        /// Who changed it last.
        element Creator(FieldWords) = TEXT "creator",
        /// How many pages there are.
        element PageCount(FieldWords) = TEXT "page-count",
        /// How many paragraphs.
        element ParagraphCount(FieldWords) = TEXT "paragraph-count",
        /// How many words.
        element WordCount(FieldWords) = TEXT "word-count",
        /// How many characters.
        element CharacterCount(FieldWords) = TEXT "character-count",
        /// How many tables.
        element TableCount(FieldWords) = TEXT "table-count",
        /// How many pictures.
        element ImageCount(FieldWords) = TEXT "image-count",
        /// How many objects of other programs.
        element ObjectCount(FieldWords) = TEXT "object-count",
        /// Something from a database.
        element DatabaseDisplay(FieldWords) = TEXT "database-display",
        /// Goes on to the next row of a database. It shows nothing.
        element DatabaseNext(FieldWords) = TEXT "database-next",
        /// Goes to a row of a database. It shows nothing.
        element DatabaseRowSelect(FieldWords) = TEXT "database-row-select",
        /// The number of the row.
        element DatabaseRowNumber(FieldWords) = TEXT "database-row-number",
        /// The name of the database.
        element DatabaseName(FieldWords) = TEXT "database-name",
        /// Begins to count pages anew.
        element PageVariableSet(FieldWords) = TEXT "page-variable-set",
        /// The number of a page counted so.
        element PageVariableGet(FieldWords) = TEXT "page-variable-get",
        /// One of two texts, by a condition.
        element ConditionalText(FieldWords) = TEXT "conditional-text",
        /// What stands at a place that is marked for it.
        element ReferenceRef(FieldWords) = TEXT "reference-ref",
        /// What stands at a bookmark.
        element BookmarkRef(FieldWords) = TEXT "bookmark-ref",
        /// The number of a note.
        element NoteRef(FieldWords) = TEXT "note-ref",
        /// The number of a picture, a table or the like elsewhere.
        element SequenceRef(FieldWords) = TEXT "sequence-ref",
        /// A book in the list of books.
        element BibliographyMark(FieldWords) = TEXT "bibliography-mark",
        /// Something of another program that runs.
        element DdeConnection(FieldWords) = TEXT "dde-connection",
        /// How long a line is.
        element Measure(FieldWords) = TEXT "measure",
    }
}

impl Field {
    /// Whether it asks somebody for its words.
    #[must_use]
    pub fn asks_for_words(&self) -> bool {
        matches!(self, Self::VariableInput(_) | Self::UserFieldInput(_))
    }

    /// Whether it is there to do something, such as to give a variable its value, and need not show any words.
    #[must_use]
    pub fn does_something(&self) -> bool {
        matches!(
            self,
            Self::VariableSet(_) | Self::PageVariableSet(_) | Self::DatabaseNext(_) | Self::DatabaseRowSelect(_)
        )
    }

    /// What it reads now, whichever field it is. `None` for something unknown, which no list reads as a field.
    #[must_use]
    pub fn words(&self) -> Option<&FieldWords> {
        match self {
            Self::Date(field)
            | Self::Time(field)
            | Self::PageNumber(field)
            | Self::PageContinuation(field)
            | Self::SenderFirstName(field)
            | Self::SenderLastName(field)
            | Self::SenderInitials(field)
            | Self::SenderTitle(field)
            | Self::SenderPosition(field)
            | Self::SenderEmail(field)
            | Self::SenderPhonePrivate(field)
            | Self::SenderFax(field)
            | Self::SenderCompany(field)
            | Self::SenderPhoneWork(field)
            | Self::SenderStreet(field)
            | Self::SenderCity(field)
            | Self::SenderPostalCode(field)
            | Self::SenderCountry(field)
            | Self::SenderState(field)
            | Self::AuthorName(field)
            | Self::AuthorInitials(field)
            | Self::Chapter(field)
            | Self::FileName(field)
            | Self::TemplateName(field)
            | Self::SheetName(field)
            | Self::VariableSet(field)
            | Self::VariableGet(field)
            | Self::VariableInput(field)
            | Self::UserFieldGet(field)
            | Self::UserFieldInput(field)
            | Self::Sequence(field)
            | Self::Expression(field)
            | Self::InitialCreator(field)
            | Self::CreationDate(field)
            | Self::CreationTime(field)
            | Self::Description(field)
            | Self::UserDefined(field)
            | Self::PrintTime(field)
            | Self::PrintDate(field)
            | Self::PrintedBy(field)
            | Self::Title(field)
            | Self::Subject(field)
            | Self::Keywords(field)
            | Self::EditingCycles(field)
            | Self::EditingDuration(field)
            | Self::ModificationTime(field)
            | Self::ModificationDate(field)
            | Self::Creator(field)
            | Self::PageCount(field)
            | Self::ParagraphCount(field)
            | Self::WordCount(field)
            | Self::CharacterCount(field)
            | Self::TableCount(field)
            | Self::ImageCount(field)
            | Self::ObjectCount(field)
            | Self::DatabaseDisplay(field)
            | Self::DatabaseNext(field)
            | Self::DatabaseRowSelect(field)
            | Self::DatabaseRowNumber(field)
            | Self::DatabaseName(field)
            | Self::PageVariableSet(field)
            | Self::PageVariableGet(field)
            | Self::ConditionalText(field)
            | Self::ReferenceRef(field)
            | Self::BookmarkRef(field)
            | Self::NoteRef(field)
            | Self::SequenceRef(field)
            | Self::BibliographyMark(field)
            | Self::DdeConnection(field)
            | Self::Measure(field) => Some(field),
            Self::Unread(_) => None,
        }
    }
}

xml_type! {
    /// A field of a form with a list to choose from.
    pub struct DropDown {
        /// Its name.
        attribute name: String = TEXT "name",
        /// The entries.
        children entries: DropDownEntry = TEXT "label",
        /// The entry that is chosen, once more.
        text words: String,
    }
}
xml_type! {
    /// An entry of a list to choose from.
    pub struct DropDownEntry {
        /// Its words.
        attribute value: String = TEXT "value",
        /// Whether it is chosen.
        attribute is_chosen: bool = TEXT "current-selected",
    }
}

impl DropDown {
    /// The words of the entry that is chosen.
    #[must_use]
    pub fn chosen_words(&self) -> Option<&str> {
        let chosen = self.entries.iter().find(|entry| entry.is_chosen == Some(true));
        self.words.as_deref().or_else(|| chosen?.value.as_deref())
    }
}

xml_type! {
    /// Words that are shown only under a condition.
    pub struct HiddenText {
        /// Whether they were hidden when the file was saved.
        attribute is_hidden: bool = TEXT "is-hidden",
        /// While this holds, they are hidden.
        attribute condition: String = TEXT "condition",
        /// The words.
        attribute value: String = TEXT "string-value",
        /// The words as they are shown: none while they are hidden.
        text shown: String,
    }
}
xml_type! {
    /// Hides the paragraph it stands in under a condition.
    pub struct HiddenParagraph {
        /// Whether it was hidden when the file was saved.
        attribute is_hidden: bool = TEXT "is-hidden",
        /// While this holds, it is hidden.
        attribute condition: String = TEXT "condition",
        /// What the field shows itself: nothing.
        text shown: String,
    }
}
xml_type! {
    /// A field of Word's, or the place where one begins.
    pub struct FieldMark {
        /// Its name.
        attribute name: String = TEXT "name",
        /// Which field it is, as `vnd.oasis.opendocument.field.FORMTEXT`.
        attribute kind: String = FIELD "type",
        /// What else is known of it. The code of a field is here too, and is never words.
        children parameters: FieldParameter = FIELD "param",
    }
}
xml_type! {
    /// Something that is known of a [`FieldMark`].
    pub struct FieldParameter {
        /// What.
        attribute name: String = FIELD "name",
        /// Its value.
        attribute value: String = FIELD "value",
    }
}

/// A box to tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckBoxMark {
    /// It is ticked.
    Checked,
    /// It is not.
    Unchecked,
}

const KINDS: &str = "vnd.oasis.opendocument.field.";

impl FieldMark {
    /// Which field it is, by the name Word has for it: `FORMTEXT`, `FORMCHECKBOX`, `FORMDROPDOWN`, `FORMDATE`, …, or
    /// `UNHANDLED` for one that `LibreOffice` did not know either.
    #[must_use]
    pub fn word_name(&self) -> Option<&str> {
        let kind = self.kind.as_deref()?;
        Some(kind.strip_prefix(KINDS).unwrap_or(kind))
    }

    /// The code that Word has for it, if the file kept it: `ADDIN ZOTERO_ITEM …`.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.values_of("code").next()
    }

    /// Whether somebody is meant to fill it in.
    #[must_use]
    pub fn is_form_field(&self) -> bool {
        self.word_name()
            .is_some_and(|name| name.starts_with("FORM") && name != "FORMULA")
    }

    /// Of a box to tick, whether it is ticked.
    #[must_use]
    pub fn check_box(&self) -> Option<CheckBoxMark> {
        (self.word_name() == Some("FORMCHECKBOX")).then(|| {
            if self
                .values_of("Checkbox_Checked")
                .any(|value| matches!(value, "true" | "1"))
            {
                CheckBoxMark::Checked
            } else {
                CheckBoxMark::Unchecked
            }
        })
    }

    /// Of a list to choose from, the words of the entry that is chosen: the first, if it does not say.
    #[must_use]
    pub fn chosen_words(&self) -> Option<&str> {
        let chosen = self.values_of("Dropdown_Selected").next();
        let index = chosen.map_or(Some(0), |chosen| chosen.parse().ok())?;
        self.values_of("Dropdown_ListEntry").nth(index)
    }

    fn values_of(&self, name: &str) -> impl Iterator<Item = &str> {
        let of_name = self.parameters.iter().filter(move |parameter| {
            let last = parameter
                .name
                .as_deref()
                .map(|own| own.rsplit('.').next().unwrap_or(own));
            last == Some(name)
        });
        of_name.filter_map(|parameter| parameter.value.as_deref())
    }
}
