//! Import and export of Word files.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod corpus;
mod export;
mod losses;
mod made_file;
mod reviewed;
mod scenarios;
mod words;

use std::path::{Path, PathBuf};

use claudia_composes_office::{ImportedText, WordFormat, read_text};
use claudia_office::{LossEffect, LossKind, LossReport, LossSpot, ReadError};
use claudia_office_package::ReadLimits;

/// The Word file `name` of the scenarios.
fn office_file(name: &str) -> Vec<u8> {
    let path = folder("tests/office/docx").join(format!("{name}.docx"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// A folder of the repository.
fn folder(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn import(bytes: &[u8]) -> Result<ImportedText, ReadError> {
    read_text::<WordFormat>(bytes, ReadLimits::default())
}

fn imported(name: &str) -> ImportedText {
    import(&office_file(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn lines(imported: &ImportedText) -> Vec<&str> {
    let paragraphs = imported.text.paragraphs();
    paragraphs
        .iter()
        .map(claudia_exchange::ExchangeParagraph::text)
        .collect()
}

/// The report as it is read: each line with its effect, its kind and how many there were.
fn told(report: &LossReport) -> Vec<(LossEffect, LossKind, u32)> {
    let line = |loss: &claudia_office::Loss| (loss.effect(), loss.kind(), loss.count().get());
    report.losses().map(line).collect()
}

/// The numbers of the paragraphs where something of `kind` was lost.
fn spots(report: &LossReport, kind: LossKind) -> Vec<u32> {
    let of_kind = report.losses().filter(|loss| loss.kind() == kind);
    of_kind
        .flat_map(claudia_office::Loss::spots)
        .map(|LossSpot::Paragraph(number)| number.get())
        .collect()
}
