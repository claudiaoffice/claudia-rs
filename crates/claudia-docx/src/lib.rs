//! Word files (docx) as typed values.
//!
//! [`WordFile::open`] opens a file, and [`WordFile::parts`] gives its text, notes, comments, headers and footers, each to be
//! read one paragraph, table or note after the other. The values speak Word's own words and say what the file says:
//! a run, a tracked change, a field. Three things know what Word makes of them:
//!
//! - [`ShownWords`] says which words a person sees, across fields;
//! - [`inside`] finds the words in something this library does not know, text boxes among them, and [`names_inside`] says
//!   what it is made of;
//! - [`StyleRules`] says whether words look special, and whether they are hidden.
//!
//! Whatever is not declared is [`Unread`](claudia_office_package::Unread) in the value it was found in, or in
//! [`WordFile::unread`] for whole parts and relationships. Nothing else is left out.
//!
//! [`write_word_file`] writes a new file.
//!
//! ```
//! use claudia_docx::{Block, NewPages, Paragraph, WordFile, WordPart, write_word_file};
//! use claudia_office_package::ReadLimits;
//! use std::io::Cursor;
//!
//! let paragraph = Block::Paragraph(Paragraph::of_words("Dear Ben,"));
//! let bytes = write_word_file(Cursor::new(Vec::new()), [paragraph.clone()], NewPages::default())?.into_inner();
//!
//! let file = WordFile::open(&bytes, ReadLimits::default())?;
//! for part in file.parts() {
//!     if let WordPart::Body(body) = part {
//!         let mut body = body.read()?;
//!         assert_eq!(body.next_block()?, Some(paragraph.clone()));
//!         assert_eq!(body.next_block()?, None);
//!         body.finish()?;
//!     }
//! }
//! assert!(file.unread().is_empty());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod block;
mod drawing;
mod error;
mod formula;
mod inside;
mod namespaces;
mod page_length;
mod paragraph;
mod parts;
mod properties;
mod run;
mod settings;
mod shown_words;
mod styles;
mod word_file;
mod writer;

pub use block::{
    Block, BlockContentControl, Blocks, Cell, CellContentControl, CellProperties, Cells, EmbeddedDocument, Row,
    RowContentControl, RowItem, RowProperties, Rows, Table, TableItem, TrackedBlocks,
};
pub use drawing::{Drawing, DrawingFrame, DrawingItem, Graphic, GraphicData, VmlDrawing};
pub use error::OpenError;
pub use inside::{FoundInside, inside, names_inside};
pub use namespaces::{NAMESPACES, W};
pub use page_length::PageLength;
pub use paragraph::{
    ContentControlProperties, InlineContentControl, Link, MarkedItems, Paragraph, ParagraphItem, SimpleField,
    TrackedItems,
};
pub use parts::{
    Body, Comment, Comments, CommentsItem, Document, DocumentItem, HeaderOrFooter, Note, NoteKind, Notes, NotesItem,
    PartRoot,
};
pub use properties::{
    Alignment, Fonts, HeaderReference, Languages, NamedValue, PageMargins, PageNumbering, PageSize, PaperOrientation,
    ParagraphAlignment, ParagraphProperties, RunProperties, SectionColumns, SectionProperties, Toggle, TrackedMark,
};
pub use run::{
    Break, BreakKind, CheckBox, CommentReference, DropDown, FieldCharacter, FieldCharacterKind, FormField,
    NoteReference, Number, Ruby, RubyWords, Run, RunItem, Sign, Symbol, Text, TextInput,
};
pub use settings::Settings;
pub use shown_words::{Shown, ShownWords};
pub use styles::{Style, StyleKind, StyleRules, Styles};
pub use word_file::{BodyEnd, BodyPart, BodyReader, PartReader, PartToRead, WordFile, WordPart};
pub use writer::{NewPages, complex_field, write_word_file};
