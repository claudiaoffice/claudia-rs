//! What a text, a cell or a box is made of from top to bottom.

use claudia_office_package::{xml_choice, xml_type, xml_value};

use super::field::FieldWords;
use super::form::Forms;
use super::paragraph::{Annotation, Paragraph, Sign};
use super::shape::Shape;
use super::table::Table;
use super::tracked::{ChangeMark, TrackedChanges};
use crate::namespaces::{OFFICE, TABLE, TEXT, XLINK};

xml_choice! {
    /// A paragraph, a table, or something around some of them.
    pub enum Block {
        /// A paragraph.
        element Paragraph(Paragraph) = TEXT "p",
        /// A heading.
        element Heading(Paragraph) = TEXT "h",
        /// A list.
        element List(List) = TEXT "list",
        /// A paragraph with a number that belongs to no list.
        element NumberedParagraph(NumberedParagraph) = TEXT "numbered-paragraph",
        /// A section: paragraphs with columns, a background or a condition of their own.
        element Section(Section) = TEXT "section",
        /// A table of contents or another index.
        any Index(IndexKind),
        /// The heading of an index, within it.
        element IndexTitle(Section) = TEXT "index-title",
        /// A table.
        element Table(Table) = TABLE "table",
        /// A comment on a cell of a sheet.
        element Annotation(Box<Annotation>) = OFFICE "annotation",
        /// A drawing that stands on a page and not in a line.
        any Shape(Shape),
        /// The fields of forms, whose places are [`Shape::Control`](crate::Shape). They stand before the paragraphs.
        element Forms(Forms) = OFFICE "forms",
        /// All tracked changes, with what was deleted. It stands before the paragraphs, in a header or a footer too.
        element TrackedChanges(TrackedChanges) = TEXT "tracked-changes",
        /// Where a tracked change took out something between two paragraphs.
        element Change(ChangeMark) = TEXT "change",
        /// Where a tracked change begins between two paragraphs.
        element ChangeStart(ChangeMark) = TEXT "change-start",
        /// Where it ends.
        element ChangeEnd(ChangeMark) = TEXT "change-end",
        /// Where a program last broke the pages.
        element SoftPageBreak(Sign) = TEXT "soft-page-break",
    }
}
xml_type! {
    /// Paragraphs, tables and the like.
    pub struct Blocks {
        /// Them, in order.
        ordered items: Block,
    }
}
xml_type! {
    /// A list. Its numbers or dots are a matter of its style.
    pub struct List {
        /// Its style, by its name.
        attribute style: String = TEXT "style-name",
        /// What it is made of, in order.
        ordered items: ListPart,
    }
}
xml_choice! {
    /// What a list is made of.
    pub enum ListPart {
        /// An item.
        element Item(ListItem) = TEXT "list-item",
        /// Paragraphs of the list that have no number.
        element Header(ListItem) = TEXT "list-header",
    }
}
xml_type! {
    /// An item of a list.
    pub struct ListItem {
        /// Its number, as a program last wrote it.
        child number: FieldWords = TEXT "number",
        /// Its paragraphs, and the lists within it.
        ordered items: Block,
    }
}
xml_type! {
    /// A paragraph with a number that belongs to no list.
    pub struct NumberedParagraph {
        /// Its number, as a program last wrote it.
        child number: FieldWords = TEXT "number",
        /// The paragraph or the heading.
        ordered items: Block,
    }
}
xml_value! {
    /// Whether a section is shown.
    pub enum SectionDisplay {
        /// It is.
        Shown = "true",
        /// It is not.
        Hidden = "none",
        /// It is hidden while its condition holds.
        Condition = "condition",
    }
}
xml_type! {
    /// A section.
    pub struct Section {
        /// Its style, by its name.
        attribute style: String = TEXT "style-name",
        /// Its name.
        attribute name: String = TEXT "name",
        /// Whether it is shown.
        attribute display: SectionDisplay = TEXT "display",
        /// While this holds, it is hidden.
        attribute condition: String = TEXT "condition",
        /// Whether the condition held when the file was saved.
        attribute is_hidden: bool = TEXT "is-hidden",
        /// The file whose words stand here, as they were when a program last looked. Nobody looks here.
        child source: SectionSource = TEXT "section-source",
        /// What is in it.
        ordered items: Block,
    }
}

impl Section {
    /// Whether nobody saw it when the file was saved. A condition is not worked out here: the file says how it was.
    #[must_use]
    pub fn hides(&self) -> bool {
        match self.display {
            Some(SectionDisplay::Hidden) => true,
            Some(SectionDisplay::Condition) => self.is_hidden == Some(true),
            Some(SectionDisplay::Shown) | None => false,
        }
    }
}

xml_type! {
    /// The file, or a part of one, whose words stand in a section.
    pub struct SectionSource {
        /// Where it is.
        attribute href: String = XLINK "href",
    }
}
xml_choice! {
    /// A table of contents or another index.
    pub enum IndexKind {
        /// A table of contents.
        element Contents(IndexContent) = TEXT "table-of-content",
        /// A list of the pictures.
        element Illustrations(IndexContent) = TEXT "illustration-index",
        /// A list of the tables.
        element Tables(IndexContent) = TEXT "table-index",
        /// A list of the formulas, charts and the like.
        element Objects(IndexContent) = TEXT "object-index",
        /// An index of the writer's own.
        element User(IndexContent) = TEXT "user-index",
        /// An index of words.
        element Alphabetical(IndexContent) = TEXT "alphabetical-index",
        /// A list of books.
        element Bibliography(IndexContent) = TEXT "bibliography",
    }
}
xml_type! {
    /// An index as a program last made it. How it is made is `unread`; the words in that are no words of the text.
    pub struct IndexContent {
        /// Its style, by its name.
        attribute style: String = TEXT "style-name",
        /// Its paragraphs, the title among them.
        child body: Blocks = TEXT "index-body",
    }
}

impl IndexKind {
    /// What it reads now, whichever index it is.
    #[must_use]
    pub fn into_content(self) -> Option<IndexContent> {
        match self {
            Self::Contents(content)
            | Self::Illustrations(content)
            | Self::Tables(content)
            | Self::Objects(content)
            | Self::User(content)
            | Self::Alphabetical(content)
            | Self::Bibliography(content) => Some(content),
            // No list reads something unknown as one of these.
            Self::Unread(_) => None,
        }
    }
}
