//! A stand-in for a mapping: reads a Word file as if all tracked changes were accepted, and notes everything unknown. No
//! `match` here has an arm for "all the rest", so a new kind of thing has to be thought of.

use std::path::{Path, PathBuf};

use claudia_docx::{
    Block, BlockContentControl, Cell, CommentsItem, FoundInside, NotesItem, Paragraph, ParagraphItem, Row, RowItem,
    Run, RunItem, Shown, ShownWords, StyleRules, TableItem, WordFile, WordPart, inside,
};
use claudia_office_package::{Error, ReadLimits, Unread};
use claudia_ooxml::AlternateContent;

/// What was read of a file.
#[derive(Debug, Default)]
pub(crate) struct Read {
    /// The text, a line for each paragraph.
    pub(crate) lines: Vec<String>,
    /// The notes that somebody wrote, by the number the text refers to them with.
    pub(crate) notes: Vec<(i64, Vec<String>)>,
    /// The numbers of the notes, in the order in which the text refers to them.
    pub(crate) referred_to: Vec<i64>,
    pub(crate) comments: Vec<Vec<String>>,
    /// Headers and footers.
    pub(crate) margins: Vec<Vec<String>>,
    pub(crate) macros: usize,
    pub(crate) tables: usize,
    pub(crate) text_boxes: usize,
    pub(crate) tracked_changes: usize,
    /// How many paragraphs and runs look special.
    pub(crate) looks: usize,
    /// Everything unknown, in its place.
    pub(crate) unread: Vec<Unread>,
    /// What is unknown in properties, most of which is how something looks.
    pub(crate) properties: Vec<Unread>,
    /// The words that a field uses in its code.
    pub(crate) used_by_fields: Vec<String>,
    pub(crate) links: Vec<String>,
}

/// Reads the whole file.
pub(crate) fn read(bytes: &[u8]) -> Result<Read, claudia_docx::OpenError> {
    let file = WordFile::open(bytes, ReadLimits::default())?;
    Ok(read_parts(&file)?)
}

fn read_parts(file: &WordFile<'_>) -> Result<Read, Error> {
    let mut read = Read::default();
    let styles = file.styles()?.rules();
    for part in file.parts() {
        match part {
            WordPart::Body(part) => {
                let mut body = part.read()?;
                let mut text = Text::new(body.shown_words(), &styles, &mut read);
                while let Some(block) = body.next_block()? {
                    text.block(block)?;
                }
                read.lines = text.finish();
                read.unread.extend(body.finish()?.unread);
            }
            WordPart::Footnotes(part) | WordPart::Endnotes(part) => {
                let mut notes = part.read()?;
                while let Some(item) = notes.next_item()? {
                    let shown_words = notes.shown_words();
                    match item {
                        NotesItem::Footnote(note) | NotesItem::Endnote(note) if note.is_written() => {
                            let lines = text_of(note.items, shown_words, &styles, &mut read)?;
                            read.notes.push((note.id.unwrap_or_default(), lines));
                        }
                        NotesItem::Footnote(_) | NotesItem::Endnote(_) => {}
                        NotesItem::Unread(unread) => read.unread.push(unread),
                    }
                }
                read.unread.extend(notes.finish()?.unread);
            }
            WordPart::Comments(part) => {
                let mut comments = part.read()?;
                while let Some(item) = comments.next_item()? {
                    let shown_words = comments.shown_words();
                    match item {
                        CommentsItem::Comment(comment) => {
                            let lines = text_of(comment.items, shown_words, &styles, &mut read)?;
                            read.comments.push(lines);
                        }
                        CommentsItem::Unread(unread) => read.unread.push(unread),
                    }
                }
                read.unread.extend(comments.finish()?.unread);
            }
            WordPart::Header(part) | WordPart::Footer(part) => {
                let mut margin = part.read()?;
                let mut text = Text::new(margin.shown_words(), &styles, &mut read);
                while let Some(block) = margin.next_item()? {
                    text.block(block)?;
                }
                let lines = text.finish();
                read.margins.push(lines);
                read.unread.extend(margin.finish()?.unread);
            }
            WordPart::Macros => read.macros += 1,
        }
    }
    read.unread.extend(file.unread());
    Ok(read)
}

fn text_of(blocks: Vec<Block>, words: ShownWords, styles: &StyleRules, read: &mut Read) -> Result<Vec<String>, Error> {
    let mut text = Text::new(words, styles, read);
    text.blocks(blocks)?;
    Ok(text.finish())
}

/// One text while it is read: the body, a note, a text box.
struct Text<'r> {
    words: ShownWords,
    styles: &'r StyleRules,
    read: &'r mut Read,
    lines: Vec<String>,
    /// The words of the paragraph at hand.
    line: String,
}

impl<'r> Text<'r> {
    fn new(words: ShownWords, styles: &'r StyleRules, read: &'r mut Read) -> Self {
        Self {
            words,
            styles,
            read,
            lines: Vec::new(),
            line: String::new(),
        }
    }

    fn finish(mut self) -> Vec<String> {
        if !self.line.is_empty() {
            self.end_line();
        }
        self.lines
    }

    fn end_line(&mut self) {
        self.lines.push(std::mem::take(&mut self.line));
    }

    fn blocks(&mut self, blocks: Vec<Block>) -> Result<(), Error> {
        blocks.into_iter().try_for_each(|block| self.block(block))
    }

    fn block(&mut self, block: Block) -> Result<(), Error> {
        match block {
            Block::Paragraph(paragraph) => self.paragraph(paragraph),
            Block::Table(table) => {
                self.read.tables += 1;
                self.rows(table.items)
            }
            Block::ContentControl(BlockContentControl {
                properties,
                content,
                unread,
            }) => {
                self.properties(properties.map(|properties| properties.unread), unread);
                self.blocks(content.unwrap_or_default().items)
            }
            Block::CustomXml(blocks) => self.blocks(blocks.items),
            Block::Inserted(change) | Block::MovedTo(change) => {
                self.read.tracked_changes += 1;
                self.blocks(change.items)
            }
            Block::Deleted(_) | Block::MovedFrom(_) => {
                self.read.tracked_changes += 1;
                Ok(())
            }
            Block::EmbeddedDocument(_) => Ok(()),
            Block::Alternate(content) => {
                let items = self.taken(content);
                self.blocks(items)
            }
            Block::Unread(unread) => self.unknown(unread),
        }
    }

    fn paragraph(&mut self, paragraph: Paragraph) -> Result<(), Error> {
        self.read.looks += usize::from(self.styles.has_look(&paragraph));
        let joins_the_next = paragraph
            .properties
            .as_ref()
            .is_some_and(|properties| properties.joins_the_next());
        if let Some(properties) = paragraph.properties {
            let mark = properties.mark.map(|mark| mark.unread);
            self.properties(mark, properties.unread);
        }
        self.read.unread.extend(paragraph.unread);
        self.paragraph_items(paragraph.items)?;
        if !joins_the_next {
            self.end_line();
        }
        Ok(())
    }

    fn rows(&mut self, items: Vec<TableItem>) -> Result<(), Error> {
        for item in items {
            match item {
                TableItem::Row(row) => self.row(row)?,
                TableItem::ContentControl(control) => self.rows(control.content.unwrap_or_default().items)?,
                TableItem::CustomXml(rows) => self.rows(rows.items)?,
                TableItem::Alternate(content) => {
                    let items = self.taken(content);
                    self.rows(items)?;
                }
                TableItem::Unread(unread) => self.unknown(unread)?,
            }
        }
        Ok(())
    }

    fn row(&mut self, row: Row) -> Result<(), Error> {
        if row.is_removed() {
            self.read.tracked_changes += 1;
            return Ok(());
        }
        self.properties(row.properties.map(|properties| properties.unread), row.unread);
        self.cells(row.items)
    }

    fn properties(&mut self, of_a_child: Option<Vec<Unread>>, own: Vec<Unread>) {
        self.read.properties.extend(of_a_child.unwrap_or_default());
        self.read.properties.extend(own);
    }

    fn cells(&mut self, items: Vec<RowItem>) -> Result<(), Error> {
        for item in items {
            match item {
                RowItem::Cell(cell) if cell.is_removed() => self.read.tracked_changes += 1,
                RowItem::Cell(Cell {
                    properties,
                    items,
                    unread,
                }) => {
                    self.properties(properties.map(|properties| properties.unread), unread);
                    self.blocks(items)?;
                }
                RowItem::ContentControl(control) => self.cells(control.content.unwrap_or_default().items)?,
                RowItem::CustomXml(cells) => self.cells(cells.items)?,
                RowItem::Alternate(content) => {
                    let items = self.taken(content);
                    self.cells(items)?;
                }
                RowItem::Unread(unread) => self.unknown(unread)?,
            }
        }
        Ok(())
    }

    fn paragraph_items(&mut self, items: Vec<ParagraphItem>) -> Result<(), Error> {
        items.into_iter().try_for_each(|item| self.paragraph_item(item))
    }

    fn paragraph_item(&mut self, item: ParagraphItem) -> Result<(), Error> {
        match item {
            ParagraphItem::Run(run) => self.run(run),
            ParagraphItem::Link(link) => {
                self.read.links.extend(link.relationship.or(link.bookmark));
                self.paragraph_items(link.items)
            }
            ParagraphItem::SimpleField(field) => self.paragraph_items(field.items),
            ParagraphItem::ContentControl(control) => self.paragraph_items(control.content.unwrap_or_default().items),
            ParagraphItem::Inserted(change) | ParagraphItem::MovedTo(change) => {
                self.read.tracked_changes += 1;
                self.paragraph_items(change.items)
            }
            ParagraphItem::Deleted(_) | ParagraphItem::MovedFrom(_) => {
                self.read.tracked_changes += 1;
                Ok(())
            }
            ParagraphItem::SmartTag(marked)
            | ParagraphItem::CustomXml(marked)
            | ParagraphItem::Direction(marked)
            | ParagraphItem::ForcedDirection(marked) => self.paragraph_items(marked.items),
            ParagraphItem::Alternate(content) => {
                let items = self.taken(content);
                self.paragraph_items(items)
            }
            ParagraphItem::Unread(unread) => self.unknown(unread),
        }
    }

    fn run(&mut self, run: Run) -> Result<(), Error> {
        self.read.looks += usize::from(self.styles.run_has_look(&run));
        self.properties(run.properties.map(|properties| properties.unread), run.unread);
        run.items.into_iter().try_for_each(|item| self.run_item(item))
    }

    fn run_item(&mut self, item: RunItem) -> Result<(), Error> {
        match self.words.of(&item) {
            Shown::Words(words) => self.line.push_str(&words),
            Shown::UsedByField(words) => self.read.used_by_fields.push(words.into_owned()),
            Shown::NoWords => {}
        }
        match item {
            RunItem::FootnoteReference(note) | RunItem::EndnoteReference(note) => {
                self.read.referred_to.extend(note.id);
                Ok(())
            }
            RunItem::Drawing(drawing) => {
                for item in drawing.items {
                    match item {
                        claudia_docx::DrawingItem::Inline(frame) | claudia_docx::DrawingItem::Floating(frame) => {
                            let data = frame.graphic.and_then(|graphic| graphic.data).unwrap_or_default();
                            self.all_unknown(data.unread)?;
                            self.read.unread.extend(frame.unread);
                        }
                        claudia_docx::DrawingItem::Unread(unread) => self.unknown(unread)?,
                    }
                }
                Ok(())
            }
            RunItem::VmlDrawing(drawing) | RunItem::EmbeddedObject(drawing) => self.all_unknown(drawing.unread),
            RunItem::Alternate(content) => {
                let items = self.taken(content);
                items.into_iter().try_for_each(|item| self.run_item(item))
            }
            RunItem::Ruby(ruby) => self.paragraph_items(ruby.base.unwrap_or_default().items),
            RunItem::Unread(unread) => self.unknown(unread),
            RunItem::Text(_)
            | RunItem::DeletedText(_)
            | RunItem::FieldCode(_)
            | RunItem::DeletedFieldCode(_)
            | RunItem::FieldCharacter(_)
            | RunItem::Tab(_)
            | RunItem::PositionedTab(_)
            | RunItem::Break(_)
            | RunItem::CarriageReturn(_)
            | RunItem::NoBreakHyphen(_)
            | RunItem::SoftHyphen(_)
            | RunItem::Symbol(_)
            | RunItem::CommentReference(_)
            | RunItem::OwnFootnoteNumber(_)
            | RunItem::OwnEndnoteNumber(_) => Ok(()),
        }
    }

    fn taken<T>(&mut self, content: AlternateContent<T>) -> Vec<T> {
        // Words in a choice that nobody understands are still words.
        for unread in content.unread {
            self.unknown(unread).expect("what was read once can be read again");
        }
        content.items
    }

    fn all_unknown(&mut self, unread: Vec<Unread>) -> Result<(), Error> {
        unread.into_iter().try_for_each(|unread| self.unknown(unread))
    }

    fn unknown(&mut self, unread: Unread) -> Result<(), Error> {
        for found in inside(&unread)? {
            match found {
                FoundInside::Block(block) => self.block(block)?,
                FoundInside::ParagraphItem(item) => self.paragraph_item(item)?,
                FoundInside::RunItem(item) => self.run_item(item)?,
                FoundInside::TextBox(blocks) => {
                    self.read.text_boxes += 1;
                    let words = self.words.for_text_within();
                    let lines = text_of(blocks.items, words, self.styles, self.read)?;
                    self.lines.extend(lines);
                }
                FoundInside::Words(words) => self.line.push_str(&words),
                FoundInside::EndOfParagraph => self.end_line(),
            }
        }
        self.read.unread.push(unread);
        Ok(())
    }
}

/// A folder of the repository.
pub(crate) fn folder(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}
