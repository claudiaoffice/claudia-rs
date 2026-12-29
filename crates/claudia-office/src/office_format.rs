//! What every office format does for its app: reads a document out of a file piece by piece, and writes one into a file.

use std::fmt;

use claudia_office_package::{Error, ReadLimits, StopSignal};

use crate::{FileFormat, LossReport};

/// A file format that an app's documents are imported from and exported to. Each mapping crate implements it once for
/// each of its formats.
///
/// A document passes in pieces (D3241): a text is one, a workbook has one for each sheet and row, so that it is never
/// held twice in memory. A picture is a handle in the piece that shows it, and its bytes are a piece of their own.
///
/// Neither way gives a result without its report (D3242).
pub trait OfficeFormat {
    /// Which format it is.
    const FILE_FORMAT: FileFormat;

    /// A piece of a document as an exchange value.
    type Piece;

    /// What hands out the pieces of a file.
    type Reader<'f>: PieceReader<Piece = Self::Piece>;

    /// What writes pieces into a new file.
    type Writer: PieceWriter<Piece = Self::Piece>;

    /// Begins to read the file `bytes`.
    ///
    /// # Errors
    ///
    /// Why it cannot be imported, as far as that is known before its first piece.
    fn read(bytes: &[u8], limits: ReadLimits) -> Result<Self::Reader<'_>, ReadError>;

    /// Begins to write a new file.
    ///
    /// # Errors
    ///
    /// When `stop` says to stop, or the file cannot be written.
    fn write(stop: StopSignal) -> Result<Self::Writer, WriteError>;
}

/// Hands out a document's pieces, whenever it is asked for the next one.
pub trait PieceReader: Sized {
    /// A piece of a document as an exchange value.
    type Piece;

    /// The next piece, or the end of the document with its report. It takes the reader and gives it back with a piece, so
    /// that nobody reaches the end without the report, or asks for more after it.
    ///
    /// # Errors
    ///
    /// Why the file cannot be imported after all.
    fn next_piece(self) -> Result<NextPiece<Self>, ReadError>;

    /// Gives every piece to `take`, and then the report.
    ///
    /// # Errors
    ///
    /// As [`PieceReader::next_piece`].
    fn read_all(self, mut take: impl FnMut(Self::Piece)) -> Result<LossReport, ReadError> {
        let mut reader = self;
        loop {
            match reader.next_piece()? {
                NextPiece::Piece(piece, rest) => {
                    take(piece);
                    reader = rest;
                }
                NextPiece::End(report) => return Ok(report),
            }
        }
    }
}

/// Takes a document's pieces into a new file, in their order. There is no file before [`PieceWriter::finish`], so that a
/// document whose pieces ended too early never looks like a whole one.
pub trait PieceWriter: Sized {
    /// A piece of a document as an exchange value.
    type Piece;

    /// Writes the next piece.
    ///
    /// # Errors
    ///
    /// When the stop signal says to stop, or the file cannot be written.
    fn write_piece(&mut self, piece: Self::Piece) -> Result<(), WriteError>;

    /// The file, once every piece is written, with its report.
    ///
    /// # Errors
    ///
    /// As [`PieceWriter::write_piece`].
    fn finish(self) -> Result<OfficeFile, WriteError>;
}

/// What a [`PieceReader`] gives when it is asked.
#[derive(Debug)]
pub enum NextPiece<R: PieceReader> {
    /// A piece, and the reader for those after it.
    Piece(R::Piece, R),
    /// There are no more. This is what the whole file lost.
    End(LossReport),
}

/// A new file, and what of the document it does not hold.
#[derive(Clone, PartialEq, Eq)]
pub struct OfficeFile {
    /// The file.
    pub bytes: Vec<u8>,
    /// What it lost.
    pub report: LossReport,
}

impl fmt::Debug for OfficeFile {
    /// Leaves the bytes out, which are a person's document, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfficeFile")
            .field("size", &self.bytes.len())
            .field("report", &self.report)
            .finish_non_exhaustive()
    }
}

/// Why a file cannot be imported, as far as it matters to a person: each asks for other words, and for another way out. It
/// has nothing of the file in it and may be logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReadError {
    /// It is something else: a picture, a file of another program or of another format.
    NotThisFormat,
    /// It is a file of the same programs, but of another kind: a table where a text is asked for. A format of another app may
    /// read it.
    OtherKind(OfficeFileKind),
    /// It is saved as a single XML file, which claudia does not read. The same saved in the usual way may do.
    SingleXmlFile(OfficeFileKind),
    /// It can only be read with a password.
    PasswordProtected,
    /// It is of this format, but broken.
    Damaged,
    /// It is beyond what claudia imports at once: beyond a limit for files, or with more text than a document can be
    /// created with.
    TooLarge,
    /// The stop signal of the limits said to stop.
    Stopped,
}

/// What an office file holds, as far as somebody who cannot open it here is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OfficeFileKind {
    /// A text.
    Text,
    /// A workbook, whose sheets are tables.
    Spreadsheet,
    /// Slides.
    Presentation,
    /// Something claudia has no app for: a drawing, a chart, a formula, a database.
    Other,
}

impl fmt::Display for OfficeFileKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text => "a text",
            Self::Spreadsheet => "a spreadsheet",
            Self::Presentation => "a presentation",
            Self::Other => "something else",
        })
    }
}

impl From<Error> for ReadError {
    fn from(error: Error) -> Self {
        match error {
            Error::NotAPackage => Self::NotThisFormat,
            Error::PasswordProtected => Self::PasswordProtected,
            Error::TooLarge(_) => Self::TooLarge,
            Error::Stopped => Self::Stopped,
            // `CannotWrite` and `OutOfOrder` would be mistakes of claudia's own, for which a person has no better word either.
            Error::Damaged { .. } | Error::NoSuchPart(_) | Error::CannotWrite(_) | Error::OutOfOrder(_) | _ => {
                Self::Damaged
            }
        }
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotThisFormat => "the file is not of this format",
            Self::OtherKind(kind) => return write!(f, "the file is of another kind: {kind}"),
            Self::SingleXmlFile(kind) => return write!(f, "the file is saved as a single XML file: {kind}"),
            Self::PasswordProtected => "the file is protected with a password",
            Self::Damaged => "the file is damaged",
            Self::TooLarge => "the file is too large to import",
            Self::Stopped => "reading was stopped",
        })
    }
}

impl std::error::Error for ReadError {}

/// Why a file cannot be written. It has nothing of the document in it and may be logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WriteError {
    /// The stop signal said to stop.
    Stopped,
    /// The file could not be written, which would be a mistake of claudia's: whatever a document has can be written or is in
    /// the report.
    CannotWrite,
}

impl From<Error> for WriteError {
    fn from(error: Error) -> Self {
        if error == Error::Stopped {
            Self::Stopped
        } else {
            Self::CannotWrite
        }
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stopped => "writing was stopped",
            Self::CannotWrite => "the file could not be written",
        })
    }
}

impl std::error::Error for WriteError {}
