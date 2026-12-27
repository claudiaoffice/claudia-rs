//! The parts of a Word file, each from its root element on.

use claudia_office_package::{Namespace, xml_choice, xml_type, xml_value};

use crate::block::Block;
use crate::namespaces::W;
use crate::properties::SectionProperties;

const XML: Namespace = Namespace::XML;

xml_type! {
    /// The main part: the body, and around it what is there for the whole document.
    pub struct Document {
        /// `preserve` when all spaces count, however the words say it.
        attribute space: String = XML "space",
    } streams DocumentItem {}
}
xml_choice! {
    /// What the main part holds.
    pub enum DocumentItem {
        /// The text.
        streamed Body(Body) = W "body",
    }
}
xml_type! {
    /// The text from its first paragraph to its last.
    pub struct Body {} streams Block {
        /// The pages of the last section, or of the only one.
        child section: SectionProperties = W "sectPr",
    }
}
xml_type! {
    /// A header or a footer.
    pub struct HeaderOrFooter {
        /// `preserve` when all spaces count.
        attribute space: String = XML "space",
    } streams Block {}
}
xml_type! {
    /// All footnotes, or all endnotes, in no order that counts: the text says where each belongs.
    pub struct Notes {
        /// `preserve` when all spaces count.
        attribute space: String = XML "space",
    } streams NotesItem {}
}
xml_choice! {
    /// What the part with the notes holds.
    pub enum NotesItem {
        /// A footnote.
        element Footnote(Note) = W "footnote",
        /// An endnote.
        element Endnote(Note) = W "endnote",
    }
}
xml_value! {
    /// What a note is.
    pub enum NoteKind {
        /// A note that somebody wrote.
        Normal = "normal",
        /// The line above the notes of a page. It is in every file with notes.
        Separator = "separator",
        /// The line above notes that began on another page.
        ContinuationSeparator = "continuationSeparator",
        /// What says that a note goes on on the next page.
        ContinuationNotice = "continuationNotice",
    }
}
xml_type! {
    /// A footnote or an endnote.
    pub struct Note {
        /// The number by which the text refers to it.
        attribute id: i64 = W "id",
        /// What it is; a note that somebody wrote, if it does not say.
        attribute kind: NoteKind = W "type",
        /// Its paragraphs, in order.
        ordered items: Block,
    }
}

impl Note {
    /// Whether somebody wrote it. The others are lines that Word draws.
    #[must_use]
    pub fn is_written(&self) -> bool {
        matches!(self.kind, None | Some(NoteKind::Normal))
    }
}

xml_type! {
    /// All comments.
    pub struct Comments {
        /// `preserve` when all spaces count.
        attribute space: String = XML "space",
    } streams CommentsItem {}
}
xml_choice! {
    /// What the part with the comments holds.
    pub enum CommentsItem {
        /// A comment.
        element Comment(Comment) = W "comment",
    }
}
xml_type! {
    /// A comment.
    pub struct Comment {
        /// The number by which the text refers to it.
        attribute id: i64 = W "id",
        /// Who wrote it.
        attribute author: String = W "author",
        /// The letters that stand for the author.
        attribute initials: String = W "initials",
        /// When, as `2026-12-27T09:00:00Z`.
        attribute date: String = W "date",
        /// Its paragraphs, in order.
        ordered items: Block,
    }
}

/// The root of a part, some of which say for all words in them whether spaces count.
pub trait PartRoot {
    /// Whether all spaces in the part count.
    fn keeps_spaces(&self) -> bool;
}

macro_rules! part_roots {
    ($($part:ident)*) => {$(
        impl PartRoot for $part {
            fn keeps_spaces(&self) -> bool {
                self.space.as_deref() == Some("preserve")
            }
        }
    )*};
}

part_roots!(Document HeaderOrFooter Notes Comments);
