//! What texts, sheets and slides share: paragraphs with everything in their lines, lists, tables and shapes. Nothing here
//! knows which of the three it stands in.

mod block;
mod field;
mod form;
mod formula;
mod inside;
mod paragraph;
mod shape;
mod shown_words;
mod table;
mod tracked;

pub use block::{
    Block, Blocks, IndexContent, IndexKind, List, ListItem, ListPart, NumberedParagraph, Section, SectionDisplay,
    SectionSource,
};
pub use field::{
    CheckBoxMark, DropDown, DropDownEntry, Field, FieldDisplay, FieldMark, FieldParameter, FieldWords, HiddenParagraph,
    HiddenText,
};
pub use form::{ControlContent, ControlOption, Form, FormControl, FormItem, Forms};
pub use inside::{FoundInside, inside};
pub use paragraph::{
    Annotation, ContentControl, Link, Mark, MarkContent, Note, NoteCitation, NoteClass, Paragraph, ParagraphItem,
    PlainText, Ruby, Script, Sign, SpaceCount, Spaces, Span,
};
pub use shape::{
    ControlShape, DrawingLink, DrawnShape, EmbeddedObject, Frame, FrameItem, Group, GroupItem, Image, Shape, TextBox,
};
pub use shown_words::{Shown, ShownWords};
pub use table::{Cell, Row, RowItem, RowVisibility, Rows, Table, TableColumn, TableItem};
pub use tracked::{ChangeInfo, ChangeMark, ChangedRegion, Deletion, OtherChange, TrackedChanges};

pub(crate) use formula::formula_line;
pub(crate) use tracked::DeletionsOfPart;
