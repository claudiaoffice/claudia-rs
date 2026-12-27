//! Paragraphs and tables.

use claudia_docx::{
    Block, BlockContentControl, Blocks, Cell, CellContentControl, CellProperties, Cells, ContentControlProperties,
    EmbeddedDocument, Paragraph, ParagraphProperties, Row, RowContentControl, RowItem, RowProperties, Rows,
    RunProperties, SectionProperties, ShownWords, Table, TableItem, TrackedBlocks,
};
use claudia_office::{LossEffect, LossKind, ReadError};
use claudia_ooxml::AlternateContent;

use super::changes::ChangeKind;
use super::fields::OpenFields;
use super::parts::FileContext;
use super::runs::RunLook;
use crate::let_go::{LetGo, let_go};
use crate::text_draft::TextDraft;

/// A text of its own while it is read: that of the file, of a note or of a text box.
pub(super) struct WordText<'c> {
    pub(super) context: &'c mut FileContext,
    pub(super) draft: TextDraft,
    pub(super) words: ShownWords,
    pub(super) fields: OpenFields,
    /// How many links are open around the words at hand.
    pub(super) links: usize,
    pub(super) is_note: bool,
    /// Whether the next words follow the number of the note they are in, which does not come in.
    pub(super) follows_own_number: bool,
    pub(super) paragraph: ParagraphLook,
    pub(super) run: RunLook,
    /// Whether the last words were hidden: those that follow each other count once.
    pub(super) was_hidden: bool,
}

/// What the paragraph at hand says of its words.
#[derive(Debug, Default)]
pub(super) struct ParagraphLook {
    pub(super) is_special: bool,
    pub(super) properties: Option<Box<ParagraphProperties>>,
}

impl<'c> WordText<'c> {
    pub(super) fn new(words: ShownWords, context: &'c mut FileContext) -> Self {
        Self {
            context,
            draft: TextDraft::default(),
            words,
            fields: OpenFields::default(),
            links: 0,
            is_note: false,
            follows_own_number: false,
            paragraph: ParagraphLook::default(),
            run: RunLook::default(),
            was_hidden: false,
        }
    }

    /// The text of a footnote or an endnote.
    pub(super) fn of_note(words: ShownWords, context: &'c mut FileContext) -> Self {
        Self {
            is_note: true,
            ..Self::new(words, context)
        }
    }

    /// What was read, once the text is at its end.
    pub(super) fn into_draft(mut self) -> Result<TextDraft, ReadError> {
        self.end_open_fields();
        self.draft.end_open_paragraph()?;
        Ok(self.draft)
    }

    pub(super) fn blocks(&mut self, blocks: Vec<Block>) -> Result<(), ReadError> {
        blocks.into_iter().try_for_each(|block| self.block(block))
    }

    pub(super) fn block(&mut self, block: Block) -> Result<(), ReadError> {
        match block {
            Block::Paragraph(paragraph) => self.paragraph(paragraph),
            Block::Table(table) => self.table(table),
            Block::ContentControl(BlockContentControl {
                properties,
                content,
                unread,
            }) => {
                self.content_control(properties);
                self.all_unread(unread)?;
                self.blocks_of(content.unwrap_or_default())
            }
            Block::CustomXml(blocks) => self.blocks_of(blocks),
            Block::Inserted(change) => self.tracked_blocks(ChangeKind::PutIn, change),
            Block::MovedTo(change) => self.tracked_blocks(ChangeKind::Moved, change),
            Block::Deleted(change) => {
                self.removed_blocks(ChangeKind::TookOut, change);
                Ok(())
            }
            Block::MovedFrom(change) => {
                self.removed_blocks(ChangeKind::Moved, change);
                Ok(())
            }
            Block::EmbeddedDocument(EmbeddedDocument { relationship, unread }) => {
                let_go(LetGo::ReportedWithTheWhole, (relationship, unread));
                self.draft.lose(LossKind::EmbeddedFile, LossEffect::Gone);
                Ok(())
            }
            Block::Alternate(content) => {
                let items = self.taken(content)?;
                self.blocks(items)
            }
            Block::Unread(unread) => {
                self.unread(unread)?;
                // Words that stand between paragraphs are one of their own.
                self.draft.end_open_paragraph()
            }
        }
    }

    fn blocks_of(&mut self, blocks: Blocks) -> Result<(), ReadError> {
        let Blocks { items, unread } = blocks;
        self.all_unread(unread)?;
        self.blocks(items)
    }

    fn tracked_blocks(&mut self, kind: ChangeKind, change: TrackedBlocks) -> Result<(), ReadError> {
        let TrackedBlocks {
            id,
            author,
            date,
            items,
            unread,
        } = change;
        let_go(LetGo::ReportedWithTheWhole, id);
        self.change(kind, author, date);
        self.all_unread(unread)?;
        self.blocks(items)
    }

    fn removed_blocks(&mut self, kind: ChangeKind, change: TrackedBlocks) {
        let TrackedBlocks {
            id,
            author,
            date,
            items,
            unread,
        } = change;
        let_go(LetGo::TakenOutByAChange, (id, items, unread));
        self.change(kind, author, date);
    }

    /// Takes the form of alternate content that counts.
    pub(super) fn taken<T>(&mut self, content: AlternateContent<T>) -> Result<Vec<T>, ReadError> {
        let AlternateContent {
            taken,
            items,
            skipped,
            not_taken,
            unread,
        } = content;
        let_go(LetGo::AnotherFormCameIn, (taken, skipped, not_taken));
        self.all_unread(unread)?;
        Ok(items)
    }

    fn paragraph(&mut self, paragraph: Paragraph) -> Result<(), ReadError> {
        let of_note = |properties: &ParagraphProperties| properties.has_look();
        // Word gives each note a style of its own, which nobody chose.
        let is_special = if self.is_note {
            paragraph.properties.as_deref().is_some_and(of_note)
        } else {
            self.context.rules.has_look(&paragraph)
        };
        let Paragraph {
            properties,
            items,
            unread,
        } = paragraph;
        let joins_the_next = properties.as_deref().is_some_and(ParagraphProperties::joins_the_next);
        let look = ParagraphLook { is_special, properties };
        let around = std::mem::replace(&mut self.paragraph, look);
        self.draft.begin_paragraph();
        self.all_unread(unread)?;
        self.paragraph_items(items)?;
        let look = std::mem::replace(&mut self.paragraph, around);
        if let Some(properties) = look.properties {
            self.paragraph_properties(*properties)?;
        }
        if !joins_the_next {
            self.draft.end_paragraph()?;
        }
        Ok(())
    }

    fn paragraph_properties(&mut self, properties: ParagraphProperties) -> Result<(), ReadError> {
        let ParagraphProperties {
            style,
            right_to_left,
            alignment,
            mark,
            section,
            look_changed,
            unread,
        } = properties;
        let_go(LetGo::AskedForTheLook, (style, right_to_left, alignment, unread));
        self.marked_change(ChangeKind::NewLook, look_changed);
        if let Some(mark) = mark {
            self.end_mark(mark);
        }
        section.map_or(Ok(()), |section| self.section(section))
    }

    /// The mark at the end of a paragraph. No words have its look, and nobody sees whether it is hidden.
    fn end_mark(&mut self, mark: RunProperties) {
        let RunProperties {
            inserted,
            deleted,
            moved_from,
            moved_to,
            style,
            fonts,
            no_proofing,
            hidden,
            languages,
            look_changed,
            unread,
        } = mark;
        let_go(
            LetGo::NobodySeesIt,
            (style, fonts, no_proofing, hidden, languages, unread),
        );
        self.marked_change(ChangeKind::PutIn, inserted);
        self.marked_change(ChangeKind::TookOut, deleted);
        self.marked_change(ChangeKind::Moved, moved_from);
        self.marked_change(ChangeKind::Moved, moved_to);
        self.marked_change(ChangeKind::NewLook, look_changed);
    }

    /// The pages of a section. claudia has pages of its own, so only what somebody chose for them is a loss: pages wider
    /// than high, and columns.
    pub(super) fn section(&mut self, section: SectionProperties) -> Result<(), ReadError> {
        let SectionProperties {
            headers,
            footers,
            page,
            columns,
            unread,
        } = section;
        let_go(LetGo::ReportedWithTheWhole, (headers, footers));
        let is_wide = page.as_ref().is_some_and(|page| page.width > page.height);
        let has_columns = columns
            .as_ref()
            .is_some_and(|columns| columns.count.is_some_and(|count| count > 1));
        if is_wide || has_columns {
            self.draft.lose(LossKind::PageLayout, LossEffect::Changed);
        }
        let_go(LetGo::HowAllLooks, (page, columns));
        self.all_unread(unread)
    }

    /// A content control. Most stand around ordinary words, and nobody sees them; one that somebody fills in is a form field.
    pub(super) fn content_control(&mut self, properties: Option<ContentControlProperties>) {
        let Some(properties) = properties else { return };
        let ContentControlProperties {
            title,
            is_placeholder,
            unread,
        } = properties;
        let waits = is_placeholder.as_ref().is_some_and(claudia_docx::Toggle::is_on);
        let is_choice = |name: &str| ["dropDownList", "comboBox", "date", "checkbox"].contains(&name);
        let is_form_field = waits || unread.iter().any(|unread| is_choice(&unread.name.local));
        let_go(LetGo::ReportedWithTheWhole, unread);
        if !is_form_field {
            let_go(LetGo::NobodySeesIt, title);
        } else if let Some(title) = title.and_then(|title| title.value) {
            self.draft.lose_named(LossKind::FormField, LossEffect::Changed, &title);
        } else {
            self.draft.lose(LossKind::FormField, LossEffect::Changed);
        }
    }

    fn table(&mut self, table: Table) -> Result<(), ReadError> {
        let Table { items, unread } = table;
        // A paragraph that a tracked change joins with the next has none to join with.
        self.draft.end_open_paragraph()?;
        self.draft.lose(LossKind::Table, LossEffect::Changed);
        self.all_unread(unread)?;
        self.rows(items)
    }

    fn rows(&mut self, items: Vec<TableItem>) -> Result<(), ReadError> {
        for item in items {
            match item {
                TableItem::Row(row) => self.row(row)?,
                TableItem::ContentControl(RowContentControl {
                    properties,
                    content,
                    unread,
                }) => {
                    self.content_control(properties);
                    self.all_unread(unread)?;
                    self.rows_of(content.unwrap_or_default())?;
                }
                TableItem::CustomXml(rows) => self.rows_of(rows)?,
                TableItem::Alternate(content) => {
                    let items = self.taken(content)?;
                    self.rows(items)?;
                }
                TableItem::Unread(unread) => {
                    self.unread(unread)?;
                    self.draft.end_open_paragraph()?;
                }
            }
        }
        Ok(())
    }

    fn rows_of(&mut self, rows: Rows) -> Result<(), ReadError> {
        let Rows { items, unread } = rows;
        self.all_unread(unread)?;
        self.rows(items)
    }

    fn row(&mut self, row: Row) -> Result<(), ReadError> {
        let is_removed = row.is_removed();
        let Row {
            properties,
            items,
            unread,
        } = row;
        if let Some(properties) = properties {
            let RowProperties {
                hidden,
                inserted,
                deleted,
                unread,
            } = *properties;
            let_go(LetGo::ReportedWithTheWhole, unread);
            self.marked_change(ChangeKind::PutIn, inserted);
            self.marked_change(ChangeKind::TookOut, deleted);
            if !is_removed && hidden.as_ref().is_some_and(claudia_docx::Toggle::is_on) {
                self.draft.lose(LossKind::HiddenText, LossEffect::Changed);
            }
        }
        if is_removed {
            let_go(LetGo::TakenOutByAChange, (items, unread));
            return Ok(());
        }
        self.all_unread(unread)?;
        self.cells(items)
    }

    fn cells(&mut self, items: Vec<RowItem>) -> Result<(), ReadError> {
        for item in items {
            match item {
                RowItem::Cell(cell) => self.cell(cell)?,
                RowItem::ContentControl(CellContentControl {
                    properties,
                    content,
                    unread,
                }) => {
                    self.content_control(properties);
                    self.all_unread(unread)?;
                    self.cells_of(content.unwrap_or_default())?;
                }
                RowItem::CustomXml(cells) => self.cells_of(cells)?,
                RowItem::Alternate(content) => {
                    let items = self.taken(content)?;
                    self.cells(items)?;
                }
                RowItem::Unread(unread) => {
                    self.unread(unread)?;
                    self.draft.end_open_paragraph()?;
                }
            }
        }
        Ok(())
    }

    fn cells_of(&mut self, cells: Cells) -> Result<(), ReadError> {
        let Cells { items, unread } = cells;
        self.all_unread(unread)?;
        self.cells(items)
    }

    /// A cell: its paragraphs, or nothing when it is empty.
    fn cell(&mut self, cell: Cell) -> Result<(), ReadError> {
        let is_removed = cell.is_removed();
        let Cell {
            properties,
            items,
            unread,
        } = cell;
        if let Some(properties) = properties {
            let CellProperties {
                inserted,
                deleted,
                unread,
            } = *properties;
            let_go(LetGo::ReportedWithTheWhole, unread);
            self.marked_change(ChangeKind::PutIn, inserted);
            self.marked_change(ChangeKind::TookOut, deleted);
        }
        if is_removed {
            let_go(LetGo::TakenOutByAChange, (items, unread));
            return Ok(());
        }
        let start = self.draft.here();
        self.all_unread(unread)?;
        self.blocks(items)?;
        // The last paragraph of a cell ends with it, whatever a tracked change says.
        self.draft.end_open_paragraph()?;
        self.draft.drop_blank_since(start);
        Ok(())
    }
}
