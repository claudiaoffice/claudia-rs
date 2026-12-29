//! Paragraphs and what stands in their lines.

use std::borrow::Cow;

use claudia_office_package::{XmlValue, xml_choice, xml_type, xml_value};

use super::block::{Block, Blocks};
use super::field::{DropDown, Field, FieldMark, FieldWords, HiddenParagraph, HiddenText};
use super::shape::Shape;
use super::tracked::ChangeMark;
use crate::namespaces::{DC, FIELD, LOEXT, META, OFFICE, SCRIPT, TEXT, XLINK};

xml_type! {
    /// A paragraph or a heading. It is the same in a text, in a cell of a sheet and in a shape on a slide.
    pub struct Paragraph {
        /// Its style, by its name. It can be one of the file's own or an automatic one of the part.
        attribute style: String = TEXT "style-name",
        /// Of a heading, its level from 1 on.
        attribute outline_level: u32 = TEXT "outline-level",
        /// Its words and what stands among them, in order. [`ShownWords`](crate::ShownWords) says what a person sees of
        /// them.
        ordered items: ParagraphItem,
    }
}

impl Paragraph {
    /// Whether a field in it hid it when the file was saved.
    #[must_use]
    pub fn is_hidden_by_a_field(&self) -> bool {
        any_hides(&self.items)
    }
}

fn any_hides(items: &[ParagraphItem]) -> bool {
    items.iter().any(|item| match item {
        ParagraphItem::HiddenParagraph(field) => field.is_hidden == Some(true),
        ParagraphItem::Span(span) | ParagraphItem::Meta(span) | ParagraphItem::MetaField(span) => {
            any_hides(&span.items)
        }
        ParagraphItem::Link(link) => any_hides(&link.items),
        ParagraphItem::ContentControl(control) => any_hides(&control.items),
        _ => false,
    })
}

xml_choice! {
    /// What stands in the lines of a paragraph.
    pub enum ParagraphItem {
        /// Characters, as they are written. Which blanks count is for [`ShownWords`](crate::ShownWords).
        text Text(String),
        /// Words with a look of their own.
        element Span(Span) = TEXT "span",
        /// Words that programs know more of. What they know is `unread`.
        element Meta(Span) = TEXT "meta",
        /// Words that a program worked out and keeps up to date.
        element MetaField(Span) = TEXT "meta-field",
        /// A link.
        element Link(Link) = TEXT "a",
        /// One or more spaces that all count.
        element Spaces(Spaces) = TEXT "s",
        /// A tab.
        element Tab(Sign) = TEXT "tab",
        /// The end of a line.
        element LineBreak(Sign) = TEXT "line-break",
        /// Where a program last broke the pages.
        element SoftPageBreak(Sign) = TEXT "soft-page-break",
        /// The number of a list or a chapter as a program last wrote it. The number itself is a matter of the style.
        element Number(FieldWords) = TEXT "number",
        /// A footnote or an endnote, with its words.
        element Note(Box<Note>) = TEXT "note",
        /// A comment, with its words.
        element Annotation(Box<Annotation>) = OFFICE "annotation",
        /// The end of the words that a comment is about.
        element AnnotationEnd(MarkContent) = OFFICE "annotation-end",
        /// Words with others above them that say how they are read.
        element Ruby(Box<Ruby>) = TEXT "ruby",
        /// Something that marks a place and that nobody sees.
        any Mark(Mark),
        /// Where a tracked change took something out. The words are in [`TrackedChanges`](crate::TrackedChanges).
        element Change(ChangeMark) = TEXT "change",
        /// Where a tracked change begins that a stretch of words went through.
        element ChangeStart(ChangeMark) = TEXT "change-start",
        /// Where it ends.
        element ChangeEnd(ChangeMark) = TEXT "change-end",
        /// Words that a program works out: a date, the number of a page.
        any Field(Field),
        /// A field of a form for words.
        element TextInput(FieldWords) = TEXT "text-input",
        /// A field of a form with a list to choose from.
        element DropDown(DropDown) = TEXT "drop-down",
        /// Words that ask a person to put something in their place.
        element Placeholder(FieldWords) = TEXT "placeholder",
        /// Words that are shown only under a condition.
        element HiddenText(HiddenText) = TEXT "hidden-text",
        /// Hides the paragraph it stands in under a condition.
        element HiddenParagraph(HiddenParagraph) = TEXT "hidden-paragraph",
        /// A small program. Its code is never words, and nothing here can run it.
        element Script(Script) = TEXT "script",
        /// Words that run a macro when somebody clicks on them.
        element ExecuteMacro(FieldWords) = TEXT "execute-macro",
        /// A field of Word's that has no words: a box to tick, a list to choose from.
        element FieldMark(FieldMark) = FIELD "fieldmark",
        /// Where a field of Word's begins.
        element FieldMarkStart(FieldMark) = FIELD "fieldmark-start",
        /// Where its code ends and its result begins. Older files have none: all of it is the result.
        element FieldMarkSeparator(Sign) = FIELD "fieldmark-separator",
        /// Where it ends.
        element FieldMarkEnd(Sign) = FIELD "fieldmark-end",
        /// A content control around words.
        element ContentControl(ContentControl) = LOEXT "content-control",
        /// A picture, a box or another drawing.
        any Shape(Shape),
    }
}

xml_type! {
    /// Words with a look of their own, or that belong together in another way.
    pub struct Span {
        /// Their style, by its name.
        attribute style: String = TEXT "style-name",
        /// The words, in order.
        ordered items: ParagraphItem,
    }
}
xml_type! {
    /// A link.
    pub struct Link {
        /// Where it leads: an address, or `#` and a place in this file. Nothing is ever fetched.
        attribute href: String = XLINK "href",
        /// The style of its words, by its name.
        attribute style: String = TEXT "style-name",
        /// Its words.
        ordered items: ParagraphItem,
    }
}
xml_type! {
    /// Something that is all said with its name.
    pub struct Sign {}
}
xml_type! {
    /// Spaces that all count.
    pub struct Spaces {
        /// How many; one, if it does not say.
        attribute count: SpaceCount = TEXT "c",
    }
}

/// How many spaces one element stands for: no more than [`SpaceCount::MOST`], as a few bytes could else ask for gigabytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaceCount(u16);

impl SpaceCount {
    /// The most that are read. `LibreOffice` has the same limit.
    pub const MOST: u16 = u16::MAX;

    pub(crate) fn of(count: u16) -> Self {
        Self(count)
    }
}

impl XmlValue for SpaceCount {
    fn from_xml(written: &str) -> Option<Self> {
        written.parse().ok().map(Self)
    }

    fn to_xml(&self) -> Cow<'_, str> {
        Cow::Owned(self.0.to_string())
    }
}

impl Spaces {
    /// How many spaces it stands for. A number that is none, or beyond [`SpaceCount::MOST`], is `unread`, and it is one.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count.map_or(1, |count| usize::from(count.0))
    }
}

xml_value! {
    /// Where a note stands.
    pub enum NoteClass {
        /// At the foot of its page.
        Footnote = "footnote",
        /// At the end of the text.
        Endnote = "endnote",
    }
}
xml_type! {
    /// A footnote or an endnote, where the text refers to it.
    pub struct Note {
        /// Which of the two.
        attribute class: NoteClass = TEXT "note-class",
        /// The number or the sign that is shown for it.
        child citation: NoteCitation = TEXT "note-citation",
        /// Its paragraphs. They are a text of their own ([`ShownWords::for_text_within`](crate::ShownWords::for_text_within)).
        child body: Blocks = TEXT "note-body",
    }
}
xml_type! {
    /// The number or the sign of a note.
    pub struct NoteCitation {
        /// The writer's own sign, when it is no number.
        attribute label: String = TEXT "label",
        /// What is shown.
        text words: String,
    }
}
xml_type! {
    /// A comment, where the words begin that it is about.
    pub struct Annotation {
        /// The name by which its end is found.
        attribute name: String = OFFICE "name",
        /// Who wrote it.
        child creator: PlainText = DC "creator",
        /// When.
        child date: PlainText = DC "date",
        /// The letters that stand for who wrote it.
        child initials: PlainText = META "creator-initials",
        /// Its paragraphs. They are no words of the text around it.
        ordered items: Block,
    }
}
xml_type! {
    /// Characters that are no words of the text: a name, a date, a title.
    pub struct PlainText {
        /// The characters.
        text value: String,
    }
}
xml_type! {
    /// Words, and above them how they are read.
    pub struct Ruby {
        /// The words.
        child base: Span = TEXT "ruby-base",
        /// How they are read.
        child reading: FieldWords = TEXT "ruby-text",
    }
}
xml_type! {
    /// A small program in the text.
    pub struct Script {
        /// Its language.
        attribute language: String = SCRIPT "language",
        /// Where it is, when it is not here.
        attribute href: String = XLINK "href",
        /// Its code.
        text code: String,
    }
}
xml_type! {
    /// A content control: words that a form asks for. Which kind of thing can be put in beside these is `unread`.
    pub struct ContentControl {
        /// Its title.
        attribute title: String = LOEXT "alias",
        /// Whether what is in it only asks a person to fill it in.
        attribute is_placeholder: bool = LOEXT "showing-place-holder",
        /// Whether it is a box to tick, whose sign is its words.
        attribute is_check_box: bool = LOEXT "checkbox",
        /// Whether a date is put in.
        attribute is_date: bool = LOEXT "date",
        /// Whether it is a list to choose from.
        attribute is_drop_down: bool = LOEXT "dropdown",
        /// Whether it is a list to choose from, in which something else can be written too.
        attribute is_combo_box: bool = LOEXT "combobox",
        /// Whether it stands for a picture.
        attribute is_picture: bool = LOEXT "picture",
        /// What is in it.
        ordered items: ParagraphItem,
    }
}

xml_type! {
    /// A place in a text, or one end of a stretch of it.
    pub struct MarkContent {
        /// Its name.
        attribute name: String = TEXT "name",
        /// Of an entry for an index, what the index says, when that is not what the text says. A person sees it there only.
        attribute entry: String = TEXT "string-value",
    }
}
xml_choice! {
    /// Something that marks a place and that nobody sees.
    pub enum Mark {
        /// A bookmark.
        element Bookmark(MarkContent) = TEXT "bookmark",
        /// Where the words of a bookmark begin.
        element BookmarkStart(MarkContent) = TEXT "bookmark-start",
        /// Where they end.
        element BookmarkEnd(MarkContent) = TEXT "bookmark-end",
        /// A place that fields refer to.
        element Reference(MarkContent) = TEXT "reference-mark",
        /// Where words begin that fields refer to.
        element ReferenceStart(MarkContent) = TEXT "reference-mark-start",
        /// Where they end.
        element ReferenceEnd(MarkContent) = TEXT "reference-mark-end",
        /// An entry for the table of contents.
        element Contents(MarkContent) = TEXT "toc-mark",
        /// Where the words of such an entry begin.
        element ContentsStart(MarkContent) = TEXT "toc-mark-start",
        /// Where they end.
        element ContentsEnd(MarkContent) = TEXT "toc-mark-end",
        /// An entry for the alphabetical index.
        element Alphabetical(MarkContent) = TEXT "alphabetical-index-mark",
        /// Where the words of such an entry begin.
        element AlphabeticalStart(MarkContent) = TEXT "alphabetical-index-mark-start",
        /// Where they end.
        element AlphabeticalEnd(MarkContent) = TEXT "alphabetical-index-mark-end",
        /// An entry for an index of the writer's own.
        element User(MarkContent) = TEXT "user-index-mark",
        /// Where the words of such an entry begin.
        element UserStart(MarkContent) = TEXT "user-index-mark-start",
        /// Where they end.
        element UserEnd(MarkContent) = TEXT "user-index-mark-end",
    }
}
