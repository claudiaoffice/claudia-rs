//! File formats, kinds of files and losses as protocol 4 names them, for import and export alike.

use claudia_office::{FileFormat, Loss, LossEffect, LossKind, LossReport, OfficeFileKind};
use claudia_protocol::imports::OtherFileKind;
use claudia_protocol::office_files as wire;

/// `format` as protocol 4 names it.
pub(crate) fn file_format(format: FileFormat) -> wire::FileFormat {
    match format {
        FileFormat::Docx => wire::FileFormat::Docx,
        FileFormat::Odt => wire::FileFormat::Odt,
    }
}

/// What a file of `kind` is, for somebody whose file is not imported; `None` when there is nothing to say.
pub(crate) fn other_file_kind(kind: OfficeFileKind) -> Option<OtherFileKind> {
    match kind {
        OfficeFileKind::Spreadsheet => Some(OtherFileKind::Spreadsheet),
        OfficeFileKind::Presentation => Some(OtherFileKind::Presentation),
        OfficeFileKind::Text | OfficeFileKind::Other => None,
    }
}

/// The lines of `report` as a window is told them: what is gone first.
pub(crate) fn losses(report: &LossReport) -> Vec<wire::Loss> {
    report.losses().map(loss).collect()
}

fn loss(loss: &Loss) -> wire::Loss {
    wire::Loss {
        kind: loss_kind(loss.kind()),
        effect: match loss.effect() {
            LossEffect::Gone => wire::LossEffect::Gone,
            LossEffect::Changed => wire::LossEffect::Changed,
        },
        count: loss.count().get(),
        details: loss.details().map(str::to_owned).collect(),
    }
}

fn loss_kind(kind: LossKind) -> wire::LossKind {
    match kind {
        LossKind::Comment => wire::LossKind::Comment,
        LossKind::HeaderOrFooter => wire::LossKind::HeaderOrFooter,
        LossKind::Macro => wire::LossKind::Macro,
        LossKind::Picture => wire::LossKind::Picture,
        LossKind::Drawing => wire::LossKind::Drawing,
        LossKind::Chart => wire::LossKind::Chart,
        LossKind::EmbeddedFile => wire::LossKind::EmbeddedFile,
        LossKind::DigitalSignature => wire::LossKind::DigitalSignature,
        LossKind::EarlierVersion => wire::LossKind::EarlierVersion,
        LossKind::TextLook => wire::LossKind::TextLook,
        LossKind::PageLayout => wire::LossKind::PageLayout,
        LossKind::VariousPages => wire::LossKind::VariousPages,
        LossKind::UnusablePage => wire::LossKind::UnusablePage,
        LossKind::PageNumber => wire::LossKind::PageNumber,
        LossKind::TrackedChange => wire::LossKind::TrackedChange,
        LossKind::Table => wire::LossKind::Table,
        LossKind::FormField => wire::LossKind::FormField,
        LossKind::TextBox => wire::LossKind::TextBox,
        LossKind::Link => wire::LossKind::Link,
        LossKind::UpdatingField => wire::LossKind::UpdatingField,
        LossKind::Formula => wire::LossKind::Formula,
        LossKind::Symbol => wire::LossKind::Symbol,
        LossKind::HiddenText => wire::LossKind::HiddenText,
        LossKind::Footnote => wire::LossKind::Footnote,
        LossKind::SomethingUnknown => wire::LossKind::SomethingUnknown,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// The window reads the codes that documents keep (D3247).
    #[test]
    fn every_code_is_the_one_documents_keep() {
        let code = |value: Value| value.as_str().unwrap().to_owned();
        for kind in LossKind::ALL {
            assert_eq!(code(json!(loss_kind(kind))), kind.code());
        }
        for effect in LossEffect::ALL {
            assert_eq!(
                code(json!(loss(&Loss::new(LossKind::Table, effect)).effect)),
                effect.code()
            );
        }
        for format in FileFormat::ALL {
            assert_eq!(code(json!(file_format(format))), format.code());
        }
    }
}
