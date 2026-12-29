//! What a frame shows.

use claudia_office_package::{Error, UnreadKind, XmlReader};

use super::{OdfFile, OdfKind};
use crate::content::{Block, EmbeddedObject, Frame, FrameItem, Table, TextBox, formula_line};
use crate::namespaces::MATH;

/// What a frame shows: the first of its forms, as the others are the same thing once more. A form with paragraphs counts
/// before one without, so that no words are lost. What is unknown among the forms is still in the frame.
#[derive(Debug, PartialEq)]
pub enum ShownInFrame<'f> {
    /// A box with paragraphs.
    TextBox(&'f TextBox),
    /// A picture, which may be outside the file. There may be words on it.
    Picture(&'f [Block]),
    /// A formula, as a line of words: `(a+b)/2`. It is empty when the file has none that can be read.
    Formula(String),
    /// A chart, or a file of an office program. Its words are not read.
    Object(OdfKind),
    /// Something of another program.
    OtherProgram,
    /// A table.
    Table(&'f Table),
    /// Nothing that this library knows. What there is, is `Unread` in the frame.
    Nothing,
}

impl OdfFile<'_> {
    /// What `frame` shows. Whoever asks answers for the parts of all its forms, so that a chart and the picture of it are one
    /// thing. Nothing outside the file is ever fetched.
    ///
    /// # Errors
    ///
    /// When the part with a formula is damaged or a limit is reached.
    pub fn shown_in<'f>(&self, frame: &'f Frame) -> Result<ShownInFrame<'f>, Error> {
        let mut shown = None;
        for item in &frame.items {
            let form = match item {
                FrameItem::TextBox(text) => ShownInFrame::TextBox(text),
                FrameItem::Image(image) => {
                    self.answer_for_hrefs(image.href.as_deref());
                    ShownInFrame::Picture(&image.items)
                }
                FrameItem::Object(object) => {
                    self.answer_for_hrefs(object.href.as_deref());
                    if shown.is_some() {
                        continue;
                    }
                    self.shown_in_object(object)?
                }
                FrameItem::OleObject(object)
                | FrameItem::Applet(object)
                | FrameItem::Plugin(object)
                | FrameItem::FloatingFrame(object) => {
                    self.answer_for_hrefs(object.href.as_deref());
                    ShownInFrame::OtherProgram
                }
                FrameItem::Table(table) => ShownInFrame::Table(table),
                FrameItem::Unread(_) => continue,
            };
            let has_text = |form: &ShownInFrame<'_>| matches!(form, ShownInFrame::TextBox(_) | ShownInFrame::Table(_));
            if shown.as_ref().is_none_or(|before| has_text(&form) && !has_text(before)) {
                shown = Some(form);
            }
        }
        Ok(shown.unwrap_or(ShownInFrame::Nothing))
    }

    fn answer_for_hrefs(&self, href: Option<&str>) {
        if let Some(href) = href {
            self.answer_for_href(href);
        }
    }

    fn shown_in_object(&self, object: &EmbeddedObject) -> Result<ShownInFrame<'static>, Error> {
        for unread in object.unread.iter().filter(|unread| unread.kind == UnreadKind::Element) {
            if unread.name.is(&MATH, "math") {
                return Ok(ShownInFrame::Formula(read_formula(XmlReader::inside(unread)?)?));
            }
        }
        let folder = object.href.as_deref().and_then(|href| self.follow(href));
        let Some(folder) = folder.filter(|folder| folder.ends_with('/')) else {
            return Ok(ShownInFrame::OtherProgram);
        };
        Ok(match self.kind_of_object(&folder)? {
            Some(OdfKind::Formula) => {
                let content = format!("{folder}content.xml");
                let line = if self.has_part(&content) {
                    read_formula(XmlReader::new(self.part(&content)?))?
                } else {
                    String::new()
                };
                ShownInFrame::Formula(line)
            }
            Some(kind) => ShownInFrame::Object(kind),
            None => ShownInFrame::OtherProgram,
        })
    }
}

fn read_formula(mut xml: XmlReader<'_>) -> Result<String, Error> {
    let root = xml.root()?;
    let line = if root.name.is(&MATH, "math") {
        formula_line(&root, &mut xml)?
    } else {
        xml.capture(root)?;
        String::new()
    };
    xml.finish()?;
    Ok(line)
}
