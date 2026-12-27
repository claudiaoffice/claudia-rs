//! What an import leaves in its document for everyone on it (D3247): registers its creating step sets.

use claudia_core::replication::{Key, Primitive, Primitives, Value};

use crate::recorded_losses::{self, RecordedLosses};
use crate::shown_text::shown;
use crate::{FileFormat, LossReport};

/// The register of the document that holds the imported file's format; a step that sets it is an import.
const FILE_FORMAT: &str = "import-format";

/// The register that holds the imported file's name.
const FILE_NAME: &str = "import-file";

/// The register that holds the import's losses.
const LOSSES: &str = "import-losses";

/// The most characters of a file's name that are kept: what file systems take.
const FILE_NAME_LENGTH: usize = 255;

/// What an import leaves in its document: which file it came from, and what did not come along.
#[derive(Clone, PartialEq, Eq)]
pub struct ImportRecord {
    file_name: String,
    file_format: FileFormat,
    report: LossReport,
}

impl ImportRecord {
    /// The record of importing the file `file_name`, of which the last part of a path is kept: the folders of the
    /// person who imports are nobody else's business.
    #[must_use]
    pub fn new(file_name: &str, file_format: FileFormat, report: LossReport) -> Self {
        Self {
            file_name: file_name_of(file_name),
            file_format,
            report,
        }
    }

    /// The file's name as it is kept: without folders, and without what could make it look like another. Never log it (coding
    /// standards §6).
    #[must_use]
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// The registers it is kept in, to go into the creating step after the document's content.
    #[must_use]
    pub fn registers(&self) -> Vec<Primitive> {
        let set = |register, value| Primitive::Set {
            register: Key::of_document(register),
            value: Some(value),
            replaces: Vec::new(),
        };
        vec![
            set(FILE_FORMAT, Value::Text(self.file_format.code().to_owned())),
            set(FILE_NAME, Value::Text(self.file_name.clone())),
            set(LOSSES, Value::Bytes(recorded_losses::write(&self.report))),
        ]
    }
}

/// What this build reads of an import that some version of claudia recorded, on this device or another.
#[derive(Clone, PartialEq, Eq)]
pub struct RecordedImport {
    /// The file's name, without folders; empty when none was recorded. Never log it (coding standards §6).
    pub file_name: String,
    /// The file's format; `None` for one that only a newer claudia knows.
    pub file_format: Option<FileFormat>,
    /// Its losses; `None` when they cannot be read, which is not the same as none.
    pub losses: Option<RecordedLosses>,
}

impl RecordedImport {
    /// The import that made a step of `primitives`; `None` when the step is no import. Read it from the step itself, not
    /// from the document's registers, which a later step could set again.
    #[must_use]
    pub fn of(primitives: &Primitives) -> Option<Self> {
        let Value::Text(file_format) = first_set(primitives, FILE_FORMAT)? else {
            return None;
        };
        let file_name = match first_set(primitives, FILE_NAME) {
            Some(Value::Text(name)) => file_name_of(name),
            _ => String::new(),
        };
        let losses = match first_set(primitives, LOSSES) {
            Some(Value::Bytes(bytes)) => recorded_losses::read(bytes),
            _ => None,
        };
        Some(Self {
            file_name,
            file_format: FileFormat::of_code(file_format),
            losses,
        })
    }
}

/// What `primitives` first set the document's register `register` to.
fn first_set<'a>(primitives: &'a Primitives, register: &str) -> Option<&'a Value> {
    primitives.0.iter().find_map(|primitive| match primitive {
        Primitive::Set {
            register: set,
            value: Some(value),
            ..
        } if set.thing.is_none() && set.property == register => Some(value),
        _ => None,
    })
}

/// The name in `path`, as it can be shown.
fn file_name_of(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    shown(name, FILE_NAME_LENGTH)
}

impl std::fmt::Debug for ImportRecord {
    /// Leaves the file's name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportRecord")
            .field("file_format", &self.file_format)
            .field("report", &self.report)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for RecordedImport {
    /// Leaves the file's name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordedImport")
            .field("file_format", &self.file_format)
            .field("losses", &self.losses)
            .finish_non_exhaustive()
    }
}
