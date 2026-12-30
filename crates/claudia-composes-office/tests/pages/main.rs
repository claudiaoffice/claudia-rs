//! The page of a text in Word files and `OpenDocument` texts: `doc/specs/e18-10/page-in-files.feature`, for both formats at once.
//! What needs `LibreOffice` is in `libreoffice.rs`, and the way through the device in the server's tests.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod in_opendocument;
mod in_word;
mod scenarios;
mod there_and_back;

use std::path::Path;

use claudia_composes::ExchangeText;
use claudia_composes_office::{ImportedText, OdtFormat, WordFormat, read_text, write_text};
use claudia_exchange::{ExchangeParagraph, PageMargins, PageOrientation, PageSetup};
use claudia_office::{Loss, LossEffect, LossKind, LossReport, OfficeFile};
use claudia_office_package::{ReadLimits, StopSignal};

/// Thousandths of a point of a length in tenths of a millimetre, as the window has them.
fn tenths(count: u32) -> u32 {
    (count * 72_000 + 127) / 254
}

fn alike(margin: u32) -> PageMargins {
    PageMargins {
        top: margin,
        right: margin,
        bottom: margin,
        left: margin,
    }
}

fn a5() -> PageSetup {
    let margins = PageSetup::default().margins();
    PageSetup::new(tenths(1480), tenths(2100), PageOrientation::Portrait, margins, false).unwrap()
}

/// One of the two formats.
#[derive(Debug, Clone, Copy)]
enum Format {
    Word,
    OpenDocument,
}

const BOTH: [Format; 2] = [Format::Word, Format::OpenDocument];

impl Format {
    fn write(self, text: &ExchangeText) -> OfficeFile {
        let file = match self {
            Self::Word => write_text::<WordFormat>(text.clone(), StopSignal::never()),
            Self::OpenDocument => write_text::<OdtFormat>(text.clone(), StopSignal::never()),
        };
        file.unwrap()
    }

    fn read(self, bytes: &[u8]) -> ImportedText {
        let read = match self {
            Self::Word => read_text::<WordFormat>(bytes, ReadLimits::default()),
            Self::OpenDocument => read_text::<OdtFormat>(bytes, ReadLimits::default()),
        };
        read.unwrap_or_else(|error| panic!("{self:?}: {error}"))
    }

    /// The file `name` of the scenarios.
    fn file(self, name: &str) -> ImportedText {
        let ending = match self {
            Self::Word => "docx",
            Self::OpenDocument => "odt",
        };
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/office")
            .join(ending);
        self.read(&std::fs::read(folder.join(name).with_extension(ending)).unwrap())
    }
}

/// "Report" on `page`.
fn report_on(page: PageSetup) -> ExchangeText {
    let lines = ["Dear Ben,", "Meet me at noon."];
    ExchangeText::new(lines.map(ExchangeParagraph::new).to_vec()).on_page(page)
}

fn told(report: &LossReport) -> Vec<(LossEffect, LossKind, u32)> {
    let line = |loss: &Loss| (loss.effect(), loss.kind(), loss.count().get());
    report.losses().map(line).collect()
}

/// `kind` alone, which comes along changed.
fn changed(kind: LossKind) -> Vec<(LossEffect, LossKind, u32)> {
    vec![(LossEffect::Changed, kind, 1)]
}
