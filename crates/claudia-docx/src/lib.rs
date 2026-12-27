//! Word files (docx) as typed values.
//!
//! The values speak Word's own words and say what the file says.

mod block;
mod drawing;
mod error;
mod namespaces;
mod paragraph;
mod parts;
mod properties;
mod run;
mod styles;

pub use block::{
    Block, BlockContentControl, Blocks, Cell, CellContentControl, CellProperties, Cells, EmbeddedDocument, Row,
    RowContentControl, RowItem, RowProperties, Rows, Table, TableItem, TrackedBlocks,
};
pub use drawing::{Drawing, DrawingFrame, DrawingItem, Graphic, GraphicData, VmlDrawing};
pub use error::OpenError;
pub use namespaces::{NAMESPACES, W};
pub use paragraph::{
    ContentControlProperties, InlineContentControl, Link, MarkedItems, Paragraph, ParagraphItem, SimpleField,
    TrackedItems,
};
pub use parts::{
    Body, Comment, Comments, CommentsItem, Document, DocumentItem, HeaderOrFooter, Note, NoteKind, Notes, NotesItem,
    PartRoot,
};
pub use properties::{
    Alignment, Fonts, HeaderReference, Languages, NamedValue, ParagraphAlignment, ParagraphProperties, RunProperties,
    SectionProperties, Toggle, TrackedMark,
};
pub use run::{
    Break, BreakKind, CheckBox, CommentReference, DropDown, FieldCharacter, FieldCharacterKind, FormField,
    NoteReference, Number, Ruby, RubyWords, Run, RunItem, Sign, Symbol, Text, TextInput,
};
pub use styles::{Style, StyleKind, Styles};
