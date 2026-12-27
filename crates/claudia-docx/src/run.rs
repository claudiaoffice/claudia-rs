//! Runs: words with one look, and what can stand among them.

use claudia_office_package::{Namespace, xml_choice, xml_type, xml_value};
use claudia_ooxml::namespaces::MC;
use claudia_ooxml::{AlternateContent, AlternateItem};

use crate::drawing::{Drawing, VmlDrawing};
use crate::namespaces::{UNDERSTOOD, W};
use crate::properties::{NamedValue, RunProperties, Toggle};

const XML: Namespace = Namespace::XML;

xml_type! {
    /// Words with one look.
    pub struct Run {
        /// Its properties.
        child properties: Box<RunProperties> = W "rPr",
        /// Its words and what stands among them, in order. [`ShownWords`](crate::ShownWords) says what a person sees of it.
        ordered items: RunItem,
    }
}
xml_choice! {
    /// What a run holds.
    pub enum RunItem {
        /// Words.
        element Text(Text) = W "t",
        /// Words that a tracked change took out.
        element DeletedText(Text) = W "delText",
        /// A piece of a field's code. Never words.
        element FieldCode(Text) = W "instrText",
        /// A piece of a field's code that a tracked change took out.
        element DeletedFieldCode(Text) = W "delInstrText",
        /// Where a field begins, where its result begins, and where it ends.
        element FieldCharacter(FieldCharacter) = W "fldChar",
        /// A tab.
        element Tab(Sign) = W "tab",
        /// A tab to a place given by the page, not by the tabs of the paragraph.
        element PositionedTab(Sign) = W "ptab",
        /// The end of a line, a column or a page.
        element Break(Break) = W "br",
        /// The end of a line, as old files have it.
        element CarriageReturn(Sign) = W "cr",
        /// A hyphen at which no line ends.
        element NoBreakHyphen(Sign) = W "noBreakHyphen",
        /// A place where a line may end with a hyphen, which is only seen there.
        element SoftHyphen(Sign) = W "softHyphen",
        /// A character of one font.
        element Symbol(Symbol) = W "sym",
        /// The number of a footnote, where the text refers to it.
        element FootnoteReference(NoteReference) = W "footnoteReference",
        /// The number of an endnote, where the text refers to it.
        element EndnoteReference(NoteReference) = W "endnoteReference",
        /// The end of the words that a comment is about.
        element CommentReference(CommentReference) = W "commentReference",
        /// In a footnote, its own number.
        element OwnFootnoteNumber(Sign) = W "footnoteRef",
        /// In an endnote, its own number.
        element OwnEndnoteNumber(Sign) = W "endnoteRef",
        /// Words with others above them that say how they are read.
        element Ruby(Ruby) = W "ruby",
        /// A picture, a shape or another drawing.
        element Drawing(Drawing) = W "drawing",
        /// A drawing as older files have it.
        element VmlDrawing(VmlDrawing) = W "pict",
        /// Something of another program, with a picture of it.
        element EmbeddedObject(VmlDrawing) = W "object",
        /// The same in several forms, of which one counts.
        element Alternate(AlternateContent<RunItem>) = MC "AlternateContent",
    }
}

impl AlternateItem for RunItem {
    const UNDERSTOOD: &'static [Namespace] = UNDERSTOOD;
}

xml_type! {
    /// Characters, as they are written. [`ShownWords`](crate::ShownWords) knows which spaces count.
    pub struct Text {
        /// `preserve` when spaces at the ends count.
        attribute space: String = XML "space",
        /// The characters.
        text value: String,
    }
}
xml_type! {
    /// Something that is all said with its name.
    pub struct Sign {}
}
xml_value! {
    /// What ends at a break.
    pub enum BreakKind {
        /// A line.
        Line = "textWrapping",
        /// A page.
        Page = "page",
        /// A column.
        Column = "column",
    }
}
xml_type! {
    /// The end of a line, a column or a page.
    pub struct Break {
        /// What ends; a line, if it does not say.
        attribute kind: BreakKind = W "type",
    }
}
xml_type! {
    /// A character of one font, which may show something else than others do.
    pub struct Symbol {
        /// The font.
        attribute font: String = W "font",
        /// The character's number in the font, in hexadecimal digits.
        attribute code: String = W "char",
    }
}

impl Symbol {
    /// The character. In fonts of signs, such as Wingdings, it is one between U+F000 and U+F0FF, which means nothing
    /// without the font.
    #[must_use]
    pub fn character(&self) -> Option<char> {
        let code = u32::from_str_radix(self.code.as_deref()?, 16).ok()?;
        char::from_u32(code).filter(|c| claudia_office_package::is_xml_character(*c))
    }
}

xml_type! {
    /// Where a text refers to a note.
    pub struct NoteReference {
        /// The number by which the note is found in its part, not the one that is shown.
        attribute id: i64 = W "id",
        /// Whether a sign of the writer's own stands there instead of a number.
        attribute has_own_sign: claudia_ooxml::OnOff = W "customMarkFollows",
    }
}
xml_type! {
    /// Where a text refers to a comment.
    pub struct CommentReference {
        /// The number of the comment.
        attribute id: i64 = W "id",
    }
}
xml_type! {
    /// Words, and above them how they are read.
    pub struct Ruby {
        /// How they are read.
        child reading: RubyWords = W "rt",
        /// The words.
        child base: RubyWords = W "rubyBase",
    }
}
xml_type! {
    /// One of the two lines of a [`Ruby`].
    pub struct RubyWords {
        /// What it holds.
        ordered items: crate::ParagraphItem,
    }
}
xml_value! {
    /// What a [`FieldCharacter`] stands for.
    pub enum FieldCharacterKind {
        /// The field begins, with its code.
        Begin = "begin",
        /// The code ends, and the result begins.
        Separate = "separate",
        /// The field ends.
        End = "end",
    }
}
xml_type! {
    /// A sign that divides the runs of a paragraph, or of several, into a field's code and its result.
    pub struct FieldCharacter {
        /// What it stands for.
        attribute kind: FieldCharacterKind = W "fldCharType",
        /// What a person can fill in, when the field is one of a form.
        child form_field: Box<FormField> = W "ffData",
    }
}
xml_type! {
    /// A field of a form as Word had them before content controls. What a person filled in is the field's result; only of a
    /// check box and of some lists it is here.
    pub struct FormField {
        /// Its name.
        child name: NamedValue = W "name",
        /// A box that is checked or not.
        child check_box: CheckBox = W "checkBox",
        /// A list of which one entry is chosen.
        child drop_down: DropDown = W "ddList",
        /// A line of text.
        child text_input: TextInput = W "textInput",
    }
}
xml_type! {
    /// A box that is checked or not.
    pub struct CheckBox {
        /// Whether it is checked at first.
        child default: Toggle = W "default",
        /// Whether it is checked now.
        child checked: Toggle = W "checked",
    }
}

impl CheckBox {
    /// Whether it is checked.
    #[must_use]
    pub fn is_checked(&self) -> bool {
        self.checked
            .as_ref()
            .or(self.default.as_ref())
            .is_some_and(Toggle::is_on)
    }
}

xml_type! {
    /// A list of which one entry is chosen.
    pub struct DropDown {
        /// The entry chosen now, counted from 0.
        child chosen: Number = W "result",
        /// The entry chosen at first.
        child default: Number = W "default",
        /// The entries.
        children entries: NamedValue = W "listEntry",
    }
}

impl DropDown {
    /// The words of the entry that is chosen: the first, if the list does not say.
    #[must_use]
    pub fn chosen_words(&self) -> Option<&str> {
        let chosen = self.chosen.as_ref().or(self.default.as_ref());
        let index = chosen.map_or(Some(0), |number| usize::try_from(number.value?).ok())?;
        self.entries.get(index)?.value.as_deref()
    }
}

xml_type! {
    /// A line of text that a person fills in.
    pub struct TextInput {
        /// What stands there at first.
        child default: NamedValue = W "default",
    }
}
xml_type! {
    /// A whole number.
    pub struct Number {
        /// The number.
        attribute value: i64 = W "val",
    }
}
