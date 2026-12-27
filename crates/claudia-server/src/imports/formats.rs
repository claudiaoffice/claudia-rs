//! The one place that knows which file formats this build imports, and into which app's documents. Another format is an
//! entry in [`IMPORT_FORMATS`]; the first one of another app also says here what its pieces start a document with.

use claudia_composes::ExchangeText;
use claudia_composes_office::WordFormat;
use claudia_core::replication::Primitives;
use claudia_office::{FileFormat, LossReport, OfficeFormat, PieceReader, ReadError};
use claudia_office_package::ReadLimits;
use claudia_protocol::handshake::App;

/// The formats this build imports. A file is of the first that knows it.
pub(super) const IMPORT_FORMATS: &[ImportFormat] = &[ImportFormat::of::<WordFormat>()];

/// Reads a whole file: what its document starts with, and what does not come along.
type ReadWhole = fn(&[u8], ReadLimits) -> Result<(Primitives, LossReport), ReadError>;

/// A file format that is imported into documents of an app.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImportFormat {
    pub(super) file_format: FileFormat,
    pub(super) app: App,
    pub(super) read: ReadWhole,
}

/// The pieces that an app's formats read a file into.
pub(crate) trait ImportedPiece: Sized {
    /// The app whose documents are made of them.
    const APP: App;

    /// What the creating step of a document made of `pieces` puts in.
    ///
    /// # Errors
    ///
    /// [`ReadError::TooLarge`] when it is more than a creating step holds.
    fn start(pieces: Vec<Self>) -> Result<Primitives, ReadError>;
}

impl ImportedPiece for ExchangeText {
    const APP: App = App::Composes;

    fn start(pieces: Vec<Self>) -> Result<Primitives, ReadError> {
        let paragraphs = pieces.iter().flat_map(Self::paragraphs).cloned();
        let text = Self::new(paragraphs.collect());
        text.creating_step().map_err(|_| ReadError::TooLarge)
    }
}

impl ImportFormat {
    /// The format `F`, imported into documents of the app whose pieces it reads.
    pub(crate) const fn of<F: OfficeFormat<Piece: ImportedPiece>>() -> Self {
        Self {
            file_format: F::FILE_FORMAT,
            app: F::Piece::APP,
            read: read_with::<F>,
        }
    }
}

fn read_with<F: OfficeFormat<Piece: ImportedPiece>>(
    bytes: &[u8],
    limits: ReadLimits,
) -> Result<(Primitives, LossReport), ReadError> {
    let mut pieces = Vec::new();
    let report = F::read(bytes, limits)?.read_all(|piece| pieces.push(piece))?;
    Ok((F::Piece::start(pieces)?, report))
}
