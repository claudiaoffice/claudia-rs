//! The fields of forms that a program draws over a text. They stand in a list before it, and the text has their places.

use std::collections::BTreeMap;

use claudia_odf::{ControlContent, FormControl, Forms, Paragraph};

use crate::let_go::{LetGo, let_go};

/// What a person reads in a field of a form.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ReadInControl {
    /// These words.
    Words(String),
    /// These paragraphs.
    Paragraphs(Vec<Paragraph>),
    /// Nothing that a text can hold: a button, a table of a database, a field that nobody filled in.
    Nothing,
    /// Nobody sees the field at all.
    Unseen,
}

/// The fields by the names with which their places find them.
#[derive(Debug, Default)]
pub(super) struct Controls(BTreeMap<String, ReadInControl>);

impl Controls {
    pub(super) fn take_in(&mut self, forms: Forms) {
        let read = forms.controls().into_iter();
        self.0
            .extend(read.map(|(name, control)| (name.to_owned(), read_in(control))));
        // What a field does and how it looks. One that has no place in the text is seen by nobody.
        let_go(LetGo::ReportedWithTheWhole, forms);
    }

    /// What is read in the field `name`.
    pub(super) fn read_in(&self, name: Option<&String>) -> ReadInControl {
        let control = name.and_then(|name| self.0.get(name));
        control.cloned().unwrap_or(ReadInControl::Nothing)
    }
}

fn read_in(control: &FormControl) -> ReadInControl {
    match control {
        FormControl::Words(content)
        | FormControl::FormattedWords(content)
        | FormControl::Number(content)
        | FormControl::Date(content)
        | FormControl::Time(content)
        | FormControl::File(content)
        | FormControl::ComboBox(content)
        | FormControl::ValueRange(content) => words(typed_in(content)),
        FormControl::LongWords(content) => match typed_in(content) {
            Some(typed) => words(Some(typed)),
            None if content.paragraphs.is_empty() => ReadInControl::Nothing,
            None => ReadInControl::Paragraphs(content.paragraphs.clone()),
        },
        FormControl::ListBox(content) => words(Some(chosen(content))),
        FormControl::Label(content) | FormControl::Frame(content) => words(content.label.clone()),
        FormControl::CheckBox(content) => {
            let state = content.current_state.as_deref().or(content.state.as_deref());
            words(Some(box_to_tick(state == Some("checked"), content)))
        }
        FormControl::RadioButton(content) => {
            let is_chosen = content.is_chosen.or(content.is_chosen_at_first);
            words(Some(box_to_tick(is_chosen == Some(true), content)))
        }
        FormControl::Hidden(content) => {
            let_go(LetGo::NobodySeesIt, content);
            ReadInControl::Unseen
        }
        // A password is for nobody to read, and the others do something.
        FormControl::Password(content)
        | FormControl::Button(content)
        | FormControl::ImageButton(content)
        | FormControl::Picture(content)
        | FormControl::Grid(content)
        | FormControl::Generic(content) => {
            let_go(LetGo::ReportedWithTheWhole, content);
            ReadInControl::Nothing
        }
        FormControl::Unread(unread) => {
            let_go(LetGo::ReportedWithTheWhole, unread);
            ReadInControl::Nothing
        }
    }
}

fn words(words: Option<String>) -> ReadInControl {
    let seen = words.filter(|words| !words.trim().is_empty());
    seen.map_or(ReadInControl::Nothing, ReadInControl::Words)
}

/// What somebody typed, or what stood there at first, which is all that programs write if nobody typed.
fn typed_in(content: &ControlContent) -> Option<String> {
    content.current_value.clone().or_else(|| content.value.clone())
}

/// The entries that are chosen, or were at first.
fn chosen(content: &ControlContent) -> String {
    let is_chosen_now = content.options.iter().any(|option| option.is_chosen == Some(true));
    let chosen = content.options.iter().filter(|option| {
        if is_chosen_now {
            option.is_chosen == Some(true)
        } else {
            option.is_chosen_at_first == Some(true)
        }
    });
    chosen
        .filter_map(|option| option.label.as_deref())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A box to tick, with the words beside it.
fn box_to_tick(is_ticked: bool, content: &ControlContent) -> String {
    let sign = if is_ticked { "☒" } else { "☐" };
    let label = content.label.as_deref().unwrap_or_default();
    format!("{sign} {label}").trim_end().to_owned()
}
