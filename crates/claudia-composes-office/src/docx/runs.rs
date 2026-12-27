//! Runs, and what else stands in the lines of a paragraph.

use claudia_docx::{
    Break, BreakKind, FieldCharacter, FieldCharacterKind, Fonts, FormField, InlineContentControl, Link, MarkedItems,
    NoteReference, ParagraphItem, Ruby, RubyWords, Run, RunItem, RunProperties, Shown, Sign, SimpleField, Symbol, Text,
    TrackedItems,
};
use claudia_office::{LossEffect, LossKind, ReadError};

use super::blocks::WordText;
use super::changes::ChangeKind;
use super::parts::NoteKey;
use super::signs::{UNREADABLE, is_sign_font, is_sign_number, shown_in};
use crate::let_go::{LetGo, let_go};

/// What the run at hand says of its words.
#[derive(Debug, Default)]
pub(super) struct RunLook {
    is_special: bool,
    is_hidden: bool,
    /// The font it names itself.
    font: Option<String>,
}

impl WordText<'_> {
    pub(super) fn paragraph_items(&mut self, items: Vec<ParagraphItem>) -> Result<(), ReadError> {
        items.into_iter().try_for_each(|item| self.paragraph_item(item))
    }

    pub(super) fn paragraph_item(&mut self, item: ParagraphItem) -> Result<(), ReadError> {
        match item {
            ParagraphItem::Run(run) => self.run(run),
            ParagraphItem::Link(link) => self.link(link),
            ParagraphItem::SimpleField(field) => self.simple_field(field),
            ParagraphItem::ContentControl(InlineContentControl {
                properties,
                content,
                unread,
            }) => {
                self.content_control(properties);
                self.all_unread(unread)?;
                self.marked_items(content.unwrap_or_default())
            }
            ParagraphItem::Inserted(change) => self.tracked_items(ChangeKind::PutIn, change),
            ParagraphItem::MovedTo(change) => self.tracked_items(ChangeKind::Moved, change),
            ParagraphItem::Deleted(change) => {
                self.removed_items(ChangeKind::TookOut, change);
                Ok(())
            }
            ParagraphItem::MovedFrom(change) => {
                self.removed_items(ChangeKind::Moved, change);
                Ok(())
            }
            ParagraphItem::SmartTag(marked)
            | ParagraphItem::CustomXml(marked)
            | ParagraphItem::Direction(marked)
            | ParagraphItem::ForcedDirection(marked) => self.marked_items(marked),
            ParagraphItem::Alternate(content) => {
                let items = self.taken(content)?;
                self.paragraph_items(items)
            }
            ParagraphItem::Unread(unread) => self.unread(unread),
        }
    }

    fn marked_items(&mut self, marked: MarkedItems) -> Result<(), ReadError> {
        let MarkedItems { items, unread } = marked;
        self.all_unread(unread)?;
        self.paragraph_items(items)
    }

    fn tracked_items(&mut self, kind: ChangeKind, change: TrackedItems) -> Result<(), ReadError> {
        let TrackedItems {
            id,
            author,
            date,
            items,
            unread,
        } = change;
        let_go(LetGo::ReportedWithTheWhole, id);
        self.change(kind, author, date);
        self.all_unread(unread)?;
        self.paragraph_items(items)
    }

    fn removed_items(&mut self, kind: ChangeKind, change: TrackedItems) {
        let TrackedItems {
            id,
            author,
            date,
            items,
            unread,
        } = change;
        let_go(LetGo::TakenOutByAChange, (id, items, unread));
        self.change(kind, author, date);
    }

    /// A link: its words come in. One in a table of contents belongs to that.
    fn link(&mut self, link: Link) -> Result<(), ReadError> {
        let Link {
            relationship,
            bookmark,
            items,
            unread,
        } = link;
        let_go(LetGo::ReportedWithTheWhole, (relationship, bookmark));
        if self.links == 0 && !self.fields.is_any_open() {
            self.draft.lose(LossKind::Link, LossEffect::Changed);
        }
        self.links += 1;
        self.all_unread(unread)?;
        let read = self.paragraph_items(items);
        self.links -= 1;
        read
    }

    fn simple_field(&mut self, field: SimpleField) -> Result<(), ReadError> {
        let SimpleField { code, items, unread } = field;
        self.fields.begin(self.draft.here());
        self.fields.add_code(&code.unwrap_or_default());
        self.all_unread(unread)?;
        self.paragraph_items(items)?;
        self.end_field();
        Ok(())
    }

    fn end_field(&mut self) {
        if let Some(words) = self.fields.words_in_code() {
            self.say_as_read(&words);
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

    fn run(&mut self, run: Run) -> Result<(), ReadError> {
        let mut look = RunLook {
            is_special: self.context.rules.run_has_look(&run),
            is_hidden: self.context.rules.hides(self.paragraph.properties.as_deref(), &run),
            font: None,
        };
        let Run {
            properties,
            items,
            unread,
        } = run;
        if let Some(properties) = properties {
            look.font = self.run_properties(*properties);
        }
        let around = std::mem::replace(&mut self.run, look);
        self.all_unread(unread)?;
        let read = items.into_iter().try_for_each(|item| self.run_item(item));
        self.run = around;
        read
    }

    /// Takes the properties of a run apart, and gives the font it names.
    fn run_properties(&mut self, properties: RunProperties) -> Option<String> {
        let RunProperties {
            inserted,
            deleted,
            moved_from,
            moved_to,
            style,
            fonts,
            no_proofing,
            hidden,
            languages,
            look_changed,
            unread,
        } = properties;
        let_go(LetGo::AskedForTheLook, (style, no_proofing, hidden, languages, unread));
        // Only the mark of a paragraph has these.
        let_go(LetGo::NobodySeesIt, (inserted, deleted, moved_from, moved_to));
        self.marked_change(ChangeKind::NewLook, look_changed);
        let Fonts { hint, unread } = fonts?;
        let_go(LetGo::AskedForTheLook, hint);
        unread
            .into_iter()
            .find(|font| ["ascii", "hAnsi"].contains(&font.name.local.as_str()))
            .map(|font| font.raw)
    }

    pub(super) fn run_item(&mut self, item: RunItem) -> Result<(), ReadError> {
        let words = match self.words.of(&item) {
            Shown::Words(words) => words.into_owned(),
            // The field around it works with them.
            Shown::UsedByField(words) => {
                let_go(LetGo::ReportedWithTheWhole, words);
                String::new()
            }
            Shown::NoWords => String::new(),
        };
        if ends_page(&item) {
            self.draft.end_page();
            self.draft.lose(LossKind::PageLayout, LossEffect::Changed);
        } else if let RunItem::Symbol(symbol) = &item {
            // One without a character has no words, and is something missing.
            if !words.is_empty() || symbol.character().is_none() {
                self.symbol(symbol);
            }
        } else {
            self.say(&words);
        }
        self.beside_words(item)
    }

    /// Everything that `item` is beside its words.
    fn beside_words(&mut self, item: RunItem) -> Result<(), ReadError> {
        match item {
            RunItem::Text(text) => self.said(text),
            RunItem::DeletedText(text) | RunItem::DeletedFieldCode(text) => {
                let_go(LetGo::TakenOutByAChange, text);
                Ok(())
            }
            RunItem::FieldCode(code) => {
                self.fields.add_code(code.value.as_deref().unwrap_or_default());
                self.said(code)
            }
            RunItem::FieldCharacter(character) => self.field_character(character),
            RunItem::Tab(Sign { unread })
            | RunItem::PositionedTab(Sign { unread })
            | RunItem::CarriageReturn(Sign { unread })
            | RunItem::NoBreakHyphen(Sign { unread })
            | RunItem::SoftHyphen(Sign { unread }) => self.all_unread(unread),
            RunItem::Break(Break { kind, unread }) => {
                let_go(LetGo::ItsWordsAreInTheText, kind);
                self.all_unread(unread)
            }
            RunItem::Symbol(Symbol { font, code, unread }) => {
                let_go(LetGo::ItsWordsAreInTheText, (font, code));
                self.all_unread(unread)
            }
            RunItem::FootnoteReference(note) => self.note(NoteKey::Footnote, note),
            RunItem::EndnoteReference(note) => self.note(NoteKey::Endnote, note),
            RunItem::CommentReference(comment) => {
                let_go(LetGo::ReportedWithTheWhole, comment);
                Ok(())
            }
            RunItem::OwnFootnoteNumber(Sign { unread }) | RunItem::OwnEndnoteNumber(Sign { unread }) => {
                self.follows_own_number = true;
                self.all_unread(unread)
            }
            RunItem::Ruby(ruby) => self.ruby(ruby),
            RunItem::Drawing(drawing) => self.drawing(drawing),
            RunItem::VmlDrawing(drawing) => self.vml_drawing(drawing),
            RunItem::EmbeddedObject(object) => self.embedded_object(object),
            RunItem::Alternate(content) => {
                let items = self.taken(content)?;
                items.into_iter().try_for_each(|item| self.run_item(item))
            }
            RunItem::Unread(unread) => self.unread(unread),
        }
    }

    /// What is left of characters that were already said, or were a field's code.
    fn said(&mut self, text: Text) -> Result<(), ReadError> {
        let Text { space, value, unread } = text;
        let_go(LetGo::ItsWordsAreInTheText, (space, value));
        self.all_unread(unread)
    }

    /// Adds `words` to the text, and tells what they lose: their look, that they were hidden, signs of their font.
    pub(super) fn say(&mut self, words: &str) {
        let is_special = self.run.is_special || self.paragraph.is_special;
        let font = self.run.font.take();
        let has_sign_font = font.as_deref().is_some_and(is_sign_font);
        // Without a font of its own, such a number is a sign only where a style may give it one. In a plain text it is a
        // character that somebody has typed.
        let has_unknown_font = font.is_none() && is_special;
        let is_sign = |character| has_sign_font || (has_unknown_font && is_sign_number(character));
        let words: String = words
            .chars()
            .map(|character| {
                if is_sign(character) {
                    self.sign(font.as_deref(), character)
                } else {
                    character
                }
            })
            .collect();
        self.run.font = font;
        self.say_as_read(&words);
    }

    /// Adds a sign that names its font itself.
    fn symbol(&mut self, symbol: &Symbol) {
        let font = symbol.font.as_deref();
        let character = symbol.character().unwrap_or(UNREADABLE);
        let is_sign = is_sign_number(character) || character == UNREADABLE || font.is_some_and(is_sign_font);
        let shown = if is_sign { self.sign(font, character) } else { character };
        self.say_as_read(shown.encode_utf8(&mut [0; 4]));
    }

    /// What `character` of the font `font` reads as. A loss if nobody knows.
    fn sign(&mut self, font: Option<&str>, character: char) -> char {
        let shown = shown_in(font, character).filter(|shown| *shown != UNREADABLE);
        if shown.is_none() {
            match font {
                Some(font) => self.draft.lose_named(LossKind::Symbol, LossEffect::Changed, font),
                None => self.draft.lose(LossKind::Symbol, LossEffect::Changed),
            }
        }
        shown.unwrap_or(UNREADABLE)
    }

    fn say_as_read(&mut self, words: &str) {
        let words = if self.follows_own_number {
            words.trim_start()
        } else {
            words
        };
        if words.is_empty() {
            return;
        }
        self.follows_own_number = false;
        self.draft.say(words);
        if words.trim().is_empty() {
            return;
        }
        self.fields.show_words();
        if self.run.is_special || self.paragraph.is_special {
            self.draft.lose(LossKind::TextLook, LossEffect::Changed);
        }
        if self.run.is_hidden && !self.was_hidden {
            self.draft.lose(LossKind::HiddenText, LossEffect::Changed);
        }
        self.was_hidden = self.run.is_hidden;
    }

    fn field_character(&mut self, character: FieldCharacter) -> Result<(), ReadError> {
        let FieldCharacter {
            kind,
            form_field,
            unread,
        } = character;
        match kind {
            Some(FieldCharacterKind::Begin) => self.fields.begin(self.draft.here()),
            Some(FieldCharacterKind::End) => self.end_field(),
            Some(FieldCharacterKind::Separate) | None => {}
        }
        if let Some(form_field) = form_field {
            self.form_field(*form_field);
        }
        self.all_unread(unread)
    }

    /// What a person fills in is the field's result, but for a box to tick, which has no words.
    fn form_field(&mut self, form_field: FormField) {
        let FormField {
            name,
            check_box,
            drop_down,
            text_input,
            unread,
        } = form_field;
        let_go(LetGo::ReportedWithTheWhole, (name, text_input, unread));
        let_go(LetGo::ItsWordsAreInTheText, drop_down);
        if let Some(check_box) = check_box {
            self.say_as_read(if check_box.is_checked() { "☒" } else { "☐" });
            let_go(LetGo::ItsWordsAreInTheText, check_box);
        }
    }

    /// The place where the text refers to a note. The words of the note come after the text.
    fn note(&mut self, key: fn(i64) -> NoteKey, reference: NoteReference) -> Result<(), ReadError> {
        let NoteReference {
            id,
            has_own_sign,
            unread,
        } = reference;
        let_go(LetGo::ItsWordsAreInTheText, has_own_sign);
        if let Some(note) = id.and_then(|id| self.context.notes.remove(&key(id))) {
            self.context.referred_to.push_back(note);
            self.draft.lose(LossKind::Footnote, LossEffect::Changed);
        }
        self.all_unread(unread)
    }

    /// Words with others above them that say how they are read. Those follow in brackets.
    fn ruby(&mut self, ruby: Ruby) -> Result<(), ReadError> {
        let Ruby { reading, base, unread } = ruby;
        self.draft.lose(LossKind::TextLook, LossEffect::Changed);
        self.all_unread(unread)?;
        self.ruby_words(base.unwrap_or_default())?;
        if let Some(reading) = reading {
            self.say_as_read("(");
            self.ruby_words(reading)?;
            self.say_as_read(")");
        }
        Ok(())
    }

    fn ruby_words(&mut self, words: RubyWords) -> Result<(), ReadError> {
        let RubyWords { items, unread } = words;
        self.all_unread(unread)?;
        self.paragraph_items(items)
    }
}

/// Whether a page or a column ends here.
fn ends_page(item: &RunItem) -> bool {
    if let RunItem::Break(line_end) = item {
        matches!(line_end.kind, Some(BreakKind::Page | BreakKind::Column))
    } else {
        false
    }
}
