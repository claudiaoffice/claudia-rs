//! Where this device's author works in a document (D3057; the design skeleton's Q5, agreed by the owner on 2026-12-18,
//! Taiga #1063): their branch, whether the device is apart, and whether the document ever met another device here.
//! It is this device's, so it lives in the document's folder as `place.toml`, never in the document's file.

use std::collections::BTreeSet;
use std::path::Path;
use std::str::FromStr;

use claudia_core::replication::{AuthorId, Dot};
use serde::{Deserialize, Serialize};

use super::{DocumentId, DotText};
use crate::Error;

/// Where this device's author works in a document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthorPlace {
    /// Where the author's work goes when the device is not apart.
    pub branch: PlaceBranch,
    /// Set while the device is apart (the design skeleton's Q1).
    pub apart: Option<ApartBranch>,
    /// Whether a connection of this document ever caught up here, or it came as a first replica (Q1): a document that
    /// met no other device cannot be on one, so it never counts itself apart.
    pub has_met: bool,
    /// Whether the document's file came from elsewhere, or went back in time, and the document has met no other device
    /// since: it may hold claims of people who type in them no more, or elsewhere, which are let go at the first meeting
    /// (D3228).
    pub came_as_a_file: bool,
    /// The branches other devices wrote while apart, told at a meeting where both wrote (#1099, the design skeleton's
    /// Q7), in the order told: kept so that the note survives a reload and a restart (the owner, 2026-12-20).
    pub others: Vec<OtherBranch>,
}

/// A branch another device wrote while apart, which main does not have here (#1099).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherBranch {
    /// The branch, by the dot that starts it; main's when the other wrote on main.
    pub branch: Dot,
    /// Its author, by the first of their steps on it that this device lacked at the meeting: their presence names
    /// them once it comes (D3162).
    pub author: Option<AuthorId>,
    /// Its author's name, from their presence, once known; else the window says "another device".
    pub author_name: Option<String>,
}

/// Where the author's work goes when the device is not apart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PlaceBranch {
    /// Main.
    #[default]
    Main,
    /// Main, while the author's offline branch waits to be merged into it: a claim on main touches what the merge
    /// brings in (D3065), and the merge is made again at a release.
    Merging {
        /// The offline branch, by the dot that starts it.
        offline: Dot,
    },
    /// The author's own branch, kept unmerged after both devices wrote while apart (Taiga #1099), until the person is
    /// offered it (Taiga #1066).
    Kept {
        /// The branch, by the dot that starts it.
        branch: Dot,
    },
}

/// Where the author types while the device is apart: their sessions claim nothing there (D3120).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApartBranch {
    /// Apart from main, on the offline branch `From(from)`, named by `started` once its first step is made (D3120).
    FromMain {
        /// Main's heads and the author's own steps pending on main as the device went apart.
        from: BTreeSet<Dot>,
        /// The offline branch's first step, once made.
        started: Option<Dot>,
    },
    /// Apart on the kept branch: the author stays on it, and the next meeting decides nothing.
    OnKept,
}

/// The file of the author's place, in a document's folder.
pub(super) const PLACE: &str = "place.toml";

/// The place file: dots written as D3110 writes them.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceFile {
    /// `"main"`, or the kept branch's dot.
    branch: String,
    /// The offline branch waiting to be merged into main.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    merging: Option<String>,
    has_met: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    came_as_a_file: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    apart: Option<ApartFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    others: Vec<OtherFile>,
}

/// The place file's table of another device's branch.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OtherFile {
    branch: String,
    /// 16 hexadecimal digits, as the author file writes an author.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

/// The place file's table of where the device is apart.
#[derive(Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case", deny_unknown_fields)]
enum ApartFile {
    Main {
        from: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        started: Option<String>,
    },
    Kept,
}

/// How the place file writes main.
const MAIN: &str = "main";

impl AuthorPlace {
    /// The place as the file at `path` keeps it; the default when there is none.
    pub(super) fn read(path: &Path) -> Result<Self, Error> {
        let Some(file) = super::versioned::read::<PlaceFile>(path)? else {
            return Ok(Self::default());
        };
        let dot = |text: &str| -> Result<Dot, Error> {
            DocumentId::from_str(text)
                .map(DocumentId::creating_step)
                .map_err(|_| corrupt(path, format!("not a dot: {text:?}")))
        };
        let branch = match (file.branch.as_str(), file.merging) {
            (MAIN, None) => PlaceBranch::Main,
            (MAIN, Some(offline)) => PlaceBranch::Merging {
                offline: dot(&offline)?,
            },
            (_, Some(_)) => return Err(corrupt(path, "a kept branch merging".to_owned())),
            (branch, None) => PlaceBranch::Kept { branch: dot(branch)? },
        };
        let apart = match file.apart {
            None => None,
            Some(ApartFile::Kept) => Some(ApartBranch::OnKept),
            Some(ApartFile::Main { from, started }) => Some(ApartBranch::FromMain {
                from: from.iter().map(|text| dot(text)).collect::<Result<_, _>>()?,
                started: started.as_deref().map(dot).transpose()?,
            }),
        };
        let others = file
            .others
            .iter()
            .map(|other| {
                Ok(OtherBranch {
                    branch: dot(&other.branch)?,
                    author: other.author.as_deref().map(|digits| author(path, digits)).transpose()?,
                    author_name: other.name.clone(),
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self {
            branch,
            apart,
            has_met: file.has_met,
            came_as_a_file: file.came_as_a_file,
            others,
        })
    }

    /// Writes the place to `path`, atomically.
    pub(super) fn write(&self, path: &Path) -> Result<(), Error> {
        let text = |dot: &Dot| DotText(*dot).to_string();
        let (branch, merging) = match &self.branch {
            PlaceBranch::Main => (MAIN.to_owned(), None),
            PlaceBranch::Merging { offline } => (MAIN.to_owned(), Some(text(offline))),
            PlaceBranch::Kept { branch } => (text(branch), None),
        };
        let apart = self.apart.as_ref().map(|apart| match apart {
            ApartBranch::FromMain { from, started } => ApartFile::Main {
                from: from.iter().map(text).collect(),
                started: started.as_ref().map(text),
            },
            ApartBranch::OnKept => ApartFile::Kept,
        });
        let file = PlaceFile {
            branch,
            merging,
            has_met: self.has_met,
            came_as_a_file: self.came_as_a_file,
            apart,
            others: self
                .others
                .iter()
                .map(|other| OtherFile {
                    branch: text(&other.branch),
                    author: other.author.map(|author| format!("{:016x}", author.0)),
                    name: other.author_name.clone(),
                })
                .collect(),
        };
        super::versioned::write(path, &file)
    }
}

/// The author the 16 hexadecimal `digits` write.
fn author(path: &Path, digits: &str) -> Result<AuthorId, Error> {
    if digits.len() != 16 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return Err(corrupt(path, format!("an author: {digits}")));
    }
    u64::from_str_radix(digits, 16)
        .map(AuthorId)
        .map_err(|_| corrupt(path, format!("an author: {digits}")))
}

fn corrupt(path: &Path, reason: String) -> Error {
    Error::Corrupt {
        path: path.to_path_buf(),
        reason,
    }
}
