//! What stands in the lines of a paragraph.

use claudia_odf::{ContentControl, Link, Mark, MarkContent, Note, NoteCitation, ParagraphItem, Ruby, Spaces, Span};
use claudia_office::{LossEffect, LossKind, ReadError};

use super::blocks::OdtText;
use super::fields::FORM_FIELD;
use super::parts::NoteToPlace;
use crate::let_go::{LetGo, let_go};
use crate::words_look::WordsLook;

impl OdtText<'_, '_, '_> {
    pub(super) fn items(&mut self, items: Vec<ParagraphItem>) -> Result<(), ReadError> {
        items.into_iter().try_for_each(|item| self.item(item))
    }

    pub(super) fn item(&mut self, item: ParagraphItem) -> Result<(), ReadError> {
        // What a number of a page reads now is no word of its line.
        let with_number = self.number_of(&item).map(|(number, is_plain)| {
            let mut line = self.draft.number_line.clone();
            line.number(number, is_plain);
            line
        });
        let shown = self.words.of(&item);
        self.show(shown);
        if let Some(line) = with_number {
            self.draft.number_line = line;
        }
        self.beside_words(item)
    }

    /// Everything that `item` is beside its words.
    fn beside_words(&mut self, item: ParagraphItem) -> Result<(), ReadError> {
        match item {
            ParagraphItem::Text(text) => {
                let_go(LetGo::ItsWordsAreInTheText, text);
                Ok(())
            }
            ParagraphItem::Spaces(Spaces { count, unread }) => {
                let_go(LetGo::ItsWordsAreInTheText, count);
                self.all_unread(unread)
            }
            ParagraphItem::Tab(sign) | ParagraphItem::LineBreak(sign) => {
                self.sign_beside(LetGo::ItsWordsAreInTheText, sign)
            }
            ParagraphItem::SoftPageBreak(sign) => self.sign_beside(LetGo::ForThePrograms, sign),
            ParagraphItem::Span(span) => self.span(span),
            // What programs know of the words, nobody sees.
            ParagraphItem::Meta(Span { style, items, unread }) => {
                let_go(LetGo::NobodySeesIt, style);
                self.beside(LetGo::NobodySeesIt, unread)?;
                self.items(items)
            }
            ParagraphItem::MetaField(field) => self.meta_field(field),
            ParagraphItem::Link(link) => self.link(link),
            ParagraphItem::Number(number) => {
                let_go(LetGo::AskedForTheLook, number);
                Ok(())
            }
            ParagraphItem::Note(note) => self.note(*note),
            ParagraphItem::Annotation(annotation) => {
                self.comment(*annotation);
                Ok(())
            }
            ParagraphItem::AnnotationEnd(mark) => {
                let_go(LetGo::ReportedWithTheWhole, mark);
                Ok(())
            }
            ParagraphItem::Ruby(ruby) => self.ruby(*ruby),
            ParagraphItem::Mark(mark) => self.mark(mark),
            // `ShownWords` was given each as an item.
            ParagraphItem::Change(mark) | ParagraphItem::ChangeStart(mark) => {
                self.tell_change(&mark);
                self.mark_beside(mark)
            }
            ParagraphItem::ChangeEnd(mark) => self.mark_beside(mark),
            ParagraphItem::Field(field) => self.field(field),
            ParagraphItem::TextInput(field)
            | ParagraphItem::Placeholder(field)
            // As Word's `MACROBUTTON`: a place to click.
            | ParagraphItem::ExecuteMacro(field) => {
                self.tell_field(FORM_FIELD, true);
                self.field_beside(field)
            }
            ParagraphItem::DropDown(list) => self.drop_down(list),
            ParagraphItem::HiddenText(field) => self.hidden_text(field),
            ParagraphItem::HiddenParagraph(field) => self.hidden_paragraph(field),
            ParagraphItem::Script(script) => self.script(script),
            ParagraphItem::FieldMark(mark) => self.field_mark(mark),
            ParagraphItem::FieldMarkStart(mark) => {
                self.begin_field_of_word(&mark);
                self.field_mark_beside(mark)
            }
            ParagraphItem::FieldMarkSeparator(sign) => self.sign_beside(LetGo::ReportedWithTheWhole, sign),
            ParagraphItem::FieldMarkEnd(sign) => {
                self.end_field_of_word();
                self.sign_beside(LetGo::ReportedWithTheWhole, sign)
            }
            ParagraphItem::ContentControl(control) => self.content_control(control),
            ParagraphItem::Shape(shape) => self.shape(shape),
            ParagraphItem::Unread(unread) => self.unread(unread),
        }
    }

    fn span(&mut self, span: Span) -> Result<(), ReadError> {
        let look = self.look_within(&span);
        let Span { style, items, unread } = span;
        let_go(LetGo::AskedForTheLook, style);
        let around = std::mem::replace(&mut self.look, look);
        let read = self.all_unread(unread).and_then(|()| self.items(items));
        self.look = around;
        read
    }

    /// How words in `span` look, which stands at the place at hand.
    fn look_within(&self, span: &Span) -> WordsLook {
        let rules = &self.context.rules;
        let font = rules.font_of_span(span).map(str::to_owned);
        WordsLook {
            is_special: self.look.is_special || rules.span_has_look(span),
            is_hidden: rules.span_hides(span).unwrap_or(self.look.is_hidden),
            font: font.or_else(|| self.look.font.clone()),
            may_have_another_font: false,
        }
    }

    /// A link: its words come in. One in a table of contents belongs to that.
    fn link(&mut self, link: Link) -> Result<(), ReadError> {
        let Link {
            href,
            style,
            items,
            unread,
        } = link;
        let_go(LetGo::ReportedWithTheWhole, href);
        // Programs give links a style, such as blue and underlined. It is on the link itself, and not on a span in it.
        let look = self.look_within(&Span {
            style,
            ..Span::default()
        });
        let around = std::mem::replace(&mut self.look, look);
        if self.links == 0 && !self.fields.is_any_open() {
            self.lose(LossKind::Link, LossEffect::Changed);
        }
        self.links += 1;
        let read = self
            .beside(LetGo::ReportedWithTheWhole, unread)
            .and_then(|()| self.items(items));
        self.links -= 1;
        self.look = around;
        read
    }

    /// Words with others above them that say how they are read. Those follow in brackets.
    fn ruby(&mut self, ruby: Ruby) -> Result<(), ReadError> {
        let Ruby { base, reading, unread } = ruby;
        self.lose(LossKind::TextLook, LossEffect::Changed);
        self.beside(LetGo::AskedForTheLook, unread)?;
        self.span(base.unwrap_or_default())?;
        let Some(reading) = reading else { return Ok(()) };
        if let Some(words) = reading.words.as_deref().filter(|words| !words.is_empty()) {
            self.show_other_words("(");
            self.show_other_words(words);
            self.show_other_words(")");
        }
        self.field_beside(reading)
    }

    /// The place where the text refers to a note. The words of the note come after the text.
    fn note(&mut self, note: Note) -> Result<(), ReadError> {
        let Note {
            class,
            citation,
            body,
            unread,
        } = note;
        let_go(LetGo::ReportedWithTheWhole, class);
        self.beside(LetGo::ReportedWithTheWhole, unread)?;
        if self.words.is_taken_out() {
            let_go(LetGo::TakenOutByAChange, (citation, body));
            return Ok(());
        }
        let NoteCitation { label, words, unread } = citation.unwrap_or_default();
        // The number, or the writer's own sign once more.
        let_go(LetGo::ReportedWithTheWhole, words);
        self.beside(LetGo::ReportedWithTheWhole, unread)?;
        self.lose(LossKind::Footnote, LossEffect::Changed);
        // Somebody wrote this sign, in place of a number. It stands in the text and before the note.
        if let Some(sign) = &label {
            self.show_own_sign(sign);
        }
        self.context.notes.push_back(NoteToPlace {
            body: body.unwrap_or_default(),
            own_sign: label,
            words: self.words.for_text_within(),
        });
        Ok(())
    }

    /// Something that marks a place. What an entry for an index says is seen in the index.
    fn mark(&mut self, mark: Mark) -> Result<(), ReadError> {
        match mark {
            Mark::Bookmark(content)
            | Mark::BookmarkStart(content)
            | Mark::BookmarkEnd(content)
            | Mark::Reference(content)
            | Mark::ReferenceStart(content)
            | Mark::ReferenceEnd(content)
            | Mark::Contents(content)
            | Mark::ContentsStart(content)
            | Mark::ContentsEnd(content)
            | Mark::Alphabetical(content)
            | Mark::AlphabeticalStart(content)
            | Mark::AlphabeticalEnd(content)
            | Mark::User(content)
            | Mark::UserStart(content)
            | Mark::UserEnd(content) => {
                let MarkContent { name, entry, unread } = content;
                let_go(LetGo::NobodySeesIt, (name, entry));
                self.beside(LetGo::NobodySeesIt, unread)
            }
            Mark::Unread(unread) => self.unread(unread),
        }
    }

    /// A content control. Most stand around ordinary words, and nobody sees them; one that somebody fills in is a form field.
    fn content_control(&mut self, control: ContentControl) -> Result<(), ReadError> {
        let ContentControl {
            title,
            is_placeholder,
            is_check_box,
            is_date,
            is_drop_down,
            is_combo_box,
            is_picture,
            items,
            unread,
        } = control;
        // The picture is told of as one.
        let_go(LetGo::ReportedWithTheWhole, is_picture);
        self.beside(LetGo::ReportedWithTheWhole, unread)?;
        let is_form_field = [is_placeholder, is_check_box, is_date, is_drop_down, is_combo_box].contains(&Some(true));
        if !is_form_field {
            let_go(LetGo::NobodySeesIt, title);
        } else if !self.words.is_taken_out() {
            match title {
                Some(title) => self.draft.lose_named(LossKind::FormField, LossEffect::Changed, &title),
                None => self.draft.lose(LossKind::FormField, LossEffect::Changed),
            }
        }
        self.items(items)
    }
}
