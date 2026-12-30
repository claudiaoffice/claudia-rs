//! Importing a file (D3254): what the device answers to `POST /api/imports`, one JSON object on each line. Nothing is made
//! before a `hello` with `create` names the [`FileToImport`]; the device holds what it read exactly as long as the
//! answer stays open.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::handshake::App;
use crate::office_files::{FileFormat, Loss};

/// A file the device has read: the first line of the answer, which then stays open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileToImport {
    /// Names what was read in the `hello` that creates the document from it.
    pub import: String,
    /// The file's name, without folders, as it can be shown.
    pub name: String,
    /// What it is, by its content.
    pub format: FileFormat,
    /// The app its document will be of.
    pub app: App,
    /// Its size in bytes.
    pub size: u64,
    /// What the document could be called: the file's name without its ending. The person may type another.
    pub suggested_name: String,
    /// What will not come along, or comes along changed: what is gone first. Empty when everything comes along.
    pub losses: Vec<Loss>,
}

/// Why a file cannot be imported: the whole answer. Nothing is held then.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportRefused {
    /// Why.
    pub error: ImportRefusal,
    /// With `not_this_format`: what its name says it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_as: Option<FileFormat>,
    /// With `not_this_format` and `unknown_kind`: what it is instead, if the device can tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks_like: Option<OtherFileKind>,
    /// With `single_xml_file`, always: the format to save it in, so that the device imports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_as: Option<FileFormat>,
    /// With `file_too_large`: the most bytes a file may have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most_bytes: Option<u64>,
}

/// Why a file cannot be imported. Each asks for words of its own, and for another way out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportRefusal {
    /// The request misses the file's name.
    BadRequest,
    /// It is not what its name says.
    NotThisFormat,
    /// It is of a kind the device doesn't import: its name doesn't claim otherwise, or `looks_like` says what it is (D3286).
    UnknownKind,
    /// It is saved as a single XML file, and would be imported if it were saved in the format `save_as` (D3286).
    SingleXmlFile,
    /// It can only be read with a password.
    PasswordProtected,
    /// It is broken.
    Damaged,
    /// It has more in it than one document can be created with.
    TooLarge,
    /// The file itself is larger than the device takes.
    FileTooLarge,
    /// It did not come in time, or reading it took too long and was stopped.
    TookTooLong,
}

/// A kind of file that is told apart from those that are imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OtherFileKind {
    /// A picture.
    Picture,
    /// A workbook.
    Spreadsheet,
    /// Slides.
    Presentation,
}

/// The last line of an answer that stayed open: what was read is forgotten. When the connection only ends, it is too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportEnded {
    /// Why.
    pub ended: ImportEnd,
}

/// Why what was read of a file is forgotten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportEnd {
    /// The document was made.
    Used,
    /// It was held for as long as it may be. The file can be sent again.
    Expired,
    /// Newer ones took its place. The file can be sent again.
    Replaced,
    /// The program stops.
    Stopping,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::office_files::{LossEffect, LossKind};

    #[test]
    fn a_file_to_import_is_told_by_codes() {
        let file = FileToImport {
            import: "0a1b".to_owned(),
            name: "Report.docx".to_owned(),
            format: FileFormat::Docx,
            app: App::Composes,
            size: 4238,
            suggested_name: "Report".to_owned(),
            losses: vec![Loss {
                kind: LossKind::HeaderOrFooter,
                effect: LossEffect::Gone,
                count: 2,
                details: Vec::new(),
            }],
        };
        let wire = json!({
            "import": "0a1b", "name": "Report.docx", "format": "docx", "app": "composes", "size": 4238,
            "suggested_name": "Report",
            "losses": [{"kind": "header-or-footer", "effect": "gone", "count": 2, "details": []}],
        });
        assert_eq!(serde_json::to_value(&file).unwrap(), wire);
        assert_eq!(serde_json::from_value::<FileToImport>(wire).unwrap(), file);
    }

    #[test]
    fn a_refusal_says_only_what_is_known() {
        let refused = ImportRefused {
            error: ImportRefusal::NotThisFormat,
            named_as: Some(FileFormat::Docx),
            looks_like: Some(OtherFileKind::Picture),
            save_as: None,
            most_bytes: None,
        };
        let wire = json!({"error": "not_this_format", "named_as": "docx", "looks_like": "picture"});
        assert_eq!(serde_json::to_value(&refused).unwrap(), wire);
        let flat = json!({"error": "single_xml_file", "save_as": "odt"});
        let refused = serde_json::from_value::<ImportRefused>(flat).unwrap();
        assert_eq!(
            (refused.error, refused.save_as),
            (ImportRefusal::SingleXmlFile, Some(FileFormat::Odt))
        );
        let damaged = serde_json::from_value::<ImportRefused>(json!({"error": "damaged"})).unwrap();
        assert_eq!((damaged.error, damaged.named_as), (ImportRefusal::Damaged, None));
    }
}
