//! Tables: their words come in cell by cell and row by row.

use claudia_odf::{Cell, Row, RowItem, RowVisibility, Rows, Table, TableColumn, TableItem};
use claudia_office::{LossEffect, LossKind, ReadError};

use super::blocks::OdtText;
use crate::let_go::{LetGo, let_go};

fn hides(visibility: Option<RowVisibility>) -> bool {
    matches!(visibility, Some(RowVisibility::Collapsed | RowVisibility::Filtered))
}

impl OdtText<'_, '_, '_> {
    /// A table. A deletion may begin before it and end in it or after it, so all of it is gone through, whether it was taken out
    /// or not.
    pub(super) fn table(&mut self, table: Table) -> Result<(), ReadError> {
        let is_at_start = std::mem::take(&mut self.is_at_start);
        let rules = &self.context.rules;
        let breaks_page = (!is_at_start && rules.table_begins_page(&table)) || rules.table_ends_page(&table);
        self.context
            .pages
            .begin(rules.table_master_page_of(&table), None, is_at_start);
        let Table { style, items, unread } = table;
        let_go(LetGo::ReportedWithTheWhole, style);
        let was_out = self.words.is_taken_out();
        if !was_out {
            // Nothing before a table goes on in it.
            self.draft.end_open_paragraph()?;
            if breaks_page {
                self.draft.lose(LossKind::PageLayout, LossEffect::Changed);
            }
        }
        let (start, said) = (self.draft.here(), self.draft.said());
        self.beside(LetGo::ReportedWithTheWhole, unread)?;
        self.rows(items)?;
        // One that was taken out whole is a tracked change, and no table.
        let is_left_in_part = self.draft.said() > said;
        if !was_out || is_left_in_part {
            self.draft.lose_at(start, LossKind::Table, LossEffect::Changed);
        }
        Ok(())
    }

    fn rows(&mut self, items: Vec<TableItem>) -> Result<(), ReadError> {
        for item in items {
            match item {
                TableItem::Column(TableColumn {
                    repeated,
                    visibility,
                    unread,
                }) => {
                    // Its words are in the rows, and nobody saw them.
                    if hides(visibility) {
                        self.lose(LossKind::HiddenText, LossEffect::Changed);
                    }
                    let_go(LetGo::ReportedWithTheWhole, repeated);
                    self.beside(LetGo::ReportedWithTheWhole, unread)?;
                }
                TableItem::Row(row) => {
                    let times = row.times();
                    self.as_often_as_shown(times, row, Self::row)?;
                }
                TableItem::HeaderRows(rows) | TableItem::Rows(rows) | TableItem::RowGroup(rows) => {
                    let Rows { display, items, unread } = rows;
                    self.beside(LetGo::ReportedWithTheWhole, unread)?;
                    self.hidden_if(display == Some(false), |text| text.rows(items))?;
                }
                TableItem::SoftPageBreak(sign) => self.sign_beside(LetGo::ForThePrograms, sign)?,
                TableItem::Unread(unread) => self.unread_between(unread)?,
            }
        }
        Ok(())
    }

    fn row(&mut self, row: Row) -> Result<(), ReadError> {
        let Row {
            style,
            repeated,
            visibility,
            items,
            unread,
        } = row;
        let_go(LetGo::ReportedWithTheWhole, (style, repeated));
        self.beside(LetGo::ReportedWithTheWhole, unread)?;
        self.hidden_if(hides(visibility), |text| {
            items.into_iter().try_for_each(|item| match item {
                RowItem::Cell(cell) => {
                    let times = cell.times();
                    text.as_often_as_shown(times, cell, Self::cell)
                }
                RowItem::CoveredCell(cell) => text.covered_cell(cell),
                RowItem::Unread(unread) => text.unread_between(unread),
            })
        })
    }

    /// Reads something that stands for `times` ones like it. A few bytes can say a number without end, so nothing is read again
    /// that had no words, and whoever waits can stop it.
    fn as_often_as_shown<T: Clone>(
        &mut self,
        times: u32,
        it: T,
        read: impl Fn(&mut Self, T) -> Result<(), ReadError>,
    ) -> Result<(), ReadError> {
        for _ in 1..times {
            self.context.stop.check()?;
            let before = self.draft.here();
            read(self, it.clone())?;
            if self.draft.here() == before {
                return Ok(());
            }
        }
        read(self, it)
    }

    /// A cell: its paragraphs, or nothing when it is empty.
    fn cell(&mut self, cell: Cell) -> Result<(), ReadError> {
        let was_out = self.words.is_taken_out();
        let start = self.draft.here();
        let blocks = self.blocks_of_cell(cell)?;
        self.blocks(blocks)?;
        // The last paragraph of a cell ends with it, whatever a tracked change says. But where all of the cell was taken out, a
        // paragraph before the table may go on after it.
        if !(was_out && self.words.is_taken_out()) {
            self.draft.end_open_paragraph()?;
        }
        self.draft.drop_blank_since(start);
        Ok(())
    }

    /// A cell that lies under a larger one. Nobody saw what is in it.
    fn covered_cell(&mut self, cell: Cell) -> Result<(), ReadError> {
        if self.words.is_taken_out() {
            let_go(LetGo::TakenOutByAChange, cell);
            return Ok(());
        }
        let blocks = self.blocks_of_cell(cell)?;
        let mut words = self.hidden_if(true, |text| text.text_within(blocks))?;
        words.drop_blank_since(0);
        self.draft.append(words)
    }

    /// Takes a cell apart, and gives what stands in it. Of a value that is worked out, the words are what it comes to.
    fn blocks_of_cell(&mut self, cell: Cell) -> Result<Vec<claudia_odf::Block>, ReadError> {
        let Cell {
            style,
            repeated,
            columns,
            rows,
            formula,
            value_type,
            value,
            items,
            unread,
        } = cell;
        let_go(LetGo::ReportedWithTheWhole, (style, repeated, columns, rows));
        let_go(LetGo::ReportedWithTheWhole, (formula, value_type, value));
        self.beside(LetGo::ReportedWithTheWhole, unread)?;
        Ok(items)
    }
}
