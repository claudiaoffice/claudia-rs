//! The one place that knows which file formats this build reads and writes, and of which app's documents. Another format is an
//! entry in [`OFFICE_FILE_FORMATS`]; the first one of another app also says here what its pieces start a document with, and
//! how a document is cut into them.

use claudia_composes::ExchangeText;
use claudia_composes_office::{OdtFormat, WordFormat};
use claudia_core::replication::Primitives;
use claudia_office::{
    FileFormat, LossReport, OfficeFile, OfficeFileKind, OfficeFormat, PieceReader, PieceWriter, ReadError, ReadLimits,
    StopSignal, WriteError,
};
use claudia_protocol::handshake::App;

/// The formats this build imports and exports, each with a code of its own. A file is of the first that knows it.
pub(crate) const OFFICE_FILE_FORMATS: &[OfficeFileFormat] = &[
    OfficeFileFormat::of::<WordFormat>(),
    OfficeFileFormat::of::<OdtFormat>(),
];

/// Reads a whole file: what its document starts with, and what does not come along.
type ReadWhole = fn(&[u8], ReadLimits) -> Result<(Primitives, LossReport), ReadError>;

/// Writes a whole document into a new file; `None` when the format is not for documents of its app.
type WriteWhole = fn(DocumentToExport, StopSignal) -> Option<Result<OfficeFile, WriteError>>;

/// A file format that documents of an app are imported from and exported to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OfficeFileFormat {
    pub(crate) file_format: FileFormat,
    pub(crate) app: App,
    pub(crate) read: ReadWhole,
    pub(crate) write: WriteWhole,
}

/// A document as one window shows it, as plain values without ids or history: what a file is written from. Each app has its
/// own whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DocumentToExport {
    /// A text of composes.
    Text(ExchangeText),
}

/// The pieces that an app's formats read a file into and write one from.
pub(crate) trait AppPiece: Sized {
    /// The app whose documents are made of them.
    const APP: App;

    /// What the creating step of a document made of `pieces` puts in.
    ///
    /// # Errors
    ///
    /// [`ReadError::TooLarge`] when it is more than a creating step holds.
    fn start(pieces: Vec<Self>) -> Result<Primitives, ReadError>;

    /// The pieces of `document`, in order, each made as it is asked for; `None` when it is another app's.
    fn pieces_of(document: DocumentToExport) -> Option<impl Iterator<Item = Self>>;
}

impl AppPiece for ExchangeText {
    const APP: App = App::Composes;

    fn start(pieces: Vec<Self>) -> Result<Primitives, ReadError> {
        let paragraphs = pieces.iter().flat_map(Self::paragraphs).cloned();
        let text = Self::new(paragraphs.collect());
        text.creating_step().map_err(|_| ReadError::TooLarge)
    }

    fn pieces_of(document: DocumentToExport) -> Option<impl Iterator<Item = Self>> {
        match document {
            DocumentToExport::Text(text) => Some(std::iter::once(text)),
        }
    }
}

/// The app whose documents hold what a file of `kind` does; `None` when there is none.
fn app_of(kind: OfficeFileKind) -> Option<App> {
    match kind {
        OfficeFileKind::Text => Some(App::Composes),
        OfficeFileKind::Spreadsheet => Some(App::Computes),
        OfficeFileKind::Presentation => Some(App::Creates),
        OfficeFileKind::Other => None,
    }
}

impl OfficeFileFormat {
    /// Whether what a file of `kind` holds can be saved in this format.
    pub(crate) fn holds(&self, kind: OfficeFileKind) -> bool {
        app_of(kind) == Some(self.app)
    }

    /// The format `F`, for documents of the app whose pieces it reads and writes.
    pub(crate) const fn of<F: OfficeFormat<Piece: AppPiece>>() -> Self {
        Self {
            file_format: F::FILE_FORMAT,
            app: F::Piece::APP,
            read: read_with::<F>,
            write: write_with::<F>,
        }
    }
}

fn read_with<F: OfficeFormat<Piece: AppPiece>>(
    bytes: &[u8],
    limits: ReadLimits,
) -> Result<(Primitives, LossReport), ReadError> {
    let mut pieces = Vec::new();
    let report = F::read(bytes, limits)?.read_all(|piece| pieces.push(piece))?;
    Ok((F::Piece::start(pieces)?, report))
}

fn write_with<F: OfficeFormat<Piece: AppPiece>>(
    document: DocumentToExport,
    stop: StopSignal,
) -> Option<Result<OfficeFile, WriteError>> {
    let pieces = F::Piece::pieces_of(document)?;
    Some(F::write(stop).and_then(|mut writer| {
        for piece in pieces {
            writer.write_piece(piece)?;
        }
        writer.finish()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An export asks for a format by its code, and takes the first.
    #[test]
    fn each_format_is_listed_once() {
        let codes: Vec<_> = OFFICE_FILE_FORMATS.iter().map(|format| format.file_format).collect();
        assert_eq!(codes, FileFormat::ALL, "all there are, Word first");
    }

    #[test]
    fn a_format_holds_what_documents_of_its_app_hold() {
        let kinds = [
            OfficeFileKind::Text,
            OfficeFileKind::Spreadsheet,
            OfficeFileKind::Presentation,
            OfficeFileKind::Other,
        ];
        let apps = [App::Composes, App::Computes, App::Creates];
        let held = apps.map(|app| {
            let format = OfficeFileFormat {
                app,
                ..OfficeFileFormat::of::<OdtFormat>()
            };
            kinds.map(|kind| format.holds(kind))
        });
        assert_eq!(
            held,
            [
                [true, false, false, false],
                [false, true, false, false],
                [false, false, true, false]
            ]
        );
    }
}
