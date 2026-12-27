//! What a text is made of from top to bottom: paragraphs and tables.

use claudia_office_package::{Namespace, xml_choice, xml_type};
use claudia_ooxml::namespaces::{MC, R};
use claudia_ooxml::{AlternateContent, AlternateItem};

use crate::namespaces::{UNDERSTOOD, W};
use crate::paragraph::{ContentControlProperties, Paragraph};
use crate::properties::{Toggle, TrackedMark};

xml_choice! {
    /// A paragraph, a table, or something around some of them.
    pub enum Block {
        /// A paragraph.
        element Paragraph(Paragraph) = W "p",
        /// A table.
        element Table(Table) = W "tbl",
        /// A content control around paragraphs and tables.
        element ContentControl(BlockContentControl) = W "sdt",
        /// Paragraphs and tables that belong to data of another program.
        element CustomXml(Blocks) = W "customXml",
        /// Something that a tracked change put in.
        element Inserted(TrackedBlocks) = W "ins",
        /// Something that a tracked change took out.
        element Deleted(TrackedBlocks) = W "del",
        /// Something that was moved away from here.
        element MovedFrom(TrackedBlocks) = W "moveFrom",
        /// Something that was moved to here.
        element MovedTo(TrackedBlocks) = W "moveTo",
        /// The place of a whole document of any format in another part. Its words are there, and nobody reads them.
        element EmbeddedDocument(EmbeddedDocument) = W "altChunk",
        /// The same in several forms, of which one counts.
        element Alternate(AlternateContent<Block>) = MC "AlternateContent",
    }
}

impl AlternateItem for Block {
    const UNDERSTOOD: &'static [Namespace] = UNDERSTOOD;
}

xml_type! {
    /// Paragraphs and tables.
    pub struct Blocks {
        /// Them, in order.
        ordered items: Block,
    }
}
xml_type! {
    /// What a tracked change between paragraphs is about. Runs without a paragraph are `Unread` among the blocks.
    pub struct TrackedBlocks {
        /// Its number among the changes.
        attribute id: String = W "id",
        /// Who made it.
        attribute author: String = W "author",
        /// When, as `2026-12-27T09:00:00Z`.
        attribute date: String = W "date",
        /// What was put in or taken out.
        ordered items: Block,
    }
}
xml_type! {
    /// The place of a whole document of any format.
    pub struct EmbeddedDocument {
        /// The relationship to the part that has it.
        attribute relationship: String = R "id",
    }
}
xml_type! {
    /// A content control around paragraphs and tables.
    pub struct BlockContentControl {
        /// What it is.
        child properties: ContentControlProperties = W "sdtPr",
        /// What is in it.
        child content: Blocks = W "sdtContent",
    }
}

xml_type! {
    /// A table. How it looks and how wide its columns are is `Unread` among its rows, before the first.
    pub struct Table {
        /// Its rows, in order.
        ordered items: TableItem,
    }
}
xml_choice! {
    /// What a table is made of.
    pub enum TableItem {
        /// A row.
        element Row(Row) = W "tr",
        /// A content control around rows.
        element ContentControl(RowContentControl) = W "sdt",
        /// Rows that belong to data of another program.
        element CustomXml(Rows) = W "customXml",
        /// The same in several forms, of which one counts.
        element Alternate(AlternateContent<TableItem>) = MC "AlternateContent",
    }
}

impl AlternateItem for TableItem {
    const UNDERSTOOD: &'static [Namespace] = UNDERSTOOD;
}

xml_type! {
    /// Rows of a table.
    pub struct Rows {
        /// Them, in order.
        ordered items: TableItem,
    }
}
xml_type! {
    /// A content control around rows.
    pub struct RowContentControl {
        /// What it is.
        child properties: ContentControlProperties = W "sdtPr",
        /// What is in it.
        child content: Rows = W "sdtContent",
    }
}
xml_type! {
    /// A row of a table.
    pub struct Row {
        /// Its properties.
        child properties: Box<RowProperties> = W "trPr",
        /// Its cells, in order.
        ordered items: RowItem,
    }
}
xml_type! {
    /// The properties of a row.
    pub struct RowProperties {
        /// Whether it is hidden.
        child hidden: Toggle = W "hidden",
        /// A tracked change put it in.
        child inserted: TrackedMark = W "ins",
        /// A tracked change took it out.
        child deleted: TrackedMark = W "del",
    }
}
xml_choice! {
    /// What a row is made of.
    pub enum RowItem {
        /// A cell.
        element Cell(Cell) = W "tc",
        /// A content control around cells.
        element ContentControl(CellContentControl) = W "sdt",
        /// Cells that belong to data of another program.
        element CustomXml(Cells) = W "customXml",
        /// The same in several forms, of which one counts.
        element Alternate(AlternateContent<RowItem>) = MC "AlternateContent",
    }
}

impl AlternateItem for RowItem {
    const UNDERSTOOD: &'static [Namespace] = UNDERSTOOD;
}

xml_type! {
    /// Cells of a row.
    pub struct Cells {
        /// Them, in order.
        ordered items: RowItem,
    }
}
xml_type! {
    /// A content control around cells.
    pub struct CellContentControl {
        /// What it is.
        child properties: ContentControlProperties = W "sdtPr",
        /// What is in it.
        child content: Cells = W "sdtContent",
    }
}
xml_type! {
    /// A cell of a table.
    pub struct Cell {
        /// Its properties.
        child properties: Box<CellProperties> = W "tcPr",
        /// Its paragraphs and tables, in order.
        ordered items: Block,
    }
}
xml_type! {
    /// The properties of a cell.
    pub struct CellProperties {
        /// A tracked change put it in.
        child inserted: TrackedMark = W "cellIns",
        /// A tracked change took it out.
        child deleted: TrackedMark = W "cellDel",
    }
}

impl Row {
    /// Whether the row is gone once all tracked changes are accepted.
    #[must_use]
    pub fn is_removed(&self) -> bool {
        self.properties.as_ref().is_some_and(|row| row.deleted.is_some())
    }
}

impl Cell {
    /// Whether the cell is gone once all tracked changes are accepted.
    #[must_use]
    pub fn is_removed(&self) -> bool {
        self.properties.as_ref().is_some_and(|cell| cell.deleted.is_some())
    }
}
