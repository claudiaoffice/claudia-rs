//! Reading one file: what it is by its bytes, within limits, on a thread of its own, until nobody waits for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use claudia_core::replication::Primitives;
use claudia_office::{FileFormat, ImportRecord, LossReport, OfficeFileKind, ReadError, ReadLimits, StopSignal};
use claudia_protocol::handshake::App;
use claudia_protocol::imports::{ImportRefusal, OtherFileKind};
use tokio::sync::OwnedSemaphorePermit;

use super::Imports;
use crate::office_files::{OfficeFileFormat, to_protocol};

/// What was read of a file: all that a document made of it starts with but its name, and what the person is told before.
pub(crate) struct ReadFile {
    /// The file's name as it can be shown, without folders.
    pub(crate) name: String,
    pub(crate) format: FileFormat,
    pub(crate) app: App,
    pub(crate) report: LossReport,
    /// Its content and the registers that keep where it came from (D3247).
    pub(crate) start: Primitives,
}

/// Why a file is not imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refused {
    pub(crate) why: ImportRefusal,
    /// What its name says it is, when it is not.
    pub(crate) named_as: Option<FileFormat>,
    /// What it is instead.
    pub(crate) looks_like: Option<OtherFileKind>,
    /// The format to save it in, so that it is imported.
    pub(crate) save_as: Option<FileFormat>,
}

impl From<ImportRefusal> for Refused {
    fn from(why: ImportRefusal) -> Self {
        Self {
            why,
            named_as: None,
            looks_like: None,
            save_as: None,
        }
    }
}

/// Tells the thread that reads to stop, once whoever waits for it is gone.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Imports {
    /// Reads the file `bytes`, called `name`, on a thread for blocking work, so that no document waits for it. It holds
    /// `permit` until the thread ends, which is soon after this is dropped, or after the time for reading is up.
    pub(crate) async fn read(
        &self,
        name: String,
        bytes: Vec<u8>,
        permit: OwnedSemaphorePermit,
    ) -> Result<ReadFile, Refused> {
        let nobody_waits = Arc::new(AtomicBool::new(false));
        let _stops = StopOnDrop(Arc::clone(&nobody_waits));
        let formats = self.formats;
        let mut limits = self.limits.file.clone();
        let read_for = self.limits.read_for;
        let reading = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let begun = Instant::now();
            limits.stop = StopSignal::new(move || nobody_waits.load(Ordering::Relaxed) || begun.elapsed() >= read_for);
            read(formats, &name, &bytes, &limits)
        });
        reading.await.unwrap_or_else(|_| {
            // A mistake of claudia's, which must not end more than this import. Not what it said: that may be the file's words.
            tracing::error!("reading a file for import panicked");
            Err(ImportRefusal::Damaged.into())
        })
    }
}

/// Reads the file `bytes`, called `name`, as the first of `formats` that it is. If it is of none, the refusal is the one of a
/// format that knows it all the same (D3286), and only then goes by its name.
fn read(formats: &[OfficeFileFormat], name: &str, bytes: &[u8], limits: &ReadLimits) -> Result<ReadFile, Refused> {
    let mut known_as = None;
    for format in formats {
        let why = match (format.read)(bytes, limits.clone()) {
            Ok((start, report)) => return Ok(to_import(name, format, start, report)),
            Err(ReadError::NotThisFormat) => continue,
            Err(ReadError::SingleXmlFile(kind)) if format.holds(kind) => {
                known_as = Some(single_xml_file(format.file_format));
                continue;
            }
            Err(ReadError::OtherKind(kind) | ReadError::SingleXmlFile(kind)) => {
                known_as = known_as.or(Some(other_kind(kind)));
                continue;
            }
            Err(ReadError::PasswordProtected) => ImportRefusal::PasswordProtected,
            Err(ReadError::Damaged) => ImportRefusal::Damaged,
            Err(ReadError::TooLarge) => ImportRefusal::TooLarge,
            // By its time only: whoever cancelled is not there to be told.
            Err(ReadError::Stopped) => ImportRefusal::TookTooLong,
        };
        return Err(why.into());
    }
    Err(known_as.unwrap_or_else(|| known_to_none(formats, name, bytes)))
}

/// What was read of the file `name`: `start`, and the registers that keep where it came from.
fn to_import(name: &str, format: &OfficeFileFormat, mut start: Primitives, report: LossReport) -> ReadFile {
    let record = ImportRecord::new(name, format.file_format, report.clone());
    start.0.extend(record.registers());
    ReadFile {
        name: record.file_name().to_owned(),
        format: format.file_format,
        app: format.app,
        report,
        start,
    }
}

/// A file that would be imported if it were saved in the format `save_as`.
fn single_xml_file(save_as: FileFormat) -> Refused {
    Refused {
        save_as: Some(save_as),
        ..ImportRefusal::SingleXmlFile.into()
    }
}

/// A file of `kind`, which no format reads.
fn other_kind(kind: OfficeFileKind) -> Refused {
    Refused {
        looks_like: to_protocol::other_file_kind(kind),
        ..ImportRefusal::UnknownKind.into()
    }
}

/// A file that none of `formats` knows. Only then its name counts, which may claim that it is of one of them.
fn known_to_none(formats: &[OfficeFileFormat], name: &str, bytes: &[u8]) -> Refused {
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let named_as = formats
        .iter()
        .map(|format| format.file_format)
        .find(|format| ending.eq_ignore_ascii_case(format.code()));
    let why = named_as.map_or(ImportRefusal::UnknownKind, |_| ImportRefusal::NotThisFormat);
    Refused {
        named_as,
        looks_like: is_picture(bytes).then_some(OtherFileKind::Picture),
        ..why.into()
    }
}

/// Whether `bytes` begin as a picture does, of the kinds people have most: PNG, JPEG, GIF, `WebP`, TIFF.
pub(crate) fn is_picture(bytes: &[u8]) -> bool {
    const STARTS: [&[u8]; 6] = [
        b"\x89PNG\r\n\x1a\n",
        b"\xff\xd8\xff",
        b"GIF87a",
        b"GIF89a",
        b"II*\0",
        b"MM\0*",
    ];
    let is_webp = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
    is_webp || STARTS.iter().any(|start| bytes.starts_with(start))
}
