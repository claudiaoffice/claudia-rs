//! What a person sees of the items of a paragraph.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

use super::field::{FieldDisplay, FieldWords};
use super::paragraph::{Paragraph, ParagraphItem};
use super::tracked::{ChangeMark, DeletedRanges};

/// Finds the words that a person sees among the items of paragraphs. It takes the paragraphs of a text in order, and of each
/// every item from the outside in: first a span, then what is in the span. For each paragraph:
/// [`ShownWords::begin_paragraph`], [`ShownWords::of`] for every item, [`ShownWords::end_paragraph`].
///
/// A note, a comment, a text box, what stands in another drawing and a cell under a larger one is a text of its own, and needs
/// a [`ShownWords::for_text_within`]. A deletion counts only when it ends in the text it began in, so that none takes out more
/// than its own words.
#[derive(Debug, Clone, Default)]
pub struct ShownWords {
    /// Where deletions begin whose words stand in the text.
    deleted_ranges: Arc<DeletedRanges>,
    /// Those that began and did not end.
    open_deletions: BTreeSet<String>,
    /// Whether this is a text within something that was taken out.
    is_in_deletion: bool,
    /// Of each field of Word's that began in this paragraph, from the last to the first, whether it has a code.
    fields_to_come: Vec<bool>,
    /// Of each that began and did not end, whether its code is at hand.
    open_fields: Vec<bool>,
    blanks: Blanks,
    /// What a blank counted for where the open deletion began: what is taken out does not touch the words around it.
    blanks_before_deletion: Blanks,
}

/// What a blank at hand counts for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Blanks {
    /// Nothing: it stands at the start of a paragraph.
    #[default]
    AtStart,
    /// It is a space.
    Count,
    /// Nothing: a space came before it.
    AfterSpace,
    /// Nothing, but a space is still to come: there was the end of a line in the file, which is one unless the paragraph ends.
    AfterLineOfFile,
}

/// What a person sees of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown<'i> {
    /// These words, with `\t` for a tab and `\n` for the end of a line.
    Words(Cow<'i, str>),
    /// Nothing, as a tracked change took these words out.
    TakenOut(Cow<'i, str>),
    /// Nothing, as these words are the code of a field.
    FieldCode(Cow<'i, str>),
    /// Nothing, as the field says that it shows nothing.
    Hidden(&'i str),
    /// Nothing: the item is no words, though it may be something else, such as a picture, or have items of its own.
    NoWords,
}

impl ShownWords {
    pub(crate) fn new(deleted_ranges: Arc<DeletedRanges>) -> Self {
        Self {
            deleted_ranges,
            ..Self::default()
        }
    }

    /// For a text of its own that stands within this one. When it stands in something that was taken out, all of it is.
    #[must_use]
    pub fn for_text_within(&self) -> Self {
        Self {
            is_in_deletion: self.is_taken_out(),
            ..Self::new(Arc::clone(&self.deleted_ranges))
        }
    }

    /// Whether a tracked change took out what stands here: a picture, a note, a whole table between two marks.
    #[must_use]
    pub fn is_taken_out(&self) -> bool {
        self.is_in_deletion || !self.open_deletions.is_empty()
    }

    /// Begins `paragraph`, whose items come next.
    pub fn begin_paragraph(&mut self, paragraph: &Paragraph) {
        self.fields_to_come.clear();
        let mut open = Vec::new();
        find_codes(&paragraph.items, &mut self.fields_to_come, &mut open);
        self.fields_to_come.reverse();
    }

    /// Ends the paragraph. Whether it ends for a person too: if not, a tracked change took out its end, and the next one goes
    /// on in the same line.
    pub fn end_paragraph(&mut self) -> bool {
        let ends = !self.is_taken_out();
        if ends {
            self.blanks = Blanks::AtStart;
        }
        ends
    }

    /// Takes a mark of a tracked change that stands between two paragraphs.
    pub fn begin_change(&mut self, mark: &ChangeMark) {
        let Some(id) = mark
            .change
            .as_ref()
            .filter(|_| mark.begins_one_of(&self.deleted_ranges))
        else {
            return;
        };
        if self.open_deletions.is_empty() {
            self.blanks_before_deletion = self.blanks;
        }
        self.open_deletions.insert(id.clone());
    }

    /// As [`ShownWords::begin_change`], for the mark at the end of it.
    pub fn end_change(&mut self, mark: &ChangeMark) {
        let ends_one = mark.change.as_ref().is_some_and(|id| self.open_deletions.remove(id));
        if ends_one && self.open_deletions.is_empty() {
            self.blanks = self.blanks_before_deletion;
        }
    }

    /// What a person sees of `item`, the next one of the paragraph. Of an item that has items of its own, they come next.
    pub fn of<'i>(&mut self, item: &'i ParagraphItem) -> Shown<'i> {
        match item {
            ParagraphItem::Text(text) => self.characters(text),
            ParagraphItem::Spaces(spaces) => self.sign(" ".repeat(spaces.count())),
            ParagraphItem::Tab(_) => self.sign("\t"),
            ParagraphItem::LineBreak(_) => self.sign("\n"),
            ParagraphItem::Field(field) => field.words().map_or(Shown::NoWords, |field| self.field(field)),
            ParagraphItem::TextInput(field)
            | ParagraphItem::Placeholder(field)
            | ParagraphItem::ExecuteMacro(field) => self.field(field),
            ParagraphItem::DropDown(list) => self.words(list.chosen_words()),
            ParagraphItem::HiddenText(hidden) => self.words(hidden.shown.as_deref()),
            ParagraphItem::HiddenParagraph(hidden) => self.words(hidden.shown.as_deref()),
            ParagraphItem::FieldMark(mark) => self.words(mark.chosen_words()),
            ParagraphItem::FieldMarkStart(_) => {
                let has_code = self.fields_to_come.pop().unwrap_or(false);
                self.open_fields.push(has_code);
                Shown::NoWords
            }
            ParagraphItem::FieldMarkSeparator(_) => {
                if let Some(is_code) = self.open_fields.last_mut() {
                    *is_code = false;
                }
                Shown::NoWords
            }
            ParagraphItem::FieldMarkEnd(_) => {
                self.open_fields.pop();
                Shown::NoWords
            }
            ParagraphItem::ChangeStart(mark) => {
                self.begin_change(mark);
                Shown::NoWords
            }
            ParagraphItem::ChangeEnd(mark) => {
                self.end_change(mark);
                Shown::NoWords
            }
            ParagraphItem::Note(_) | ParagraphItem::Shape(_) => {
                self.see_something();
                Shown::NoWords
            }
            ParagraphItem::Span(_)
            | ParagraphItem::Meta(_)
            | ParagraphItem::MetaField(_)
            | ParagraphItem::Link(_)
            | ParagraphItem::Ruby(_)
            | ParagraphItem::ContentControl(_)
            | ParagraphItem::SoftPageBreak(_)
            | ParagraphItem::Number(_)
            | ParagraphItem::Annotation(_)
            | ParagraphItem::AnnotationEnd(_)
            | ParagraphItem::Mark(_)
            | ParagraphItem::Change(_)
            | ParagraphItem::Script(_)
            | ParagraphItem::Unread(_) => Shown::NoWords,
        }
    }

    /// What a person sees of `words` that are no item, at the place after the last one: a sign for a box to tick, the words of a
    /// field that hides them. They are taken out with what is around them, and a blank after them counts.
    pub fn of_other_words<'i>(&mut self, words: &'i str) -> Shown<'i> {
        self.words(Some(words))
    }

    fn field<'i>(&mut self, field: &'i FieldWords) -> Shown<'i> {
        match (field.display, field.words.as_deref()) {
            (Some(FieldDisplay::Nothing), Some(words)) if !self.is_taken_out() => Shown::Hidden(words),
            (_, words) => self.words(words),
        }
    }

    /// Words of a field or a list. Blanks around them count.
    fn words<'i>(&mut self, words: Option<&'i str>) -> Shown<'i> {
        match words {
            Some(words) if !words.is_empty() => self.sign(words),
            _ => Shown::NoWords,
        }
    }

    /// Words that all count, after which a blank counts too.
    fn sign<'i>(&mut self, words: impl Into<Cow<'i, str>>) -> Shown<'i> {
        let mut words = words.into();
        if self.blanks == Blanks::AfterLineOfFile {
            words.to_mut().insert(0, ' ');
        }
        self.blanks = Blanks::Count;
        self.show(words)
    }

    /// Something is seen here that is no words.
    fn see_something(&mut self) {
        // A space still to come would stand after it. There is none in files that programs write for others to read.
        if self.blanks != Blanks::AfterLineOfFile {
            self.blanks = Blanks::Count;
        }
    }

    /// Characters of the text. Any number of blanks side by side is one space, also across the ends of spans, and none at the
    /// start of a paragraph.
    fn characters<'i>(&mut self, text: &'i str) -> Shown<'i> {
        let mut shown = String::with_capacity(text.len());
        for c in text.chars() {
            let is_blank = matches!(c, ' ' | '\t' | '\n' | '\r');
            match self.blanks {
                Blanks::AtStart | Blanks::AfterSpace | Blanks::AfterLineOfFile if is_blank => {}
                Blanks::Count if c == ' ' => {
                    shown.push(' ');
                    self.blanks = Blanks::AfterSpace;
                }
                Blanks::Count if is_blank => self.blanks = Blanks::AfterLineOfFile,
                before => {
                    if before == Blanks::AfterLineOfFile {
                        shown.push(' ');
                    }
                    shown.push(c);
                    self.blanks = Blanks::Count;
                }
            }
        }
        if shown.is_empty() {
            Shown::NoWords
        } else if shown == text {
            self.show(Cow::Borrowed(text))
        } else {
            self.show(Cow::Owned(shown))
        }
    }

    fn show<'i>(&self, words: Cow<'i, str>) -> Shown<'i> {
        if self.is_taken_out() {
            Shown::TakenOut(words)
        } else if self.open_fields.contains(&true) {
            Shown::FieldCode(words)
        } else {
            Shown::Words(words)
        }
    }
}

/// Finds out of each field that begins in `items`, in order, whether the sign that ends its code comes before its end. Older
/// files have no such sign, and what they have is the result.
fn find_codes(items: &[ParagraphItem], has_code: &mut Vec<bool>, open: &mut Vec<usize>) {
    for item in items {
        match item {
            ParagraphItem::FieldMarkStart(_) => {
                open.push(has_code.len());
                has_code.push(false);
            }
            ParagraphItem::FieldMarkSeparator(_) => {
                if let Some(index) = open.last() {
                    has_code[*index] = true;
                }
            }
            ParagraphItem::FieldMarkEnd(_) => {
                open.pop();
            }
            ParagraphItem::Span(span) | ParagraphItem::Meta(span) | ParagraphItem::MetaField(span) => {
                find_codes(&span.items, has_code, open);
            }
            ParagraphItem::Link(link) => find_codes(&link.items, has_code, open),
            ParagraphItem::ContentControl(control) => find_codes(&control.items, has_code, open),
            ParagraphItem::Ruby(ruby) => {
                if let Some(base) = &ruby.base {
                    find_codes(&base.items, has_code, open);
                }
            }
            _ => {}
        }
    }
}
