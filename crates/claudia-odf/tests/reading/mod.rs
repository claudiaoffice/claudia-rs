//! A stand-in for a mapping: reads a text as if all tracked changes were accepted, and notes everything unknown. No `match`
//! here has an arm for "all the rest", so a new kind of thing has to be thought of.

use claudia_odf::{
    BesideTheContent, Block, DrawnShape, FoundInside, FrameItem, GroupItem, HeaderOrFooter, ListPart, MasterPageItem,
    OpenError, Paragraph, ParagraphItem, RowItem, Shape, Shown, ShownInFrame, ShownWords, StyleRules, TableItem,
    TextFile, inside,
};
use claudia_office_package::{Error, ReadLimits, Unread};

/// What was read of a file.
#[derive(Debug, Default)]
pub(crate) struct Read {
    /// The text, a line for each paragraph.
    pub(crate) lines: Vec<String>,
    pub(crate) notes: Vec<Vec<String>>,
    pub(crate) comments: Vec<Vec<String>>,
    /// Headers and footers that are shown.
    pub(crate) margins: Vec<Vec<String>>,
    pub(crate) boxes: Vec<Vec<String>>,
    /// What stands beside the content; none when the file has nothing.
    pub(crate) beside: BesideTheContent,
    pub(crate) tables: usize,
    pub(crate) tracked_changes: usize,
    pub(crate) pictures: usize,
    /// Charts, files of other programs.
    pub(crate) objects: Vec<String>,
    pub(crate) drawings: usize,
    /// The name of each field, by its variant.
    pub(crate) fields: Vec<String>,
    pub(crate) form_fields: Vec<String>,
    /// How many paragraphs and spans look special.
    pub(crate) looks: usize,
    pub(crate) page_breaks: usize,
    pub(crate) hidden: Vec<String>,
    pub(crate) links: Vec<String>,
    /// Words that a tracked change took out and that stand in the text.
    pub(crate) taken_out: Vec<String>,
    pub(crate) codes: Vec<String>,
    /// Everything unknown, in its place.
    pub(crate) unread: Vec<Unread>,
}

/// Reads the whole file.
pub(crate) fn read(bytes: &[u8]) -> Result<Read, OpenError> {
    let file = TextFile::open(bytes, ReadLimits::default())?;
    Ok(read_parts(&file)?)
}

fn read_parts(file: &TextFile<'_>) -> Result<Read, Error> {
    let mut read = Read::default();
    let styles = file.styles()?;
    let mut body = file.read_body()?;
    let rules = body.style_rules(&styles.styles);
    let mut text = Text::new(file, body.shown_words(), &rules, &mut read);
    while let Some(block) = body.next_block()? {
        text.block(block)?;
    }
    read.lines = text.finish();
    read.unread.extend(body.finish()?.unread);

    let rules = styles.styles.rules();
    let master = styles.styles.master.unwrap_or_default();
    for item in master.pages.into_iter().flat_map(|page| page.items) {
        match item {
            MasterPageItem::Header(margin)
            | MasterPageItem::HeaderLeft(margin)
            | MasterPageItem::HeaderFirst(margin)
            | MasterPageItem::HeaderFirstBefore(margin)
            | MasterPageItem::Footer(margin)
            | MasterPageItem::FooterLeft(margin)
            | MasterPageItem::FooterFirst(margin)
            | MasterPageItem::FooterFirstBefore(margin) => {
                let HeaderOrFooter { display, items, unread } = margin;
                let mut text = Text::new(file, styles.shown_words.clone(), &rules, &mut read);
                text.blocks(items)?;
                let lines = text.finish();
                if display != Some(false) {
                    read.margins.push(lines);
                }
                read.unread.extend(unread);
            }
            MasterPageItem::Unread(unread) => read.unread.push(unread),
        }
    }
    read.beside = file.beside_the_text()?;
    read.unread.extend(file.unread());
    Ok(read)
}

/// One text while it is read: the body, a note, a text box.
struct Text<'r, 'f> {
    file: &'r TextFile<'f>,
    words: ShownWords,
    rules: &'r StyleRules,
    read: &'r mut Read,
    lines: Vec<String>,
    /// The words of the paragraph at hand.
    line: String,
    is_hidden: bool,
}

impl<'r, 'f> Text<'r, 'f> {
    fn new(file: &'r TextFile<'f>, words: ShownWords, rules: &'r StyleRules, read: &'r mut Read) -> Self {
        Self {
            file,
            words,
            rules,
            read,
            lines: Vec::new(),
            line: String::new(),
            is_hidden: false,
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

    /// The lines of a text that stands within this one.
    fn text_within(&mut self, blocks: Vec<Block>) -> Result<Vec<String>, Error> {
        let mut text = Text::new(self.file, self.words.for_text_within(), self.rules, self.read);
        text.blocks(blocks)?;
        Ok(text.finish())
    }

    fn blocks(&mut self, blocks: Vec<Block>) -> Result<(), Error> {
        blocks.into_iter().try_for_each(|block| self.block(block))
    }

    fn block(&mut self, block: Block) -> Result<(), Error> {
        match block {
            Block::Paragraph(paragraph) | Block::Heading(paragraph) => self.paragraph(paragraph),
            Block::List(list) => {
                for part in list.items {
                    match part {
                        ListPart::Item(item) | ListPart::Header(item) => self.blocks(item.items)?,
                        ListPart::Unread(unread) => self.unknown(unread)?,
                    }
                }
                Ok(())
            }
            Block::NumberedParagraph(paragraph) => self.blocks(paragraph.items),
            Block::Section(section) => {
                let outside = self.is_hidden;
                self.is_hidden |= section.hides();
                self.read.page_breaks += usize::from(self.rules.has_columns(&section));
                self.blocks(section.items)?;
                self.is_hidden = outside;
                Ok(())
            }
            Block::IndexTitle(section) => self.blocks(section.items),
            Block::Index(index) => {
                self.read.fields.push("Index".to_owned());
                let content = index.into_content().unwrap_or_default();
                self.all_unknown(content.unread)?;
                self.blocks(content.body.unwrap_or_default().items)
            }
            Block::Table(table) => {
                self.read.tables += 1;
                self.rows(table.items)
            }
            Block::Annotation(annotation) => {
                let lines = self.text_within(annotation.items)?;
                self.read.comments.push(lines);
                Ok(())
            }
            Block::Shape(shape) => self.shape(shape),
            Block::TrackedChanges(changes) => {
                self.read.tracked_changes += changes.regions.len();
                self.read.unread.extend(changes.unread);
                Ok(())
            }
            Block::Forms(forms) => {
                self.read.unread.extend(forms.unread);
                Ok(())
            }
            Block::ChangeStart(mark) => {
                self.words.begin_change(&mark);
                Ok(())
            }
            Block::ChangeEnd(mark) => {
                self.words.end_change(&mark);
                Ok(())
            }
            Block::Change(_) | Block::SoftPageBreak(_) => Ok(()),
            Block::Unread(unread) => self.unknown(unread),
        }
    }

    fn paragraph(&mut self, paragraph: Paragraph) -> Result<(), Error> {
        self.read.looks += usize::from(self.rules.has_look(&paragraph));
        let breaks = [self.rules.begins_page(&paragraph), self.rules.ends_page(&paragraph)];
        self.read.page_breaks += usize::from(breaks.contains(&true));
        let outside = self.is_hidden;
        self.is_hidden |= self.rules.hides(&paragraph);
        self.words.begin_paragraph(&paragraph);
        self.read.unread.extend(paragraph.unread);
        self.items(paragraph.items)?;
        self.is_hidden = outside;
        if self.words.end_paragraph() {
            self.end_line();
        }
        Ok(())
    }

    fn rows(&mut self, items: Vec<TableItem>) -> Result<(), Error> {
        for item in items {
            match item {
                TableItem::Row(row) if row.is_taken_out() => {}
                TableItem::Row(row) => {
                    for item in row.items {
                        match item {
                            RowItem::Cell(cell) => self.blocks(cell.items)?,
                            RowItem::CoveredCell(_) => {}
                            RowItem::Unread(unread) => self.unknown(unread)?,
                        }
                    }
                }
                TableItem::HeaderRows(rows) | TableItem::Rows(rows) | TableItem::RowGroup(rows) => {
                    self.rows(rows.items)?;
                }
                TableItem::Column(_) | TableItem::SoftPageBreak(_) => {}
                TableItem::Unread(unread) => self.unknown(unread)?,
            }
        }
        Ok(())
    }

    fn items(&mut self, items: Vec<ParagraphItem>) -> Result<(), Error> {
        items.into_iter().try_for_each(|item| self.item(item))
    }

    fn item(&mut self, item: ParagraphItem) -> Result<(), Error> {
        match self.words.of(&item) {
            Shown::Words(words) => {
                if self.is_hidden {
                    self.read.hidden.push(words.clone().into_owned());
                }
                self.line.push_str(&words);
            }
            Shown::TakenOut(words) => self.read.taken_out.push(words.into_owned()),
            Shown::FieldCode(words) => self.read.codes.push(words.into_owned()),
            Shown::Hidden(words) => self.read.hidden.push(words.to_owned()),
            Shown::NoWords => {}
        }
        match item {
            ParagraphItem::Span(span) => {
                self.read.looks += usize::from(self.rules.span_has_look(&span));
                let outside = self.is_hidden;
                self.is_hidden = self.rules.span_hides(&span).unwrap_or(outside);
                self.items(span.items)?;
                self.is_hidden = outside;
                Ok(())
            }
            ParagraphItem::Meta(span) | ParagraphItem::MetaField(span) => self.items(span.items),
            ParagraphItem::Link(link) => {
                self.read.links.extend(link.href);
                self.items(link.items)
            }
            ParagraphItem::ContentControl(control) => {
                self.read.form_fields.push(control.title.unwrap_or_default());
                self.items(control.items)
            }
            ParagraphItem::Ruby(ruby) => self.items(ruby.base.unwrap_or_default().items),
            ParagraphItem::Note(note) => {
                if self.words.is_taken_out() {
                    return Ok(());
                }
                let lines = self.text_within(note.body.unwrap_or_default().items)?;
                self.read.notes.push(lines);
                Ok(())
            }
            ParagraphItem::Annotation(annotation) => {
                let lines = self.text_within(annotation.items)?;
                self.read.comments.push(lines);
                self.read.unread.extend(annotation.unread);
                Ok(())
            }
            ParagraphItem::Field(field) => {
                let shown = format!("{field:?}");
                self.read
                    .fields
                    .push(shown.split('(').next().unwrap_or_default().to_owned());
                Ok(())
            }
            ParagraphItem::TextInput(_)
            | ParagraphItem::DropDown(_)
            | ParagraphItem::Placeholder(_)
            | ParagraphItem::ExecuteMacro(_) => {
                self.read.form_fields.push(String::new());
                Ok(())
            }
            ParagraphItem::FieldMark(mark) | ParagraphItem::FieldMarkStart(mark) => {
                let name = mark.word_name().unwrap_or_default().to_owned();
                if mark.is_form_field() {
                    self.read.form_fields.push(name);
                } else {
                    self.read.fields.push(name);
                }
                Ok(())
            }
            ParagraphItem::HiddenText(hidden) => {
                self.read
                    .hidden
                    .extend(hidden.value.filter(|_| hidden.is_hidden == Some(true)));
                Ok(())
            }
            ParagraphItem::Shape(shape) => self.shape(shape),
            ParagraphItem::Unread(unread) => self.unknown(unread),
            ParagraphItem::Text(_)
            | ParagraphItem::Spaces(_)
            | ParagraphItem::Tab(_)
            | ParagraphItem::LineBreak(_)
            | ParagraphItem::SoftPageBreak(_)
            | ParagraphItem::Number(_)
            | ParagraphItem::AnnotationEnd(_)
            | ParagraphItem::Mark(_)
            | ParagraphItem::Change(_)
            | ParagraphItem::ChangeStart(_)
            | ParagraphItem::ChangeEnd(_)
            | ParagraphItem::HiddenParagraph(_)
            | ParagraphItem::Script(_)
            | ParagraphItem::FieldMarkSeparator(_)
            | ParagraphItem::FieldMarkEnd(_) => Ok(()),
        }
    }

    fn shape(&mut self, shape: Shape) -> Result<(), Error> {
        match shape {
            Shape::Frame(frame) => {
                match self.file.shown_in(&frame)? {
                    ShownInFrame::TextBox(text) => self.add_box(text.items.clone())?,
                    ShownInFrame::Picture(words) => {
                        self.read.pictures += 1;
                        self.add_box(words.to_vec())?;
                    }
                    ShownInFrame::Formula(line) => self.line.push_str(&line),
                    ShownInFrame::Object(kind) => self.read.objects.push(kind.to_string()),
                    ShownInFrame::OtherProgram => self.read.objects.push("another program".to_owned()),
                    ShownInFrame::Table(table) => self.rows(table.items.clone())?,
                    ShownInFrame::Nothing => {}
                }
                for item in frame.items {
                    if let FrameItem::Unread(unread) = item {
                        self.unknown(unread)?;
                    }
                }
                self.all_unknown(frame.unread)
            }
            Shape::Group(group) => self.group(group.items),
            Shape::Link(link) => {
                self.read.links.extend(link.href);
                self.group(link.items)
            }
            Shape::Control(control) => {
                self.read.form_fields.extend(control.control);
                Ok(())
            }
            Shape::Custom(shape)
            | Shape::Rectangle(shape)
            | Shape::Circle(shape)
            | Shape::Ellipse(shape)
            | Shape::Line(shape)
            | Shape::Polyline(shape)
            | Shape::Polygon(shape)
            | Shape::RegularPolygon(shape)
            | Shape::Path(shape)
            | Shape::Connector(shape)
            | Shape::Caption(shape)
            | Shape::Measure(shape)
            | Shape::Scene(shape)
            | Shape::PageThumbnail(shape) => {
                let DrawnShape { items, unread, .. } = *shape;
                self.read.drawings += 1;
                self.add_box(items)?;
                self.all_unknown(unread)
            }
            Shape::Unread(unread) => self.unknown(unread),
        }
    }

    fn group(&mut self, items: Vec<GroupItem>) -> Result<(), Error> {
        for item in items {
            match item {
                GroupItem::Shape(shape) => self.shape(shape)?,
                GroupItem::Unread(unread) => self.unknown(unread)?,
            }
        }
        Ok(())
    }

    fn add_box(&mut self, blocks: Vec<Block>) -> Result<(), Error> {
        let lines = self.text_within(blocks)?;
        if lines.iter().any(|line| !line.is_empty()) {
            self.read.boxes.push(lines);
        }
        Ok(())
    }

    fn all_unknown(&mut self, unread: Vec<Unread>) -> Result<(), Error> {
        unread.into_iter().try_for_each(|unread| self.unknown(unread))
    }

    fn unknown(&mut self, unread: Unread) -> Result<(), Error> {
        for found in inside(&unread)? {
            match found {
                FoundInside::Block(block) => self.block(block)?,
                FoundInside::ParagraphItem(item) => self.item(item)?,
            }
        }
        self.read.unread.push(unread);
        Ok(())
    }
}
