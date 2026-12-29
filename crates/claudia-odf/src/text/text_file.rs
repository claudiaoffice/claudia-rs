//! Opening an `OpenDocument` text.

use std::sync::Arc;

use claudia_office_package::{Error, ReadLimits, Unread, XmlReader};

use super::body::BodyReader;
use crate::content::{Frame, ShownWords};
use crate::file::{BesideTheContent, CONTENT, OdfFile, OdfKind, OpenError, STYLES, ShownInFrame};
use crate::namespaces::OFFICE;
use crate::styles::DocumentStyles;

/// An `OpenDocument` text or a template for one.
///
/// Its words are in [`TextFile::read_body`], its headers and footers among the pages of [`TextFile::styles`], and what
/// else is known of it in [`TextFile::beside_the_text`]. What nobody read is in [`TextFile::unread`], which is asked last.
#[derive(Debug)]
pub struct TextFile<'a>(OdfFile<'a>);

/// The part with the styles, with headers and footers.
#[derive(Debug, Clone, Default)]
pub struct TextStyles {
    /// What is in it.
    pub styles: DocumentStyles,
    /// What finds the words that a person sees in a header or a footer. Take a new one for each.
    pub shown_words: ShownWords,
}

impl<'a> TextFile<'a> {
    /// Opens the file `bytes`.
    ///
    /// # Errors
    ///
    /// When it is no text of `OpenDocument`, or cannot be read. A part that is itself damaged is found when it is read.
    pub fn open(bytes: &'a [u8], limits: ReadLimits) -> Result<Self, OpenError> {
        let file = OdfFile::open(bytes, limits)?;
        match file.kind() {
            OdfKind::Text => Ok(Self(file)),
            other => Err(OpenError::OtherKind(other)),
        }
    }

    /// Whether it is a template, from which programs make new texts.
    #[must_use]
    pub fn is_template(&self) -> bool {
        self.0.is_template()
    }

    /// The styles, with the headers and footers. A file without any has none.
    ///
    /// # Errors
    ///
    /// When the part is damaged or a limit is reached.
    pub fn styles(&self) -> Result<TextStyles, Error> {
        if !self.0.has_part(STYLES) {
            return Ok(TextStyles::default());
        }
        let deletions = self.0.deletions_of(STYLES)?;
        Ok(TextStyles {
            styles: XmlReader::new(self.0.part(STYLES)?).read_root(&OFFICE, "document-styles")?,
            shown_words: ShownWords::new(Arc::new(deletions.ranges)),
        })
    }

    /// Begins to read the text.
    ///
    /// # Errors
    ///
    /// When the part is damaged or a limit is reached.
    pub fn read_body(&self) -> Result<BodyReader<'a>, Error> {
        self.read_body_with(XmlReader::new(self.0.part(CONTENT)?))
    }

    /// Begins to read the text, for who keeps every paragraph: together they are held to what may be held at a time.
    ///
    /// # Errors
    ///
    /// As [`TextFile::read_body`].
    pub fn read_body_to_keep(&self) -> Result<BodyReader<'a>, Error> {
        self.read_body_with(XmlReader::new(self.0.part(CONTENT)?).keeping_items())
    }

    fn read_body_with(&self, xml: XmlReader<'a>) -> Result<BodyReader<'a>, Error> {
        BodyReader::begin(xml, self.0.deletions_of(CONTENT)?)
    }

    /// What `frame` shows. Whoever asks answers for the parts that it names. See [`OdfFile::shown_in`].
    ///
    /// # Errors
    ///
    /// When the part with a formula is damaged or a limit is reached.
    pub fn shown_in<'f>(&self, frame: &'f Frame) -> Result<ShownInFrame<'f>, Error> {
        self.0.shown_in(frame)
    }

    /// Macros, signatures and earlier versions. Whoever asks answers for them.
    ///
    /// # Errors
    ///
    /// When a part with signatures is damaged.
    pub fn beside_the_text(&self) -> Result<BesideTheContent, Error> {
        self.0.beside_the_content()
    }

    /// What nobody read so far, apart from what the parts that were read have `unread` themselves: whole parts, by their
    /// names.
    #[must_use]
    pub fn unread(&self) -> Vec<Unread> {
        self.0.unread()
    }
}
