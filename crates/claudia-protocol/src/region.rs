//! Where (D3008): what presence shows and a lock holds, by ids, never by positions.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ids::{ColumnId, ObjectId, RowId, SheetId, SlideId, StyleId, TableId};
use crate::text::{CharRange, ParagraphId};

/// A block of cells: the rows and the columns from one to another, both inclusive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cells {
    /// The sheet.
    pub sheet: SheetId,
    /// The first and the last row.
    pub rows: (RowId, RowId),
    /// The first and the last column.
    pub columns: (ColumnId, ColumnId),
}

/// Whole paragraphs, from one to another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Block {
    /// The first paragraph.
    pub from: ParagraphId,
    /// The last paragraph.
    pub to: ParagraphId,
}

/// Rows or columns of a table, or all of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TablePart {
    /// The table.
    pub table: TableId,
    /// Its rows; none: every row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<RowId>>,
    /// Its columns; none: every column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<ColumnId>>,
}

/// A part of a document, as presence shows it and a lock holds it (P2P design, decision 23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Region {
    /// Characters; a lock widens them to n words on each side (D11).
    Text(CharRange),
    /// Whole paragraphs, before a move.
    Block(Block),
    /// Objects.
    Objects(Vec<ObjectId>),
    /// A block of cells.
    Cells(Cells),
    /// A table, or rows or columns of it.
    Table(TablePart),
    /// A slide, before its removal.
    Slide(SlideId),
    /// A sheet, before its removal.
    Sheet(SheetId),
    /// A style, while its dialog or CSS editor is open.
    Style(StyleId),
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::text::CharId;

    #[test]
    fn a_region_is_an_object_with_one_key_that_says_what_it_is() {
        let text = Region::Text(CharRange {
            from: CharId("a".to_owned(), 0),
            to: CharId("a".to_owned(), 4),
        });
        assert_eq!(
            serde_json::to_value(&text).unwrap(),
            json!({"text": {"from": ["a", 0], "to": ["a", 4]}})
        );
        assert_eq!(
            serde_json::to_value(Region::Slide(SlideId("s1".to_owned()))).unwrap(),
            json!({"slide": "s1"})
        );
    }

    #[test]
    fn a_region_of_cells_names_rows_and_columns_by_id() {
        let cells: Region =
            serde_json::from_value(json!({"cells": {"sheet": "s", "rows": ["r1", "r9"], "columns": ["c1", "c2"]}}))
                .unwrap();
        assert_eq!(
            cells,
            Region::Cells(Cells {
                sheet: SheetId("s".to_owned()),
                rows: (RowId("r1".to_owned()), RowId("r9".to_owned())),
                columns: (ColumnId("c1".to_owned()), ColumnId("c2".to_owned())),
            })
        );
    }

    #[test]
    fn a_region_of_a_table_may_leave_out_rows_and_columns() {
        let table: Region = serde_json::from_value(json!({"table": {"table": "t1"}})).unwrap();
        assert_eq!(serde_json::to_value(&table).unwrap(), json!({"table": {"table": "t1"}}));
    }

    #[test]
    fn a_region_is_never_a_position() {
        assert!(serde_json::from_value::<Region>(json!({"offset": 4})).is_err());
        assert!(serde_json::from_value::<Region>(json!({"slide": "s1", "sheet": "s2"})).is_err());
    }
}
