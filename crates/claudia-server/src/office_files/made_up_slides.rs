//! A made-up format of slides, as one that a later story brings: of another app, and losing something each way. One entry in
//! the list of formats is all the device needs for it.
//!
//! No code names slides, and none is made up for them, as it would be in the protocol and in the program: they borrow the one of
//! `OpenDocument` texts. An import tells files apart by what is in them, so there they stand beside the real formats. An export asks
//! for a format by its code, so there they stand in the place of the one whose code they have.

use claudia_core::replication::{Key, Primitive, Primitives};
use claudia_office::{
    FileFormat, Loss, LossEffect, LossKind, LossReport, NextPiece, OfficeFile, OfficeFileKind, OfficeFormat,
    PieceReader, PieceWriter, ReadError, ReadLimits, StopSignal, WriteError,
};
use claudia_protocol::handshake::App;

use super::DocumentToExport;
use super::formats::AppPiece;

/// A slide, of an app that is not built yet.
pub(crate) struct Slide(String);

impl AppPiece for Slide {
    const APP: App = App::Creates;

    fn start(pieces: Vec<Self>) -> Result<Primitives, ReadError> {
        let slides = pieces.into_iter().map(|Self(text)| Primitive::Insert {
            sequence: Key::of_document("slides"),
            after: None,
            text,
        });
        Ok(Primitives(slides.collect()))
    }

    /// There are no documents of slides yet, so each paragraph of a text is one.
    fn pieces_of(document: DocumentToExport) -> Option<impl Iterator<Item = Self>> {
        let DocumentToExport::Text(text) = document;
        let slides: Vec<Self> = text
            .paragraphs()
            .iter()
            .map(|words| Self(words.text().to_owned()))
            .collect();
        Some(slides.into_iter())
    }
}

/// Slides, one on each line after the word "slides". A presentation of `OpenDocument` in a single XML file it knows, and does not
/// read. Two texts more try what a reader and a writer may do: "without end", which
/// goes on until it is stopped, and "a mistake", which panics with secret words.
#[derive(Debug)]
pub(crate) struct SlidesFormat;

pub(crate) struct SlideReader(Vec<String>);

impl PieceReader for SlideReader {
    type Piece = Slide;

    fn next_piece(mut self) -> Result<NextPiece<Self>, ReadError> {
        Ok(match self.0.pop() {
            Some(slide) => NextPiece::Piece(Slide(slide), self),
            None => NextPiece::End(LossReport::from_iter([
                Loss::new(LossKind::Chart, LossEffect::Gone).detailed("Sales")
            ])),
        })
    }
}

/// Writes what [`SlideReader`] reads. It can hold no comments, and tables only as words.
pub(crate) struct SlideWriter {
    file: String,
    stop: StopSignal,
}

impl PieceWriter for SlideWriter {
    type Piece = Slide;

    fn write_piece(&mut self, Slide(words): Slide) -> Result<(), WriteError> {
        does_as_told(&words, &self.stop, WriteError::Stopped)?;
        self.file.push_str(&words);
        self.file.push('\n');
        Ok(())
    }

    fn finish(self) -> Result<OfficeFile, WriteError> {
        Ok(OfficeFile {
            bytes: self.file.into_bytes(),
            report: LossReport::from_iter([
                Loss::new(LossKind::Table, LossEffect::Changed),
                Loss::new(LossKind::Comment, LossEffect::Gone).detailed("Really?"),
                Loss::new(LossKind::Comment, LossEffect::Gone),
            ]),
        })
    }
}

/// Goes on for ever, panics, or does nothing, by what `text` says.
fn does_as_told<E>(text: &str, stop: &StopSignal, stopped: E) -> Result<(), E> {
    if text == "without end" {
        while stop.check().is_ok() {
            std::thread::yield_now();
        }
        return Err(stopped);
    }
    assert!(text != "a mistake", "secret words of the file");
    Ok(())
}

impl OfficeFormat for SlidesFormat {
    // Borrowed: see above.
    const FILE_FORMAT: FileFormat = FileFormat::Odt;
    type Piece = Slide;
    type Reader<'f> = SlideReader;
    type Writer = SlideWriter;

    fn read(bytes: &[u8], limits: ReadLimits) -> Result<SlideReader, ReadError> {
        let text = std::str::from_utf8(bytes).map_err(|_| ReadError::NotThisFormat)?;
        does_as_told(text, &limits.stop, ReadError::Stopped)?;
        if text.contains("opendocument.presentation") {
            return Err(ReadError::SingleXmlFile(OfficeFileKind::Presentation));
        }
        let slides = text.strip_prefix("slides\n").ok_or(ReadError::NotThisFormat)?;
        Ok(SlideReader(slides.lines().rev().map(str::to_owned).collect()))
    }

    fn write(stop: StopSignal) -> Result<SlideWriter, WriteError> {
        let file = "slides\n".to_owned();
        Ok(SlideWriter { file, stop })
    }
}
