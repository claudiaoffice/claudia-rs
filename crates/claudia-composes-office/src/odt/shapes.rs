//! Pictures, boxes and other drawings.

use claudia_odf::{
    Block, ControlShape, DrawingLink, DrawnShape, Frame, FrameItem, Group, GroupItem, OdfKind, Shape, ShownInFrame,
};
use claudia_office::{LossEffect, LossKind, ReadError};
use claudia_office_package::Unread;

use super::blocks::OdtText;
use super::controls::ReadInControl;
use crate::let_go::{LetGo, let_go};
use crate::text_draft::TextDraft;

/// What of a drawing was told of, and what is left to tell.
#[derive(Debug, Default)]
struct DrawnThings {
    /// Lines, arrows and other shapes without words.
    shapes: usize,
    /// Pictures, boxes with words and the like.
    told: usize,
}

impl OdtText<'_, '_, '_> {
    /// A drawing: each picture, chart and box with words in it, and once what else a person sees of it.
    pub(super) fn shape(&mut self, shape: Shape) -> Result<(), ReadError> {
        let mut things = DrawnThings::default();
        self.draw(shape, &mut things)?;
        // However many shapes there are, they are one drawing.
        if things.shapes > 0 || things.told == 0 {
            self.lose(LossKind::Drawing, LossEffect::Gone);
        }
        Ok(())
    }

    fn draw(&mut self, shape: Shape, things: &mut DrawnThings) -> Result<(), ReadError> {
        match shape {
            Shape::Frame(frame) => self.frame(*frame, things),
            Shape::Group(group) => {
                let Group {
                    title,
                    description,
                    items,
                    unread,
                } = *group;
                let_go(LetGo::ReportedWithTheWhole, (title, description));
                self.beside(LetGo::ReportedWithTheWhole, unread)?;
                self.group(items, things)
            }
            // Where a picture leads is gone with it.
            Shape::Link(link) => {
                let DrawingLink { href, items, unread } = *link;
                let_go(LetGo::ReportedWithTheWhole, href);
                self.beside(LetGo::ReportedWithTheWhole, unread)?;
                self.group(items, things)
            }
            Shape::Control(control) => self.control(*control, things),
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
                let DrawnShape {
                    title,
                    description,
                    items,
                    unread,
                } = *shape;
                let_go(LetGo::ReportedWithTheWhole, (title, description));
                self.beside(LetGo::ReportedWithTheWhole, unread)?;
                self.text_box(items, things)
            }
            Shape::Unread(unread) => {
                things.told += 1;
                self.unread(unread)
            }
        }
    }

    fn group(&mut self, items: Vec<GroupItem>, things: &mut DrawnThings) -> Result<(), ReadError> {
        items.into_iter().try_for_each(|item| match item {
            GroupItem::Shape(shape) => self.draw(shape, things),
            GroupItem::Unread(unread) => self.unread(unread),
        })
    }

    fn frame(&mut self, frame: Frame, things: &mut DrawnThings) -> Result<(), ReadError> {
        // Whoever asks what it shows answers for the parts that it names, so it is asked of one that was taken out too.
        match self.context.file.shown_in(&frame)? {
            ShownInFrame::TextBox(text) => {
                let claudia_odf::TextBox { items, unread } = text.clone();
                self.beside(LetGo::ReportedWithTheWhole, unread)?;
                self.text_box(items, things)?;
            }
            ShownInFrame::Picture(words) => {
                self.lose(LossKind::Picture, LossEffect::Gone);
                things.told += 1;
                let words = self.text_within(words.to_vec())?;
                self.add_box(words);
            }
            ShownInFrame::Formula(line) => {
                let is_read = !line.is_empty();
                self.show_other_words(&line);
                let effect = if is_read { LossEffect::Changed } else { LossEffect::Gone };
                self.lose(LossKind::Formula, effect);
                things.told += 1;
            }
            ShownInFrame::Object(kind) => {
                let kind = if kind == OdfKind::Chart {
                    LossKind::Chart
                } else {
                    LossKind::EmbeddedFile
                };
                self.lose(kind, LossEffect::Gone);
                things.told += 1;
            }
            ShownInFrame::OtherProgram => {
                self.lose(LossKind::EmbeddedFile, LossEffect::Gone);
                things.told += 1;
            }
            ShownInFrame::Table(table) => {
                things.told += 1;
                let text = self.text_within(vec![Block::Table(table.clone())])?;
                self.add_box(text);
            }
            // What there is, is unknown and told of below.
            ShownInFrame::Nothing => things.told += frame.items.len(),
        }
        let Frame {
            title,
            description,
            items,
            unread,
        } = frame;
        let_go(LetGo::ReportedWithTheWhole, (title, description));
        for item in items {
            match item {
                FrameItem::Unread(unread) => self.unread(unread)?,
                FrameItem::TextBox(form) => let_go(LetGo::AnotherFormCameIn, form),
                FrameItem::Table(form) => let_go(LetGo::AnotherFormCameIn, form),
                FrameItem::Image(form) => let_go(LetGo::AnotherFormCameIn, form),
                FrameItem::Object(form)
                | FrameItem::OleObject(form)
                | FrameItem::Applet(form)
                | FrameItem::Plugin(form)
                | FrameItem::FloatingFrame(form) => let_go(LetGo::AnotherFormCameIn, form),
            }
        }
        self.beside(LetGo::ReportedWithTheWhole, unread)
    }

    /// The words in a shape or a box. The frame around words or a table is no drawing, and one around nothing else is.
    fn text_box(&mut self, blocks: Vec<Block>, things: &mut DrawnThings) -> Result<(), ReadError> {
        let text = self.text_within(blocks)?;
        if text.has_words() || text.has_lost_one(LossKind::Table) {
            things.told += 1;
        } else {
            things.shapes += 1;
        }
        self.add_box(text);
        Ok(())
    }

    /// As [`OdtText::put_after`], and tells of a text box if there are words.
    fn add_box(&mut self, text: TextDraft) {
        if text.has_words() {
            self.lose(LossKind::TextBox, LossEffect::Changed);
        }
        self.put_after(text);
    }

    /// Puts `text` after the paragraph at hand, if there is anything in it.
    fn put_after(&mut self, mut text: TextDraft) {
        text.drop_blank_since(0);
        if text.has_words() {
            self.fields.show_words();
        }
        if text.has_words() || text.has_lost_a_thing() {
            self.draft.add_box(text);
        }
    }

    /// The place of a field of a form. What somebody typed or chose in it comes in.
    fn control(&mut self, control: ControlShape, things: &mut DrawnThings) -> Result<(), ReadError> {
        let ControlShape {
            control,
            title,
            description,
            unread,
        } = control;
        things.told += 1;
        let_go(LetGo::ReportedWithTheWhole, (title, description));
        let stands_in_line = stands_in_line(&unread);
        self.beside(LetGo::ReportedWithTheWhole, unread)?;
        let effect = match self.context.controls.read_in(control.as_ref()) {
            ReadInControl::Unseen => return Ok(()),
            ReadInControl::Nothing => LossEffect::Gone,
            ReadInControl::Words(words) => {
                if stands_in_line {
                    self.show_other_words(&words);
                } else {
                    let mut text = OdtText::new(self.words.for_text_within(), self.context);
                    text.show_other_words(&words);
                    let text = text.into_draft()?;
                    self.put_after(text);
                }
                LossEffect::Changed
            }
            ReadInControl::Paragraphs(paragraphs) => {
                let blocks = paragraphs.into_iter().map(Block::Paragraph).collect();
                let text = self.text_within(blocks)?;
                self.put_after(text);
                LossEffect::Changed
            }
        };
        self.lose(LossKind::FormField, effect);
        Ok(())
    }
}

/// Whether a drawing stands among the words like one of them, and not beside or behind them.
fn stands_in_line(unread: &[Unread]) -> bool {
    let is_so = |unread: &Unread| unread.name.local == "anchor-type" && unread.raw == "as-char";
    unread.iter().any(is_so)
}
