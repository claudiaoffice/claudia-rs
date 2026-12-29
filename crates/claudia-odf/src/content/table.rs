//! Tables. A sheet and a table in a text have the same rows and cells.

use claudia_office_package::{xml_choice, xml_type, xml_value};

use super::block::Block;
use super::paragraph::{ParagraphItem, Sign};
use crate::namespaces::{OFFICE, TABLE, TEXT};

xml_type! {
    /// A table, held whole. A sheet can have a million rows, so a type for sheets hands them out one after the other.
    pub struct Table {
        /// Its style, by its name.
        attribute style: String = TABLE "style-name",
        /// Its rows and columns, in order.
        ordered items: TableItem,
    }
}
xml_choice! {
    /// What a table is made of.
    pub enum TableItem {
        /// One or more columns. The words are in the rows.
        element Column(TableColumn) = TABLE "table-column",
        /// A row, which may stand for many.
        element Row(Row) = TABLE "table-row",
        /// Rows that are repeated at the top of every page.
        element HeaderRows(Rows) = TABLE "table-header-rows",
        /// Rows that belong together.
        element Rows(Rows) = TABLE "table-rows",
        /// Rows that can be folded away together.
        element RowGroup(Rows) = TABLE "table-row-group",
        /// Where a program last broke the pages.
        element SoftPageBreak(Sign) = TEXT "soft-page-break",
    }
}
xml_type! {
    /// Rows that belong together.
    pub struct Rows {
        /// Whether they are shown; they are, if it does not say.
        attribute display: bool = TABLE "display",
        /// Them, in order.
        ordered items: TableItem,
    }
}
xml_value! {
    /// Whether a row or a column is shown.
    pub enum RowVisibility {
        /// It is.
        Visible = "visible",
        /// Somebody hid it.
        Collapsed = "collapse",
        /// A filter hides it.
        Filtered = "filter",
    }
}
xml_type! {
    /// One or more columns.
    pub struct TableColumn {
        /// How many it stands for; one, if it does not say.
        attribute repeated: u32 = TABLE "number-columns-repeated",
        /// Whether they are shown.
        attribute visibility: RowVisibility = TABLE "visibility",
    }
}
xml_type! {
    /// A row.
    pub struct Row {
        /// Its style, by its name.
        attribute style: String = TABLE "style-name",
        /// How many rows like this one it stands for; one, if it does not say. An empty sheet has a row that stands for a
        /// million: whoever makes that many has to say how far to go.
        attribute repeated: u32 = TABLE "number-rows-repeated",
        /// Whether it is shown.
        attribute visibility: RowVisibility = TABLE "visibility",
        /// Its cells, in order.
        ordered items: RowItem,
    }
}
xml_choice! {
    /// What a row is made of.
    pub enum RowItem {
        /// A cell.
        element Cell(Cell) = TABLE "table-cell",
        /// A cell that lies under a larger one. Nobody sees what is in it.
        element CoveredCell(Cell) = TABLE "covered-table-cell",
    }
}
xml_type! {
    /// A cell.
    pub struct Cell {
        /// Its style, by its name.
        attribute style: String = TABLE "style-name",
        /// How many cells like this one, side by side, it stands for; one, if it does not say.
        attribute repeated: u32 = TABLE "number-columns-repeated",
        /// How many columns it is wide; one, if it does not say.
        attribute columns: u32 = TABLE "number-columns-spanned",
        /// How many rows it is high; one, if it does not say.
        attribute rows: u32 = TABLE "number-rows-spanned",
        /// How its value is worked out.
        attribute formula: String = TABLE "formula",
        /// What kind of value it has: `string`, `float`, `date`, …
        attribute value_type: String = OFFICE "value-type",
        /// Its value, when that is a number.
        attribute value: String = OFFICE "value",
        /// What a person sees in it, and drawings that belong to it.
        ordered items: Block,
    }
}

impl Row {
    /// How many rows it stands for, at least one.
    #[must_use]
    pub fn times(&self) -> u32 {
        self.repeated.unwrap_or(1).max(1)
    }

    /// Whether a tracked change took out all there was in it, so that the row is gone once all changes are accepted:
    /// `LibreOffice` leaves such a row with nothing but the marks. An empty row that nobody touched is none.
    #[must_use]
    pub fn is_taken_out(&self) -> bool {
        let mut marks = 0;
        let is_empty = self.items.iter().all(|item| match item {
            RowItem::Cell(cell) | RowItem::CoveredCell(cell) => cell.items.iter().all(|block| match block {
                Block::Paragraph(paragraph) | Block::Heading(paragraph) => paragraph.items.iter().all(|item| {
                    let is_mark = matches!(item, ParagraphItem::Change(_));
                    marks += usize::from(is_mark);
                    is_mark
                }),
                _ => false,
            }),
            RowItem::Unread(_) => false,
        });
        is_empty && marks > 0
    }
}

impl Cell {
    /// How many cells it stands for, at least one.
    #[must_use]
    pub fn times(&self) -> u32 {
        self.repeated.unwrap_or(1).max(1)
    }
}
