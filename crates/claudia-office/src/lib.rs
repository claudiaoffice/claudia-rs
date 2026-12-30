//! What every import and export of an office file shares (`claudia-office`), whatever the app and the file format.
//!
//! A [`Loss`] is something that does not come along, or comes along changed (D3242): its [`LossKind`], a thing a person
//! knows, its [`LossEffect`], how many there were, and where. A [`LossReport`] holds them as a person reads them: one line
//! for each kind, what is gone before what is changed.
//!
//! An [`ImportRecord`] is what an import leaves in its document for everyone on it: the file's name, its [`FileFormat`] and
//! the report. It is written as registers of the creating step, and [`RecordedImport`] is what this build can read of
//! one that any version of claudia wrote (D3247).
//!
//! An [`OfficeFormat`] reads a file into the pieces of a document and writes one from them, never without the report. Why a file
//! cannot be read is a [`ReadError`].
//!
//! A [`PageInFile`] is what a file says of its pages, and becomes the page of a document of any app.
//!
//! The crate has no words for people: the window says them, in the person's language.
//!
//! It stands above the engines, which never learn of losses or files, and below the mappings, which report them.

mod file_format;
mod import_record;
mod loss;
mod loss_report;
mod office_format;
mod page_in_file;
mod recorded_losses;
mod shown_text;

// What an `OfficeFormat` is read and written under.
pub use claudia_office_package::{ReadLimits, StopSignal};

pub use file_format::FileFormat;
pub use import_record::{ImportRecord, RecordedImport};
pub use loss::{Loss, LossEffect, LossKind, LossSpot};
pub use loss_report::LossReport;
pub use office_format::{
    NextPiece, OfficeFile, OfficeFileKind, OfficeFormat, PieceReader, PieceWriter, ReadError, WriteError,
};
pub use page_in_file::{LengthInFile, PageInFile};
pub use recorded_losses::{NewerLoss, RecordedLosses};
