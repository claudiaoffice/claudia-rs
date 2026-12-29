//! Exporting a document to a file of another program (D3256): the window asks for the file over its `WebSocket`, and is told
//! what it can't hold and how large it is; then it fetches the file with `POST /api/exports`, whose body is a [`FetchFile`].

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::office_files::{FileFormat, Loss};

/// `export_office`: into which format. The document is taken as the window shows it when this comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportOffice {
    /// The format.
    pub format: FileFormat,
}

/// `export_office`'s answer, which comes once the file is made; other requests are answered meanwhile. The device holds the
/// file for this window until it cancels, asks for another or closes, and for half an hour at most.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileToSave {
    /// Names the file in [`FetchFile`]. Whoever has it can fetch the file, so it stays out of addresses and logs.
    pub export: String,
    /// What the file is.
    pub format: FileFormat,
    /// Its size in bytes.
    pub size: u64,
    /// What will not be in the file, or will be changed in it: what is gone first. Empty when it holds everything.
    pub losses: Vec<Loss>,
}

/// The body of `POST /api/exports`. The answer is the file, as often as it is asked for, or 404 when it isn't held any more:
/// then the window asks for the export again.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FetchFile {
    /// Which file.
    pub export: String,
}

impl std::fmt::Debug for FetchFile {
    /// Leaves out what gives the file, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FetchFile").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::office_files::{LossEffect, LossKind};

    #[test]
    fn a_file_to_save_is_told_by_codes() {
        let file = FileToSave {
            export: "0a1b".to_owned(),
            format: FileFormat::Docx,
            size: 4238,
            losses: vec![Loss {
                kind: LossKind::Comment,
                effect: LossEffect::Gone,
                count: 2,
                details: Vec::new(),
            }],
        };
        let wire = json!({
            "export": "0a1b", "format": "docx", "size": 4238,
            "losses": [{"kind": "comment", "effect": "gone", "count": 2, "details": []}],
        });
        assert_eq!(serde_json::to_value(&file).unwrap(), wire);
        assert_eq!(serde_json::from_value::<FileToSave>(wire).unwrap(), file);
        assert!(serde_json::from_value::<ExportOffice>(json!({"format": "pdf"})).is_err());
    }

    #[test]
    fn what_gives_the_file_is_not_shown() {
        let fetch = FetchFile {
            export: "0a1b".to_owned(),
        };
        assert_eq!(format!("{fetch:?}"), "FetchFile { .. }");
    }
}
