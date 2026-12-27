//! Drawings: pictures, shapes, charts, and the text boxes among them.

use claudia_docx::{
    Blocks, Drawing, DrawingFrame, DrawingItem, FoundInside, Graphic, GraphicData, VmlDrawing, W, inside, names_inside,
};
use claudia_office::{LossEffect, LossKind, ReadError};
use claudia_office_package::{Unread, UnreadKind};
use claudia_ooxml::namespaces::V;

use super::blocks::WordText;
use crate::let_go::{LetGo, let_go};
use crate::text_draft::TextDraft;

/// What a drawing is made of.
#[derive(Debug, Default)]
struct DrawnThings {
    pictures: usize,
    charts: usize,
    /// Lines, arrows and other shapes, with those around a text box, and diagrams.
    shapes: usize,
    /// Fields to fill in that stand in the drawing.
    controls: usize,
}

impl DrawnThings {
    fn of(drawn: &[Unread]) -> Result<Self, ReadError> {
        let mut things = Self::default();
        for unread in drawn {
            for name in names_inside(unread)? {
                match name.local.as_str() {
                    "pic" => things.pictures += 1,
                    // In old drawings, a picture is a shape that is filled with it.
                    "imagedata" => {
                        things.pictures += 1;
                        things.shapes = things.shapes.saturating_sub(1);
                    }
                    "chart" => things.charts += 1,
                    "wsp" | "sp" | "cxnSp" | "relIds" | "contentPart" => things.shapes += 1,
                    "shape" | "rect" | "roundrect" | "oval" | "line" | "polyline" | "arc" | "curve" | "image"
                        if name.is(&V, &name.local) =>
                    {
                        things.shapes += 1;
                    }
                    "control" if name.is(&W, "control") => things.controls += 1,
                    _ => {}
                }
            }
        }
        Ok(things)
    }
}

impl WordText<'_> {
    pub(super) fn drawing(&mut self, drawing: Drawing) -> Result<(), ReadError> {
        let Drawing { items, unread } = drawing;
        self.all_unread(unread)?;
        for item in items {
            match item {
                DrawingItem::Inline(frame) | DrawingItem::Floating(frame) => self.frame(frame)?,
                DrawingItem::Unread(unread) => self.unread(unread)?,
            }
        }
        Ok(())
    }

    fn frame(&mut self, frame: DrawingFrame) -> Result<(), ReadError> {
        let DrawingFrame { graphic, unread } = frame;
        let_go(LetGo::ReportedWithTheWhole, unread);
        let Graphic { data, unread } = graphic.unwrap_or_default();
        let_go(LetGo::ReportedWithTheWhole, unread);
        let GraphicData { kind, unread } = data.unwrap_or_default();
        let_go(LetGo::ReportedWithTheWhole, kind);
        self.drawn(&unread)
    }

    pub(super) fn vml_drawing(&mut self, drawing: VmlDrawing) -> Result<(), ReadError> {
        let VmlDrawing { unread } = drawing;
        self.drawn(&unread)
    }

    /// Something of another program, with a picture of it that belongs to it, or a field to fill in.
    pub(super) fn embedded_object(&mut self, object: VmlDrawing) -> Result<(), ReadError> {
        let VmlDrawing { unread } = object;
        let things = DrawnThings::of(&unread)?;
        self.boxes_in(&unread)?;
        if things.controls > 0 {
            self.draft.lose(LossKind::FormField, LossEffect::Gone);
        } else {
            self.draft.lose(LossKind::EmbeddedFile, LossEffect::Gone);
        }
        Ok(())
    }

    /// What a drawing shows: its text boxes with their words, and once each what else a person sees of it.
    fn drawn(&mut self, drawn: &[Unread]) -> Result<(), ReadError> {
        let things = DrawnThings::of(drawn)?;
        let boxes = self.boxes_in(drawn)?;
        for _ in 0..things.pictures {
            self.draft.lose(LossKind::Picture, LossEffect::Gone);
        }
        for _ in 0..things.charts {
            self.draft.lose(LossKind::Chart, LossEffect::Gone);
        }
        for _ in 0..things.controls {
            self.draft.lose(LossKind::FormField, LossEffect::Gone);
        }
        // However many shapes there are, they are one drawing. The frame of a text box is not one.
        let nothing_told = things.pictures + things.charts + things.controls + boxes == 0;
        if things.shapes > boxes || nothing_told {
            self.draft.lose(LossKind::Drawing, LossEffect::Gone);
        }
        Ok(())
    }

    /// Puts the words in `drawn` after the paragraph, and gives the number of text boxes that have some.
    fn boxes_in(&mut self, drawn: &[Unread]) -> Result<usize, ReadError> {
        let mut boxes = 0;
        // Words that are drawn without a box, such as big curved letters, are together one.
        let mut loose = WordText::new(self.words.for_text_within(), self.context);
        for unread in drawn.iter().filter(|unread| unread.kind == UnreadKind::Element) {
            for found in inside(unread)? {
                match found {
                    FoundInside::TextBox(blocks) => {
                        let mut text = loose.text_of(blocks)?;
                        boxes += usize::from(text.has_words());
                        text.drop_blank_since(0);
                        loose.draft.append(text)?;
                    }
                    FoundInside::Block(block) => loose.block_inside(block)?,
                    FoundInside::ParagraphItem(item) => loose.paragraph_item(item)?,
                    FoundInside::RunItem(item) => loose.run_item(item)?,
                    FoundInside::Words(words) => loose.say(&words),
                    FoundInside::EndOfParagraph => loose.draft.end_paragraph()?,
                }
            }
        }
        let mut loose = loose.into_draft()?;
        loose.drop_blank_since(0);
        if loose.has_words() || loose.has_lost_a_thing() {
            boxes = boxes.max(usize::from(loose.has_words()));
            for _ in 0..boxes {
                self.draft.lose(LossKind::TextBox, LossEffect::Changed);
            }
            self.fields.show_words();
            self.draft.add_box(loose);
        }
        Ok(boxes)
    }

    /// A text box that was found in something unknown, outside a drawing.
    pub(super) fn text_box(&mut self, blocks: Blocks) -> Result<(), ReadError> {
        let text = self.text_of(blocks)?;
        self.draft.lose(LossKind::TextBox, LossEffect::Changed);
        self.draft.add_box(text);
        Ok(())
    }

    fn text_of(&mut self, blocks: Blocks) -> Result<TextDraft, ReadError> {
        let Blocks { items, unread } = blocks;
        let mut text = WordText::new(self.words.for_text_within(), self.context);
        text.all_unread(unread)?;
        text.blocks(items)?;
        text.into_draft()
    }
}
